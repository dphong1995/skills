//! The Settings window's model: what each action changes and asks for.

use claude_sessions::hotkey::Which;
use claude_sessions::settings::{self, BG_OPACITIES};
use claude_sessions::settings_model::*;
use claude_sessions_core::auto_approve::{AutoApprovePaths, LastApproval};
use claude_sessions_core::chrome_allow::{LastKind, LastPress};
use claude_sessions_core::credentials::Service::{Bitbucket, Jira};
use claude_sessions_core::kv::{KeyValueStore, MemoryStore};
use claude_sessions_core::pull_requests::DEFAULT_PROMPT;
use claude_sessions_core::scene::{DrawCmd, ThemeColor};
use claude_sessions_core::store::{ConnectionLine, Paths, Store, StoreOptions};
use std::time::{Duration, SystemTime};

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

fn setup() -> (tempfile::TempDir, Store, SettingsModel) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = store(dir.path());
    s.accounts.insert(Bitbucket, "bb@x".into());
    let m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
    (dir, s, m)
}

fn learn(store: &mut Store, host: &str) {
    store.jira_projects.insert("A".into(), host.into());
}

#[test]
fn opacity_and_mute_apply_at_once_and_persist() {
    let (_d, mut s, mut m) = setup();
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::SetOpacity(BG_OPACITIES[3]),
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::Persist]);
    assert_eq!(s.bg_opacity, BG_OPACITIES[3]);
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::ToggleMute,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::Persist]);
    assert!(s.muted);
    apply(
        &mut m,
        &mut s,
        SettingsAction::ToggleMute,
        SystemTime::now(),
    );
    assert!(!s.muted);
}

#[test]
fn pick_hotkey_asks_for_the_popup() {
    let (_d, mut s, mut m) = setup();
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::PickHotkey(Which::Next),
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::PopupHotkey(Which::Next)]);
}

#[test]
fn prompt_commit_falls_back_to_default_when_empty() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::PromptChanged("  mine  ".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::PromptCommit,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::SetPrompt("mine".into())]);
    apply(
        &mut m,
        &mut s,
        SettingsAction::PromptChanged("  ".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::PromptCommit,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::SetPrompt(DEFAULT_PROMPT.into())]);
    assert_eq!(m.prompt, DEFAULT_PROMPT);
    assert_eq!(prompt_value("", "d"), "d");
}

#[test]
fn prompt_reset_restores_the_default() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::PromptChanged("mine".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::PromptReset,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::SetPrompt(DEFAULT_PROMPT.into())]);
    assert_eq!(m.prompt, DEFAULT_PROMPT);
}

#[test]
fn normalize_site_cases() {
    assert_eq!(
        normalize_site(" https://cong-ty.atlassian.net/ ").as_deref(),
        Some("cong-ty.atlassian.net")
    );
    assert_eq!(
        normalize_site("http://a.atlassian.net").as_deref(),
        Some("a.atlassian.net")
    );
    assert_eq!(normalize_site(""), None);
    assert_eq!(normalize_site("  "), None);
}

#[test]
fn normalize_site_keeps_only_the_host() {
    assert_eq!(
        normalize_site("https://cong-ty.atlassian.net/jira/your-work?x=1").as_deref(),
        Some("cong-ty.atlassian.net")
    );
    assert_eq!(
        normalize_site("Cong-Ty.Atlassian.net/browse/A-1").as_deref(),
        Some("cong-ty.atlassian.net")
    );
    assert_eq!(
        normalize_site("evil.com/.atlassian.net").as_deref(),
        Some("evil.com")
    );
}

#[test]
fn check_accepts_a_pasted_url_with_a_path() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("https://cong-ty.atlassian.net/jira/your-work".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Jira),
        SystemTime::now(),
    );
    assert_eq!(
        e,
        vec![SettingsEffect::RunCheck {
            service: Jira,
            email: String::new(),
            site: Some("cong-ty.atlassian.net".into())
        }]
    );
}

