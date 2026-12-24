//! The `UserDefaults` settings: load into the store, write back what changed.

use claude_sessions::settings::{self, BG_OPACITIES};
use claude_sessions_core::chrome_allow::{LastKind, LastPress};
use claude_sessions_core::kv::{KeyValueStore, MemoryStore};
use claude_sessions_core::pull_requests::DEFAULT_PROMPT;
use claude_sessions_core::store::{Paths, Store, StoreOptions};
use serde_json::{Map, Value};
use std::time::{Duration, UNIX_EPOCH};

fn store(dir: &std::path::Path) -> Store {
    Store::new(
        Paths {
            sessions: dir.join("sessions"),
            projects: dir.join("projects"),
            tasks: dir.join("tasks"),
        },
        StoreOptions::default(),
    )
}

#[test]
fn load_reads_the_swift_values() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(dir.path());
    let kv = MemoryStore::default();
    kv.set_bool("muted", true);
    kv.set_f64("bgOpacity", 0.6);
    kv.set_string("prPrompt", "x {url}");
    let mut projects = Map::new();
    projects.insert("ABC".into(), Value::String("acme.atlassian.net".into()));
    kv.set_dict("jiraProjects", &projects);
    let saved = settings::load(&kv, &mut store);
    assert!(store.muted);
    // The nearest of the offered opacities.
    assert_eq!(store.bg_opacity, 0.5);
    assert_eq!(saved.pr_prompt, "x {url}");
    assert_eq!(store.jira_projects["ABC"], "acme.atlassian.net");
    assert!(BG_OPACITIES.contains(&store.bg_opacity));
}

#[test]
fn absent_keys_keep_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(dir.path());
    let before = store.bg_opacity;
    let saved = settings::load(&MemoryStore::default(), &mut store);
    assert!(!store.muted);
    assert_eq!(store.bg_opacity, before);
    assert_eq!(saved.pr_prompt, DEFAULT_PROMPT);
}

#[test]
fn persist_writes_only_what_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(dir.path());
    let kv = MemoryStore::default();
    let mut saved = settings::load(&kv, &mut store);
    let now = settings::current(&store, saved.pr_prompt.clone());
    settings::persist(&kv, &mut saved, now);
    assert_eq!(kv.get_bool("muted"), None);
    store.muted = true;
    store
        .jira_projects
        .insert("ABC".into(), "a.atlassian.net".into());
    let now = settings::current(&store, saved.pr_prompt.clone());
    settings::persist(&kv, &mut saved, now);
    assert_eq!(kv.get_bool("muted"), Some(true));
    assert_eq!(kv.get_f64("bgOpacity"), None);
    assert_eq!(
        kv.get_dict("jiraProjects").unwrap()["ABC"],
        "a.atlassian.net"
    );
}

#[test]
fn persist_store_writes_a_change_and_skips_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(dir.path());
    let kv = MemoryStore::default();
    let mut saved = settings::load(&kv, &mut store);
    let prompt = saved.pr_prompt.clone();
    settings::persist_store(&kv, &mut saved, &store, &prompt);
    assert_eq!(kv.get_bool("muted"), None);
    store.muted = true;
    settings::persist_store(&kv, &mut saved, &store, &prompt);
    assert_eq!(kv.get_bool("muted"), Some(true));
    assert!(saved.muted);
}

#[test]
fn jira_site_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(dir.path());
    let kv = MemoryStore::default();
    let mut saved = settings::load(&kv, &mut store);
    let prompt = saved.pr_prompt.clone();
    assert_eq!(store.jira_site, None);
    // Unchanged: nothing written.
    settings::persist_store(&kv, &mut saved, &store, &prompt);
    assert_eq!(kv.get_string("jiraSite"), None);
    store.jira_site = Some("a.atlassian.net".into());
    settings::persist_store(&kv, &mut saved, &store, &prompt);
    assert_eq!(
        kv.get_string("jiraSite").as_deref(),
        Some("a.atlassian.net")
    );
    let mut again = self::store(dir.path());
    settings::load(&kv, &mut again);
    assert_eq!(again.jira_site.as_deref(), Some("a.atlassian.net"));
    // An empty saved value counts as none.
    kv.set_string("jiraSite", "");
    let mut empty = self::store(dir.path());
    settings::load(&kv, &mut empty);
    assert_eq!(empty.jira_site, None);
    store.jira_site = None;
    settings::persist_store(&kv, &mut saved, &store, &prompt);
    assert_eq!(kv.get_string("jiraSite"), None);
}

#[test]
fn chrome_switch_is_off_by_default_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(dir.path());
    let kv = MemoryStore::default();
    let mut saved = settings::load(&kv, &mut store);
    assert!(!store.chrome_auto_allow);
    let prompt = saved.pr_prompt.clone();
    store.chrome_auto_allow = true;
    settings::persist_store(&kv, &mut saved, &store, &prompt);
    assert_eq!(kv.get_bool("chromeAutoAllow"), Some(true));
    let mut again = self::store(dir.path());
    settings::load(&kv, &mut again);
    assert!(again.chrome_auto_allow);
}

#[test]
fn last_press_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(dir.path());
    let kv = MemoryStore::default();
    let mut saved = settings::load(&kv, &mut store);
    let prompt = saved.pr_prompt.clone();
    for kind in [LastKind::Allowed, LastKind::Foreign, LastKind::Failed] {
        let last = LastPress {
            kind,
            at: UNIX_EPOCH + Duration::from_secs(1_800_000_000),
            text: "Sửa trang đăng nhập".into(),
        };
        store.chrome_last = Some(last.clone());
        settings::persist_store(&kv, &mut saved, &store, &prompt);
        let mut again = self::store(dir.path());
        settings::load(&kv, &mut again);
        assert_eq!(again.chrome_last, Some(last));
    }
}

#[test]
fn bad_last_press_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let kv = MemoryStore::default();
    for bad in [
        "",
        "not json",
        "{}",
        r#"{"kind":"x","atMs":1,"text":""}"#,
        r#"{"kind":"allowed","atMs":"1","text":""}"#,
        r#"{"kind":"allowed","atMs":1}"#,
    ] {
        kv.set_string("chromeAllowLast", bad);
        let mut store = store(dir.path());
        settings::load(&kv, &mut store);
        assert_eq!(store.chrome_last, None, "{bad}");
    }
}
