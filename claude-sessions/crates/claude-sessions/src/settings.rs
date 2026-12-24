//! The settings kept in `UserDefaults` (`muted`, `bgOpacity`, `prPrompt`, `jiraProjects`, `jiraSite` as the Swift widget had
//! them, plus `chromeAutoAllow` and `chromeAllowLast`): loaded into the store at start, written back when a value changed
//! (Swift's `$muted.dropFirst().sink`).

use std::collections::HashMap;
use std::time::{Duration, UNIX_EPOCH};

use crate::theme;
use claude_sessions_core::chrome_allow::{LastKind, LastPress};
use claude_sessions_core::kv::KeyValueStore;
use claude_sessions_core::pull_requests::DEFAULT_PROMPT;
use claude_sessions_core::store::Store;
use serde_json::{Map, Value, json};

/// Background opacities of the collapsed pill (Swift `Layout.bgOpacities`).
pub const BG_OPACITIES: [f64; 5] = [0.0, 0.25, 0.5, 0.75, theme::CARD_OPACITY];

/// The values last loaded or saved, to tell what changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub muted: bool,
    pub bg_opacity: f64,
    pub pr_prompt: String,
    pub jira_projects: HashMap<String, String>,
    pub jira_site: Option<String>,
    pub chrome_auto_allow: bool,
    pub chrome_last: Option<LastPress>,
}

const KINDS: [(LastKind, &str); 3] = [
    (LastKind::Allowed, "allowed"),
    (LastKind::Foreign, "foreign"),
    (LastKind::Failed, "failed"),
];

fn parse_last(text: &str) -> Option<LastPress> {
    let value: Value = serde_json::from_str(text).ok()?;
    let kind = value.get("kind")?.as_str()?;
    Some(LastPress {
        kind: KINDS.iter().find(|k| k.1 == kind)?.0,
        at: UNIX_EPOCH.checked_add(Duration::from_millis(value.get("atMs")?.as_u64()?))?,
        text: value.get("text")?.as_str()?.to_string(),
    })
}

fn last_json(last: &LastPress) -> String {
    let kind = KINDS.iter().find(|k| k.0 == last.kind).map_or("", |k| k.1);
    let at_ms = last
        .at
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    json!({"kind": kind, "atMs": at_ms, "text": last.text}).to_string()
}

/// Reads the saved values into `store` and returns the prompt template (the default when none is saved).
pub fn load(kv: &dyn KeyValueStore, store: &mut Store) -> Settings {
    store.muted = kv.get_bool("muted").unwrap_or(false);
    if let Some(v) = kv.get_f64("bgOpacity") {
        store.bg_opacity = BG_OPACITIES
            .iter()
            .copied()
            .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
            .unwrap_or(v);
    }
    let pr_prompt = kv
        .get_string("prPrompt")
        .unwrap_or_else(|| DEFAULT_PROMPT.to_string());
    // `[String: String]` as a whole, as Swift's cast: one other value type drops the dictionary.
    if let Some(dict) = kv.get_dict("jiraProjects")
        && let Some(map) = dict
            .iter()
            .map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
            .collect::<Option<HashMap<_, _>>>()
    {
        store.jira_projects = map;
    }
    store.jira_site = kv.get_string("jiraSite").filter(|s| !s.is_empty());
    store.chrome_auto_allow = kv.get_bool("chromeAutoAllow").unwrap_or(false);
    store.chrome_last = kv
        .get_string("chromeAllowLast")
        .and_then(|s| parse_last(&s));
    current(store, pr_prompt)
}

pub fn current(store: &Store, pr_prompt: String) -> Settings {
    Settings {
        muted: store.muted,
        bg_opacity: store.bg_opacity,
        pr_prompt,
        jira_projects: store.jira_projects.clone(),
        jira_site: store.jira_site.clone(),
        chrome_auto_allow: store.chrome_auto_allow,
        chrome_last: store.chrome_last.clone(),
    }
}

/// `persist` of the store's current values, built only when one of them differs from `saved` (called every tick).
pub fn persist_store(kv: &dyn KeyValueStore, saved: &mut Settings, store: &Store, pr_prompt: &str) {
    if store.muted == saved.muted
        && store.bg_opacity == saved.bg_opacity
        && pr_prompt == saved.pr_prompt
        && store.jira_projects == saved.jira_projects
        && store.jira_site == saved.jira_site
        && store.chrome_auto_allow == saved.chrome_auto_allow
        && store.chrome_last == saved.chrome_last
    {
        return;
    }
    persist(kv, saved, current(store, pr_prompt.to_string()));
}

/// Writes what differs between `saved` and `now`; `saved` becomes `now`.
pub fn persist(kv: &dyn KeyValueStore, saved: &mut Settings, now: Settings) {
    if now.muted != saved.muted {
        kv.set_bool("muted", now.muted);
    }
    if now.bg_opacity != saved.bg_opacity {
        kv.set_f64("bgOpacity", now.bg_opacity);
    }
    if now.pr_prompt != saved.pr_prompt {
        kv.set_string("prPrompt", &now.pr_prompt);
    }
    if now.jira_projects != saved.jira_projects {
        let dict: Map<String, Value> = now
            .jira_projects
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect();
        kv.set_dict("jiraProjects", &dict);
    }
    if now.jira_site != saved.jira_site {
        match &now.jira_site {
            Some(site) => kv.set_string("jiraSite", site),
            None => kv.remove("jiraSite"),
        }
    }
    if now.chrome_auto_allow != saved.chrome_auto_allow {
        kv.set_bool("chromeAutoAllow", now.chrome_auto_allow);
    }
    if now.chrome_last != saved.chrome_last {
        match &now.chrome_last {
            Some(last) => kv.set_string("chromeAllowLast", &last_json(last)),
            None => kv.remove("chromeAllowLast"),
        }
    }
    *saved = now;
}