#[test]
fn check_refuses_a_site_that_hides_another_host_behind_a_path() {
    let (_d, mut s, mut m) = setup();
    for typed in [
        "evil.com/.atlassian.net",
        "a.b.com#.atlassian.net",
        "a b.atlassian.net",
    ] {
        apply(
            &mut m,
            &mut s,
            SettingsAction::SiteChanged(typed.into()),
            SystemTime::now(),
        );
        let e = apply(
            &mut m,
            &mut s,
            SettingsAction::Check(Jira),
            SystemTime::now(),
        );
        assert!(e.is_empty(), "{typed}");
        assert_eq!(
            m.jira.check,
            CheckState::Failed("✗ Site phải có dạng <tên>.atlassian.net".into()),
            "{typed}"
        );
    }
}

#[test]
fn site_commit_saves_only_an_atlassian_site() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("evil.example.com".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::SiteCommit,
        SystemTime::now(),
    );
    assert!(e.is_empty());
    assert_eq!(s.jira_site, None);
    assert_eq!(m.site, "evil.example.com");
    assert_eq!(
        m.jira.check,
        CheckState::Failed("✗ Site phải có dạng <tên>.atlassian.net".into())
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("evil.com/.atlassian.net".into()),
        SystemTime::now(),
    );
    assert!(
        apply(
            &mut m,
            &mut s,
            SettingsAction::SiteCommit,
            SystemTime::now()
        )
        .is_empty()
    );
    assert_eq!(s.jira_site, None);
}

#[test]
fn site_commit_keeps_a_running_check() {
    let (_d, mut s, mut m) = setup();
    learn(&mut s, "a.atlassian.net");
    apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Jira),
        SystemTime::now(),
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("evil.com".into()),
        SystemTime::now(),
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteCommit,
        SystemTime::now(),
    );
    assert_eq!(m.jira.check, CheckState::Checking);
}

#[test]
fn leaving_the_site_field_after_return_writes_once() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("b.atlassian.net".into()),
        SystemTime::now(),
    );
    let ret = submit_action(SITE_KEY).unwrap();
    let blur = submit_action(SITE_KEY).unwrap();
    assert_eq!(
        apply(&mut m, &mut s, ret, SystemTime::now()),
        vec![SettingsEffect::Persist]
    );
    assert!(apply(&mut m, &mut s, blur, SystemTime::now()).is_empty());
}

#[test]
fn close_commits_the_typed_site_and_prompt() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("b.atlassian.net".into()),
        SystemTime::now(),
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::PromptChanged("mine".into()),
        SystemTime::now(),
    );
    let e = apply(&mut m, &mut s, SettingsAction::Close, SystemTime::now());
    assert_eq!(s.jira_site.as_deref(), Some("b.atlassian.net"));
    assert_eq!(
        e,
        vec![
            SettingsEffect::SetPrompt("mine".into()),
            SettingsEffect::Persist,
            SettingsEffect::CloseWindow
        ]
    );
}

#[test]
fn close_without_editing_the_prompt_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = store(dir.path());
    let mut m = SettingsModel::new(&s, "  stored with spaces \n", true);
    let e = apply(&mut m, &mut s, SettingsAction::Close, SystemTime::now());
    assert_eq!(e, vec![SettingsEffect::CloseWindow]);
    // A real edit is still saved, once.
    apply(
        &mut m,
        &mut s,
        SettingsAction::PromptChanged("mine".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::PromptCommit,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::SetPrompt("mine".into())]);
    assert!(
        apply(
            &mut m,
            &mut s,
            SettingsAction::PromptCommit,
            SystemTime::now()
        )
        .is_empty()
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::PromptReset,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::SetPrompt(DEFAULT_PROMPT.into())]);
}

#[test]
fn a_job_in_flight_before_the_window_opened_shows_and_blocks() {
    let (_d, mut s, mut m) = setup();
    m.resume(Bitbucket, Job::Save);
    assert_eq!(m.bitbucket.check, CheckState::Saving);
    apply(
        &mut m,
        &mut s,
        SettingsAction::TokenEdited(Bitbucket, true),
        SystemTime::now(),
    );
    assert!(
        apply(
            &mut m,
            &mut s,
            SettingsAction::Save(Bitbucket),
            SystemTime::now()
        )
        .is_empty()
    );
    assert!(
        apply(
            &mut m,
            &mut s,
            SettingsAction::Check(Bitbucket),
            SystemTime::now()
        )
        .is_empty()
    );
    assert_eq!(m.bitbucket.check, CheckState::Saving);
    m.resume(Bitbucket, Job::Check);
    assert_eq!(m.bitbucket.check, CheckState::Checking);
    m.done(Bitbucket, Job::Check, Ok("bb@x".into()));
    assert!(matches!(m.bitbucket.check, CheckState::Ok(_)));
}

