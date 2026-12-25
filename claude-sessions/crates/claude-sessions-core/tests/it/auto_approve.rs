//! The widget's side of the auto-approve switch: the files it shares with `hooks/auto-approve.mjs`, on a temp directory.

use claude_sessions_core::auto_approve::{AutoApprovePaths, LastApproval};
use claude_sessions_core::shell::parse_iso_date;
use std::fs;

fn setup() -> (tempfile::TempDir, AutoApprovePaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = AutoApprovePaths::under(dir.path());
    (dir, paths)
}

fn write_last(paths: &AutoApprovePaths, text: &str) {
    fs::create_dir_all(&paths.dir).unwrap();
    fs::write(paths.dir.join("last.json"), text).unwrap();
}

#[test]
fn set_creates_and_removes_the_file() {
    let (dir, paths) = setup();
    assert!(!dir.path().join("auto-approve").exists());
    paths.set(true).unwrap();
    assert!(dir.path().join("auto-approve/on").is_file());
    paths.set(true).unwrap();
    paths.set(false).unwrap();
    assert!(!dir.path().join("auto-approve/on").exists());
    paths.set(false).unwrap();
}

#[test]
fn read_follows_the_file() {
    let (_dir, paths) = setup();
    assert!(!paths.read().on);
    paths.set(true).unwrap();
    assert!(paths.read().on);
    fs::remove_file(paths.dir.join("on")).unwrap();
    assert!(!paths.read().on);
}

#[test]
fn reads_the_last_approval() {
    let (_dir, paths) = setup();
    // As the hook writes it: `toISOString()`, with milliseconds.
    write_last(
        &paths,
        r#"{"at":"2026-12-25T08:57:46.123Z","command":"grep -n a b","session_id":"s","cwd":"/x/skills-repo","agent":null}
"#,
    );
    let read = paths.read();
    assert_eq!(
        read.last,
        Some(LastApproval {
            at: parse_iso_date("2026-12-25T08:57:46.123Z").unwrap(),
            command: "grep -n a b".into(),
            cwd: "/x/skills-repo".into(),
        })
    );
}

#[test]
fn bad_last_is_ignored() {
    let (_dir, paths) = setup();
    assert_eq!(paths.read().last, None, "missing file");
    for bad in [
        "",
        "{\"at\":\"2026-12-25T08:57:46.123Z\",\"comm",
        r#"{"command":"ls","cwd":"/x"}"#,
        r#"{"at":"yesterday","command":"ls","cwd":"/x"}"#,
        "[]",
    ] {
        write_last(&paths, bad);
        assert_eq!(paths.read().last, None, "{bad}");
    }
}

#[test]
fn hook_installed_is_the_hook_file() {
    let (dir, paths) = setup();
    assert!(!paths.read().hook_installed);
    fs::create_dir_all(dir.path().join("hooks")).unwrap();
    fs::write(dir.path().join("hooks/auto-approve.mjs"), "").unwrap();
    assert!(paths.read().hook_installed);
}

#[test]
fn set_reports_an_unwritable_directory() {
    let (dir, paths) = setup();
    fs::write(dir.path().join("auto-approve"), "a file, not a directory").unwrap();
    assert!(paths.set(true).is_err());
    assert!(!paths.read().on);
}