#[test]
fn note_field_keeps_the_token_text_apart_from_the_model() {
    let mut tokens = std::collections::HashMap::new();
    let key = token_key(Jira, 0);
    let a = note_field(&mut tokens, &key, "s3cr3t");
    assert_eq!(a, Some(SettingsAction::TokenEdited(Jira, true)));
    assert_eq!(tokens.get(&Jira).map(String::as_str), Some("s3cr3t"));
    let a = note_field(&mut tokens, &key, "s3cr3t2");
    assert_eq!(a, Some(SettingsAction::TokenEdited(Jira, true)));
    assert_eq!(tokens.get(&Jira).map(String::as_str), Some("s3cr3t2"));
    note_field(&mut tokens, &token_key(Bitbucket, 0), "other");
    let a = note_field(&mut tokens, &key, "");
    assert_eq!(a, Some(SettingsAction::TokenEdited(Jira, false)));
    assert!(!tokens.contains_key(&Jira));
    assert!(tokens.contains_key(&Bitbucket));
}

#[test]
fn note_field_leaves_the_tokens_alone_for_other_fields() {
    let mut tokens = std::collections::HashMap::new();
    tokens.insert(Jira, "keep".to_string());
    for (key, text) in [
        (PROMPT_KEY.to_string(), "p"),
        (SITE_KEY.to_string(), ""),
        (email_key(Jira), "e"),
        ("other".to_string(), "x"),
    ] {
        note_field(&mut tokens, &key, text);
    }
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens.get(&Jira).map(String::as_str), Some("keep"));
    assert_eq!(
        note_field(&mut tokens, &email_key(Jira), "e"),
        Some(SettingsAction::EmailChanged(Jira, "e".into()))
    );
    assert_eq!(note_field(&mut tokens, "other", "x"), None);
}

#[test]
fn typing_actions_apply_without_effects() {
    // The app applies these at once inside the field event and renders later; that is only safe while they ask for nothing.
    let (_d, mut s, mut m) = setup();
    for (key, text) in [
        (PROMPT_KEY.to_string(), "p"),
        (SITE_KEY.to_string(), "s"),
        (email_key(Jira), "e"),
        (token_key(Jira, 0), "t"),
    ] {
        let a = changed_action(&key, text).unwrap();
        assert!(
            apply(&mut m, &mut s, a, SystemTime::now()).is_empty(),
            "{key}"
        );
    }
    assert_eq!(m.prompt, "p");
    assert_eq!(m.site, "s");
}

#[test]
fn site_commit_saves_the_typed_site() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("https://b.atlassian.net/".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::SiteCommit,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::Persist]);
    assert_eq!(s.jira_site.as_deref(), Some("b.atlassian.net"));
    assert!(
        apply(
            &mut m,
            &mut s,
            SettingsAction::SiteCommit,
            SystemTime::now()
        )
        .is_empty()
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::SiteCommit,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::Persist]);
    assert_eq!(s.jira_site, None);
}

#[test]
fn close_without_typing_a_site_saves_no_site() {
    let (_d, mut s, mut m) = setup();
    learn(&mut s, "a.atlassian.net");
    let e = apply(&mut m, &mut s, SettingsAction::Close, SystemTime::now());
    assert_eq!(s.jira_site, None);
    assert!(!e.contains(&SettingsEffect::Persist));
    assert_eq!(e.last(), Some(&SettingsEffect::CloseWindow));
}

#[test]
fn check_with_an_empty_token_runs_on_the_saved_one() {
    let (_d, mut s, mut m) = setup();
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Bitbucket),
        SystemTime::now(),
    );
    assert_eq!(m.bitbucket.check, CheckState::Checking);
    assert_eq!(
        e,
        vec![SettingsEffect::RunCheck {
            service: Bitbucket,
            email: "bb@x".into(),
            site: None
        }]
    );
}

#[test]
fn check_runs_jira_on_the_guess_or_the_typed_site() {
    let (_d, mut s, mut m) = setup();
    learn(&mut s, "a.atlassian.net");
    apply(
        &mut m,
        &mut s,
        SettingsAction::EmailChanged(Jira, " me@x ".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Jira),
        SystemTime::now(),
    );
    assert_eq!(
        e,
        vec![SettingsEffect::RunCheck {
            service: Jira,
            email: "me@x".into(),
            site: Some("a.atlassian.net".into())
        }]
    );
}

#[test]
fn check_without_a_jira_site_fails() {
    let (_d, mut s, mut m) = setup();
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Jira),
        SystemTime::now(),
    );
    assert!(e.is_empty());
    assert_eq!(
        m.jira.check,
        CheckState::Failed("✗ Chưa có site Jira".into())
    );
}

#[test]
fn check_refuses_a_non_atlassian_site() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("evil.example.com".into()),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Jira),
        SystemTime::now(),
    );
    assert!(e.is_empty());
    assert_eq!(
        m.jira.check,
        CheckState::Failed("✗ Site phải có dạng <tên>.atlassian.net".into())
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::TokenEdited(Jira, true),
        SystemTime::now(),
    );
    assert!(
        apply(
            &mut m,
            &mut s,
            SettingsAction::Save(Jira),
            SystemTime::now()
        )
        .is_empty()
    );
}

#[test]
fn check_and_save_refuse_in_a_test_run() {
    let (_d, mut s, _) = setup();
    let mut m = SettingsModel::new(&s, DEFAULT_PROMPT, false);
    apply(
        &mut m,
        &mut s,
        SettingsAction::TokenEdited(Bitbucket, true),
        SystemTime::now(),
    );
    for a in [
        SettingsAction::Check(Bitbucket),
        SettingsAction::Save(Bitbucket),
    ] {
        assert!(apply(&mut m, &mut s, a, SystemTime::now()).is_empty());
        assert_eq!(
            m.bitbucket.check,
            CheckState::Failed("✗ Bản chạy thử không dùng Keychain".into())
        );
    }
}

#[test]
fn save_without_a_typed_token_fails_without_work() {
    let (_d, mut s, mut m) = setup();
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::Save(Bitbucket),
        SystemTime::now(),
    );
    assert!(e.is_empty());
    assert_eq!(
        m.bitbucket.check,
        CheckState::Failed("✗ Nhập token mới để lưu".into())
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::TokenEdited(Bitbucket, true),
        SystemTime::now(),
    );
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::Save(Bitbucket),
        SystemTime::now(),
    );
    assert_eq!(m.bitbucket.check, CheckState::Saving);
    assert!(matches!(
        &e[..],
        [SettingsEffect::RunSave {
            service: Bitbucket,
            ..
        }]
    ));
}

#[test]
fn a_busy_service_ignores_check_and_save() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Bitbucket),
        SystemTime::now(),
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::TokenEdited(Bitbucket, true),
        SystemTime::now(),
    );
    assert_eq!(m.bitbucket.check, CheckState::Checking);
    assert!(
        apply(
            &mut m,
            &mut s,
            SettingsAction::Check(Bitbucket),
            SystemTime::now()
        )
        .is_empty()
    );
    assert!(
        apply(
            &mut m,
            &mut s,
            SettingsAction::Save(Bitbucket),
            SystemTime::now()
        )
        .is_empty()
    );
    assert_eq!(m.bitbucket.check, CheckState::Checking);
}

#[test]
fn save_success_clears_the_token_field() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::TokenEdited(Bitbucket, true),
        SystemTime::now(),
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::Save(Bitbucket),
        SystemTime::now(),
    );
    m.done(Bitbucket, Job::Save, Ok("new@x".into()));
    let f = &m.bitbucket;
    assert_eq!(f.token_gen, 1);
    assert!(!f.token_typed);
    assert_eq!(f.check, CheckState::Ok("✓ Đã lưu vào Keychain".into()));
    assert_eq!(f.verified.as_deref(), Some("new@x"));
    assert_eq!(f.email, "new@x");
}

#[test]
fn check_success_names_the_account() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Bitbucket),
        SystemTime::now(),
    );
    m.done(Bitbucket, Job::Check, Ok("bb@x".into()));
    assert_eq!(
        m.bitbucket.check,
        CheckState::Ok("✓ Token dùng được · bb@x".into())
    );
    assert_eq!(m.bitbucket.token_gen, 0);
}

#[test]
fn a_failure_shows_its_text() {
    let (_d, mut s, mut m) = setup();
    apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Bitbucket),
        SystemTime::now(),
    );
    m.done(Bitbucket, Job::Check, Err("✗ Lỗi HTTP 500".into()));
    assert_eq!(
        m.bitbucket.check,
        CheckState::Failed("✗ Lỗi HTTP 500".into())
    );
}

#[test]
fn editing_a_field_clears_the_result() {
    let (_d, mut s, mut m) = setup();
    m.done(Jira, Job::Check, Err("x".into()));
    apply(
        &mut m,
        &mut s,
        SettingsAction::SiteChanged("a".into()),
        SystemTime::now(),
    );
    assert_eq!(m.jira.check, CheckState::Idle);
    m.done(Bitbucket, Job::Check, Err("x".into()));
    apply(
        &mut m,
        &mut s,
        SettingsAction::EmailChanged(Bitbucket, "q".into()),
        SystemTime::now(),
    );
    assert_eq!(m.bitbucket.check, CheckState::Idle);
    m.done(Bitbucket, Job::Check, Err("x".into()));
    apply(
        &mut m,
        &mut s,
        SettingsAction::TokenEdited(Bitbucket, true),
        SystemTime::now(),
    );
    assert_eq!(m.bitbucket.check, CheckState::Idle);
    // A busy service keeps its state.
    apply(
        &mut m,
        &mut s,
        SettingsAction::Check(Bitbucket),
        SystemTime::now(),
    );
    apply(
        &mut m,
        &mut s,
        SettingsAction::EmailChanged(Bitbucket, "z".into()),
        SystemTime::now(),
    );
    assert_eq!(m.bitbucket.check, CheckState::Checking);
}

#[test]
fn status_line_shows_the_check_result_while_the_monitor_is_checking() {
    let (_d, mut s, mut m) = setup();
    s.set_connection(Jira, ConnectionLine::Checking("a".into()));
    assert_eq!(
        status_line(&m, &s, Jira),
        ("a (đang kiểm tra)".to_string(), ThemeColor::TextSecondary)
    );
    m.jira.verified = Some("a@x".into());
    assert_eq!(
        status_line(&m, &s, Jira),
        ("✓ a@x".to_string(), ThemeColor::Green)
    );
    s.set_connection(Jira, ConnectionLine::Ok("a".into()));
    assert_eq!(
        status_line(&m, &s, Jira),
        ("✓ a".to_string(), ThemeColor::Green)
    );
    s.set_connection(Jira, ConnectionLine::Rejected);
    assert_eq!(
        status_line(&m, &s, Jira),
        ("✗ token bị từ chối (401)".to_string(), ThemeColor::Red)
    );
}

#[test]
fn field_keys_map_to_actions() {
    assert_eq!(
        changed_action(PROMPT_KEY, "p"),
        Some(SettingsAction::PromptChanged("p".into()))
    );
    assert_eq!(
        changed_action(SITE_KEY, "s"),
        Some(SettingsAction::SiteChanged("s".into()))
    );
    assert_eq!(
        changed_action(&email_key(Bitbucket), "e"),
        Some(SettingsAction::EmailChanged(Bitbucket, "e".into()))
    );
    assert_eq!(
        changed_action(&token_key(Jira, 3), "t"),
        Some(SettingsAction::TokenEdited(Jira, true))
    );
    assert_eq!(
        changed_action(&token_key(Jira, 3), ""),
        Some(SettingsAction::TokenEdited(Jira, false))
    );
    assert_eq!(changed_action("other", "x"), None);
    assert_eq!(
        submit_action(PROMPT_KEY),
        Some(SettingsAction::PromptCommit)
    );
    assert_eq!(submit_action(SITE_KEY), Some(SettingsAction::SiteCommit));
    assert_eq!(submit_action(&email_key(Jira)), None);
    assert_eq!(token_service(&token_key(Bitbucket, 12)), Some(Bitbucket));
    assert_eq!(token_service(&email_key(Bitbucket)), None);
    assert_eq!(token_key(Jira, 0), "settings.token.jira.0");
    assert_eq!(email_key(Bitbucket), "settings.email.bitbucket");
}

#[test]
fn typed_token_stays_out_of_scene_model_and_debug() {
    use claude_sessions::hotkey::Hotkeys;
    use claude_sessions::views::settings::{SettingsView, build};

    let (_d, mut s, mut m) = setup();
    learn(&mut s, "a.atlassian.net");
    let action = changed_action(&token_key(Jira, 0), "s3cr3t-tok").unwrap();
    assert_eq!(action, SettingsAction::TokenEdited(Jira, true));
    assert!(!format!("{action:?}").contains("s3cr3t"));
    let mut effects = apply(&mut m, &mut s, action, SystemTime::now());
    effects.extend(apply(
        &mut m,
        &mut s,
        SettingsAction::Save(Jira),
        SystemTime::now(),
    ));
    assert!(matches!(&effects[..], [SettingsEffect::RunSave { .. }]));
    assert!(!format!("{m:?}{effects:?}").contains("s3cr3t"));
    let hotkeys = Hotkeys::load(&MemoryStore::default());
    let clock = |_: SystemTime| "11:02".to_string();
    let built = build(&SettingsView {
        model: &m,
        store: &s,
        hotkeys: &hotkeys,
        measure: &crate::support::FakeMeasure,
        clock: &clock,
        now: SystemTime::now(),
        max_h: 2000.0,
    });
    for n in &built.scene.nodes {
        assert!(!format!("{:?}{:?}", n.fields, n.tips).contains("s3cr3t"));
        for c in &n.cmds {
            if let DrawCmd::Text { text, .. } = c {
                assert!(!text.contains("s3cr3t"));
            }
        }
    }
}

#[test]
fn external_key_changes_only_with_connections_accounts_or_failed_hotkeys() {
    let (_d, mut s, m) = setup();
    let none = std::collections::BTreeSet::new();
    let now = SystemTime::now();
    let key = |s: &Store, failed| external_key(s, &m, failed, now);
    let base = key(&s, &none);
    assert_eq!(base, key(&s, &none));
    s.set_connection(Jira, ConnectionLine::Rejected);
    let rejected = key(&s, &none);
    assert_ne!(base, rejected);
    s.accounts.insert(Jira, "j@x".into());
    let with_account = key(&s, &none);
    assert_ne!(rejected, with_account);
    let failed = std::collections::BTreeSet::from(["open"]);
    assert_ne!(with_account, key(&s, &failed));
}

#[test]
fn the_chrome_switch_flips_the_store_and_persists() {
    let (_d, mut s, mut m) = setup();
    let kv = MemoryStore::default();
    let mut saved = settings::load(&kv, &mut s);
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::ToggleChromeAllow,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::Persist]);
    assert!(s.chrome_auto_allow);
    settings::persist_store(&kv, &mut saved, &s, DEFAULT_PROMPT);
    assert_eq!(kv.get_bool("chromeAutoAllow"), Some(true));
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::ToggleChromeAllow,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::Persist]);
    assert!(!s.chrome_auto_allow);
}

#[test]
fn toggling_auto_approve_asks_the_app_to_write() {
    let (_d, mut s, mut m) = setup();
    for on in [false, true] {
        s.auto_approve.on = on;
        let effects = apply(
            &mut m,
            &mut s,
            SettingsAction::ToggleAutoApprove,
            SystemTime::now(),
        );
        assert_eq!(effects, [SettingsEffect::SetAutoApprove(!on)]);
        // The switch moves only once the file is written.
        assert_eq!(s.auto_approve.on, on);
    }
}

#[test]
fn external_key_changes_with_the_auto_approve_files() {
    let (_d, mut s, mut m) = setup();
    let none = std::collections::BTreeSet::new();
    let now = SystemTime::now();
    let mut seen = vec![external_key(&s, &m, &none, now)];
    let mut changed = |s: &Store, m: &SettingsModel| {
        let key = external_key(s, m, &none, now);
        assert_ne!(Some(&key), seen.last());
        seen.push(key);
    };
    s.auto_approve.on = true;
    changed(&s, &m);
    s.auto_approve.hook_installed = true;
    changed(&s, &m);
    s.auto_approve.last = Some(LastApproval {
        at: now,
        command: "ls".into(),
        cwd: "/x".into(),
    });
    changed(&s, &m);
    m.auto_approve_failed = true;
    changed(&s, &m);
}

#[test]
fn a_failed_switch_write_stays_shown_until_one_succeeds() {
    let (dir, mut s, mut m) = setup();
    let paths = AutoApprovePaths::under(dir.path());
    let line = |m: &SettingsModel, s: &Store| auto_approve_line(m, s, &|_| String::new());
    let failed = ("Không đổi được công tắc".to_string(), ThemeColor::Red);
    // A file where the directory should be: the switch file cannot be created.
    std::fs::write(&paths.dir, "").unwrap();
    write_auto_approve(Some(&mut m), &mut s, &paths, true);
    assert!(!s.auto_approve.on);
    assert_eq!(line(&m, &s), failed);
    // What the tick does.
    s.auto_approve = paths.read();
    assert_eq!(line(&m, &s), failed);
    std::fs::remove_file(&paths.dir).unwrap();
    write_auto_approve(Some(&mut m), &mut s, &paths, true);
    assert!(s.auto_approve.on);
    assert_ne!(line(&m, &s), failed);
}

#[test]
fn turning_the_chrome_switch_on_without_permission_asks_for_it() {
    let (_d, mut s, mut m) = setup();
    s.chrome_no_permission = true;
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::ToggleChromeAllow,
        SystemTime::now(),
    );
    assert_eq!(
        e,
        vec![
            SettingsEffect::Persist,
            SettingsEffect::RequestAccessibility
        ]
    );
    // Turning it off never asks.
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::ToggleChromeAllow,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::Persist]);
}

#[test]
fn open_accessibility_opens_the_pane_and_reads_opened_for_three_seconds() {
    let (_d, mut s, mut m) = setup();
    let now = SystemTime::now();
    assert!(!m.just_opened(now));
    let e = apply(
        &mut m,
        &mut s,
        SettingsAction::OpenAccessibility,
        SystemTime::now(),
    );
    assert_eq!(e, vec![SettingsEffect::OpenAccessibility]);
    let clicked = m.accessibility_opened.unwrap();
    assert!(m.just_opened(clicked + Duration::from_secs(2)));
    assert!(!m.just_opened(clicked + Duration::from_secs(3)));
}

#[test]
fn external_key_changes_with_the_chrome_switch_press_permission_and_button() {
    let (_d, mut s, mut m) = setup();
    let none = std::collections::BTreeSet::new();
    let now = SystemTime::now();
    let mut seen = vec![external_key(&s, &m, &none, now)];
    let mut changed = |s: &Store, m: &SettingsModel, at| {
        let key = external_key(s, m, &none, at);
        assert_ne!(Some(&key), seen.last());
        seen.push(key);
    };
    s.chrome_auto_allow = true;
    changed(&s, &m, now);
    s.chrome_last = Some(LastPress {
        kind: LastKind::Failed,
        at: now,
        text: String::new(),
    });
    changed(&s, &m, now);
    s.chrome_no_permission = true;
    changed(&s, &m, now);
    apply(
        &mut m,
        &mut s,
        SettingsAction::OpenAccessibility,
        SystemTime::now(),
    );
    let clicked = m.accessibility_opened.unwrap();
    changed(&s, &m, clicked);
    changed(&s, &m, clicked + Duration::from_secs(3));
}
