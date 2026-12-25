use crate::support::*;
use claude_sessions_core::pull_requests::PRRef;
use claude_sessions_core::transcript_scanner::{ScanResult, ScanTarget, TranscriptScanner};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

fn size(url: &Path) -> u64 {
    fs::metadata(url).unwrap().len()
}

fn scan(scanner: &TranscriptScanner, url: &Path) -> ScanResult {
    scan_with(scanner, url, false).unwrap_or_default()
}

fn scan_with(scanner: &TranscriptScanner, url: &Path, chrome: bool) -> Option<ScanResult> {
    scanner.update(
        vec![ScanTarget {
            session_id: "a".into(),
            transcript: Some(url.to_path_buf()),
            size: Some(size(url)),
            chrome,
        }],
        SystemTime::now(),
    );
    scanner.take_snapshot().remove("a")
}

/// Keeps the temp dir alive next to the transcript path.
struct Transcript {
    _dir: tempfile::TempDir,
    path: PathBuf,
}

fn transcript(lines: &[String]) -> Transcript {
    let dir = make_temp_dir();
    let mut all = lines.to_vec();
    all.push(String::new());
    let path = write_transcript(dir.path(), FRONTEND, "a", &all);
    Transcript { _dir: dir, path }
}

fn scanner() -> TranscriptScanner {
    TranscriptScanner::new(false)
}

fn keys(r: &ScanResult) -> Vec<String> {
    let mut k: Vec<String> = r.tickets.keys().cloned().collect();
    k.sort();
    k
}

fn pr_ref(repo: &str, id: i64) -> PRRef {
    PRRef {
        workspace: "t".into(),
        repo: repo.into(),
        id,
    }
}

fn link(repo: &str, id: i64) -> String {
    format!("https://bitbucket.org/t/{repo}/pull-requests/{id}")
}

fn user(text: &str) -> String {
    user_line(text, false, None)
}

fn human(text: &str) -> String {
    user_line(text, false, Some("human"))
}

fn assistant(text: &str) -> String {
    assistant_line(Some(text), false)
}

fn notification(result: &str) -> String {
    notification_line(result, None, true)
}

fn notification_for(result: &str, id: &str) -> String {
    notification_line(result, Some(id), true)
}

fn agent(id: &str, sidechain: bool) -> String {
    tool_use_line(id, "Agent", json!({}), sidechain)
}

#[test]
fn prefilter_skips_non_text_lines() {
    let t = transcript(&[
        tool_use_line("1", "Bash", json!({}), false),
        tool_result_line("1"),
        json_line(
            json!({"type": "assistant", "message": {"content": [{"type": "thinking", "thinking": "x"}]}}),
        ),
        assistant_line(Some("side"), true),
        user_line("meta", true, None),
        ai_title_line("t"),
        user("one"),
        assistant("two"),
    ]);
    let s = scanner();
    scan(&s, &t.path);
    assert_eq!(s.parsed_lines(), 2);
}

#[test]
fn incremental_reads_only_appended() {
    let t = transcript(&[user("T6IR-1")]);
    let s = scanner();
    assert_eq!(keys(&scan(&s, &t.path)), ["T6IR-1"]);
    append(&t.path, &(user("T6IR-2") + "\n"));
    let r = scan(&s, &t.path);
    assert_eq!(keys(&r), ["T6IR-1", "T6IR-2"]);
    assert_eq!(s.parsed_lines(), 2);
}

#[test]
fn partial_line_waits_for_newline() {
    let t = transcript(&[user("T6IR-1")]);
    append(&t.path, &user("T6IR-2"));
    let s = scanner();
    assert_eq!(keys(&scan(&s, &t.path)), ["T6IR-1"]);
    assert_eq!(s.parsed_lines(), 1);
    append(&t.path, "\n");
    assert_eq!(keys(&scan(&s, &t.path)), ["T6IR-1", "T6IR-2"]);
}

#[test]
fn oversized_line_skipped() {
    let big = user(&"x".repeat(5 << 20));
    let t = transcript(&[user("T6IR-1"), big, user("T6IR-2")]);
    assert_eq!(keys(&scan(&scanner(), &t.path)), ["T6IR-1", "T6IR-2"]);
}

#[test]
fn mentions_by_source() {
    let summary = json_line(
        json!({"type": "user", "isCompactSummary": true, "message": {"content": "summary T6IR-3"}}),
    );
    let t = transcript(&[user("T6IR-1"), assistant("T6IR-2 T6IR-1"), summary]);
    let r = scan(&scanner(), &t.path);
    let m = &r.tickets;
    assert!(m["T6IR-1"].by_user);
    assert!(!m["T6IR-2"].by_user && !m["T6IR-3"].by_user);
    assert!(m["T6IR-1"].first < m["T6IR-2"].first);
    assert!(m["T6IR-2"].first < m["T6IR-3"].first);
    assert!(m["T6IR-1"].last > m["T6IR-2"].first && m["T6IR-1"].last < m["T6IR-3"].first);
}

#[test]
fn learns_jira_hosts() {
    let t = transcript(&[
        user("https://talosix.atlassian.net/browse/T6IR-1"),
        assistant("https://talosix.atlassian.net/jira/boards/1?selectedIssue=OPS-2"),
    ]);
    let r = scan(&scanner(), &t.path);
    let mut hosts: Vec<_> = r
        .jira_hosts
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    hosts.sort();
    assert_eq!(
        hosts,
        [
            ("OPS", "talosix.atlassian.net"),
            ("T6IR", "talosix.atlassian.net")
        ]
    );
}

#[test]
fn jira_host_lowercased_and_atlassian_wins() {
    let t = transcript(&[
        user("https://Evil.Example/browse/T6IR-1"),
        user("https://TaloSix.Atlassian.net/browse/T6IR-2"),
        user("https://Other.Example/browse/OPS-1"),
    ]);
    let r = scan(&scanner(), &t.path);
    let mut hosts: Vec<_> = r
        .jira_hosts
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    hosts.sort();
    assert_eq!(
        hosts,
        [("OPS", "other.example"), ("T6IR", "talosix.atlassian.net")]
    );
}

#[test]
fn claude_tickets_only_in_turns_you_started() {
    let t = transcript(&[
        user("start"),
        assistant("T6IR-1"),
        notification("agent report T6IR-2"),
        assistant("master has commits of T6IR-3"),
        human("ok"),
        assistant("T6IR-4"),
        notification_line("T6IR-5", None, false),
        assistant("T6IR-6"),
    ]);
    assert_eq!(keys(&scan(&scanner(), &t.path)), ["T6IR-1", "T6IR-4"]);
}

#[test]
fn notification_turn_inherits_launcher() {
    let t = transcript(&[
        human("tạo ticket"),
        agent("toolu_A", false),
        agent("toolu_S", true),
        notification_for("report T6IR-2", "toolu_A"),
        assistant("Created [T6IR-14804](https://talosix.atlassian.net/browse/T6IR-14804)"),
        notification_for("x", "toolu_S"),
        assistant("T6IR-9"),
    ]);
    let r = scan(&scanner(), &t.path);
    assert_eq!(keys(&r), ["T6IR-14804"]);
    assert!(!r.tickets["T6IR-14804"].by_user);
}

#[test]
fn notification_turn_inherits_chain() {
    let t = transcript(&[
        human("go"),
        agent("toolu_A", false),
        notification_for("a", "toolu_A"),
        agent("toolu_B", false),
        notification_for("b", "toolu_B"),
        assistant("T6IR-1"),
        notification("c"),
        agent("toolu_C", false),
        notification_for("d", "toolu_C"),
        assistant("T6IR-2"),
        notification_line("e", Some("toolu_A"), false),
        assistant("T6IR-3"),
    ]);
    assert_eq!(keys(&scan(&scanner(), &t.path)), ["T6IR-1", "T6IR-3"]);
}

#[test]
fn notification_turn_inherits_across_scans() {
    let s = scanner();
    let t = transcript(&[human("go"), agent("toolu_A", false)]);
    scan(&s, &t.path);
    let summary = json_line(
        json!({"type": "user", "isCompactSummary": true, "message": {"content": "summary"}}),
    );
    append(&t.path, &(summary + "\n"));
    append(&t.path, &(notification_for("r", "toolu_A") + "\n"));
    append(&t.path, &(assistant("T6IR-5") + "\n"));
    assert!(scan(&s, &t.path).tickets.contains_key("T6IR-5"));

    let raw = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_R","name":"Agent","input":{}}]}}"#;
    append(&t.path, &(raw.to_string() + "\n"));
    append(&t.path, &(notification_for("r", "toolu_R") + "\n"));
    append(&t.path, &(assistant("T6IR-6") + "\n"));
    assert!(scan(&s, &t.path).tickets.contains_key("T6IR-6"));
}

#[test]
fn notification_turn_keeps_pr_links() {
    let t = transcript(&[
        user("start"),
        notification("done"),
        assistant(&format!("PR {} for T6IR-7", link("a", 9))),
    ]);
    let r = scan(&scanner(), &t.path);
    assert!(r.tickets.is_empty());
    assert_eq!(r.pr_refs, [pr_ref("a", 9)]);
}

#[test]
fn shell_output_and_reminders_ignored() {
    let t = transcript(&[
        user("<bash-stdout>T6IR-5</bash-stdout>"),
        assistant("ok <system-reminder>T6IR-6</system-reminder>"),
    ]);
    assert!(scan(&scanner(), &t.path).tickets.is_empty());
}

#[test]
fn pr_links_and_refs() {
    let lines = [
        user(&format!("plain {}", link("a", 1))),
        tool_result_text_line(&format!("listing {}", link("b", 2))),
        user_line(&format!("meta {}", link("c", 3)), true, None),
        assistant_line(Some(&format!("side {}", link("d", 4))), true),
        assistant(&format!(
            "main {} https://github.com/x/y/pull/1",
            link("e", 5)
        )),
        user(&format!("<bash-stdout>{}</bash-stdout>", link("f", 6))),
        user(&format!(
            "  <local-command-stdout>{}</local-command-stdout>",
            link("g", 7)
        )),
        user(&format!("real {}", link("h", 8))),
    ];
    let r = scan(&scanner(), &transcript(&lines).path);
    assert_eq!(r.pr_refs, [pr_ref("a", 1), pr_ref("e", 5), pr_ref("h", 8)]);
    let links: Vec<&str> = r.pr_links.iter().map(|u| u.as_str()).collect();
    assert_eq!(
        links,
        [
            link("a", 1),
            link("e", 5),
            "https://github.com/x/y/pull/1".to_string(),
            link("h", 8)
        ]
    );
}

#[test]
fn pr_links_deduped_by_identity() {
    let lines = [
        user(&format!(
            "{} then {}/diff and {}/",
            link("a", 12),
            link("a", 12),
            link("a", 12)
        )),
        user(&format!(
            "https://github.com/x/y/pull/1 https://github.com/x/y/pull/1/files {}",
            link("a", 1)
        )),
    ];
    let r = scan(&scanner(), &transcript(&lines).path);
    let links: Vec<&str> = r.pr_links.iter().map(|u| u.as_str()).collect();
    assert_eq!(
        links,
        [
            link("a", 12),
            "https://github.com/x/y/pull/1".to_string(),
            link("a", 1)
        ]
    );
}

#[test]
fn session_published_before_larger_one_finishes() {
    let dir = make_temp_dir();
    let small = write_transcript(
        dir.path(),
        FRONTEND,
        "small",
        &[user("T6IR-1"), String::new()],
    );
    let filler = user(&"word ".repeat(200));
    let mut big_lines = vec![filler; 40_000];
    big_lines.push(String::new());
    let big = write_transcript(dir.path(), FRONTEND, "big", &big_lines);
    let s = TranscriptScanner::new(true);
    let (published_tx, published_rx) = mpsc::channel::<()>();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    s.set_on_publish(Box::new(move |id| {
        if id == "small" {
            published_tx.send(()).unwrap();
            let _ = release_rx.recv();
        }
    }));
    s.update(
        vec![
            ScanTarget {
                session_id: "small".into(),
                transcript: Some(small.clone()),
                size: Some(size(&small)),
                chrome: false,
            },
            ScanTarget {
                session_id: "big".into(),
                transcript: Some(big.clone()),
                size: Some(size(&big)),
                chrome: false,
            },
        ],
        SystemTime::now(),
    );
    let got_published = published_rx.recv_timeout(Duration::from_secs(10));
    let early = s.take_snapshot();
    release_tx.send(()).unwrap();
    // Wait for the worker to finish the second session before the scanner drops.
    let deadline = Instant::now() + Duration::from_secs(30);
    while !s.take_snapshot().contains_key("big") && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(got_published.is_ok());
    let mut small_keys: Vec<_> = early["small"].tickets.keys().cloned().collect();
    small_keys.sort();
    assert_eq!(small_keys, ["T6IR-1"]);
    assert!(!early.contains_key("big"));
}

#[test]
fn rewritten_file_rescanned() {
    let t = transcript(&[user(&format!("T6IR-1 {}", "x".repeat(200)))]);
    let s = scanner();
    assert_eq!(keys(&scan(&s, &t.path)), ["T6IR-1"]);
    fs::write(&t.path, user("T6IR-2") + "\n").unwrap();
    assert_eq!(keys(&scan(&s, &t.path)), ["T6IR-2"]);
}

#[test]
fn large_file_scan_time() {
    let dir = make_temp_dir();
    let path = dir.path().join("big.jsonl");
    let result = tool_result_text_line(&"r".repeat(2000)) + "\n";
    let mut data = Vec::new();
    while data.len() < 32 << 20 {
        data.extend_from_slice(result.as_bytes());
    }
    for i in 0..100 {
        data.extend_from_slice((user(&format!("T6IR-{}", i + 1)) + "\n").as_bytes());
    }
    fs::write(&path, &data).unwrap();
    let s = scanner();
    let start = Instant::now();
    let r = scan(&s, &path);
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(s.parsed_lines(), 100);
    assert_eq!(r.tickets.len(), 100);
}

fn at(cwd: &str) -> String {
    json_line(json!({"type": "user", "cwd": cwd, "message": {"content": "hi"}}))
}

fn tool_use_at(cwd: &str, sidechain: bool) -> String {
    json_line(
        json!({"type": "assistant", "cwd": cwd, "isSidechain": sidechain,
        "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {}}]}}),
    )
}

fn dirs(lines: &[String]) -> Vec<String> {
    scan(&scanner(), &transcript(lines).path).dirs
}

#[test]
fn dirs_are_distinct_and_most_recent_first() {
    assert_eq!(dirs(&[at("/a"), at("/b"), at("/a")]), ["/a", "/b"]);
}

#[test]
fn a_tool_use_line_moves_the_directory() {
    assert_eq!(dirs(&[at("/a"), tool_use_at("/b", false)]), ["/b", "/a"]);
}

#[test]
fn a_sidechain_line_does_not() {
    assert_eq!(dirs(&[at("/a"), tool_use_at("/b", true)]), ["/a"]);
}

#[test]
fn cwd_inside_message_text_is_ignored() {
    let nested = json_line(
        json!({"type": "user", "cwd": "/a", "toolUseResult": {"cwd": "/nested"},
        "message": {"content": [{"type": "tool_result", "tool_use_id": "t1"}]}}),
    );
    let only_nested = json_line(json!({"type": "user", "toolUseResult": {"cwd": "/nested"},
        "message": {"content": "x"}}));
    let lines = [
        at("/a"),
        user(r#"run {"cwd":"/text"}"#),
        nested,
        only_nested,
    ];
    assert_eq!(dirs(&lines), ["/a"]);
}

#[test]
fn appended_lines_continue_the_list() {
    let t = transcript(&[at("/a")]);
    let s = scanner();
    let first = scan(&s, &t.path);
    assert_eq!(first.dirs, ["/a"]);
    append(&t.path, &(tool_use_at("/b", false) + "\n"));
    let second = scan(&s, &t.path);
    assert_eq!(second.dirs, ["/b", "/a"]);
    assert_eq!(second.version, first.version);
}

#[test]
fn only_32_directories_are_kept() {
    let lines: Vec<String> = (0..40).map(|i| at(&format!("/d{i}"))).collect();
    let got = dirs(&lines);
    assert_eq!(got.len(), 32);
    assert_eq!(got[0], "/d39");
    assert_eq!(got[31], "/d8");
}

#[test]
fn unchanged_cwd_parses_nothing_more() {
    let t = transcript(&[tool_use_at("/a", false)]);
    let s = scanner();
    scan(&s, &t.path);
    let parsed = s.parsed_lines();
    let more = tool_use_at("/a", false) + "\n" + &tool_use_at("/a", false) + "\n";
    append(&t.path, &more);
    assert_eq!(scan(&s, &t.path).dirs, ["/a"]);
    assert_eq!(s.parsed_lines(), parsed);
}

fn clear() -> String {
    command_line("/clear", "")
}

fn chrome_call(sidechain: bool) -> String {
    tool_use_line("c", "mcp__chrome-devtools__new_page", json!({}), sidechain)
}

#[test]
fn a_clear_line_and_a_chrome_call_are_seen() {
    let t = transcript(&[clear(), user("hello")]);
    let s = scanner();
    let r = scan(&s, &t.path);
    assert!(r.after_clear && !r.used_chrome);
    let version = r.version;
    append(&t.path, &(chrome_call(false) + "\n"));
    let r = scan(&s, &t.path);
    assert!(r.after_clear && r.used_chrome);
    assert_eq!(r.version, version);
    append(&t.path, &(clear() + "\n"));
    let r = scan(&s, &t.path);
    assert!(r.after_clear && !r.used_chrome);
    assert_eq!(r.version, version);
}

#[test]
fn quoted_clear_text_is_not_a_clear() {
    let quoted = "<command-name>/clear</command-name>";
    let result = json_line(json!({"type": "user", "message": {"content": [
        {"type": "tool_result", "tool_use_id": "1", "content": quoted}]}}));
    let blocks = json_line(json!({"type": "user", "message": {"content": [
        {"type": "text", "text": quoted}]}}));
    let t = transcript(&[
        user(&format!("why does {quoted} show?")),
        result,
        blocks,
        assistant(quoted),
        user_line(quoted, true, None),
    ]);
    assert!(!scan(&scanner(), &t.path).after_clear);
}

#[test]
fn a_chrome_tool_name_in_an_input_is_not_a_use() {
    let name = "mcp__chrome-devtools__new_page";
    let input = json!({"type": "tool_use", "name": name});
    let result = json_line(json!({"type": "user", "message": {"content": [
        {"type": "tool_result", "tool_use_id": "1", "content": name}]}}));
    let t = transcript(&[
        clear(),
        tool_use_line("1", "Bash", input, false),
        tool_use_line("2", "chrome-devtools", json!({}), false),
        result,
        assistant(name),
    ]);
    assert!(!scan(&scanner(), &t.path).used_chrome);
}

#[test]
fn a_subagent_using_chrome_after_clear_counts() {
    let t = transcript(&[clear()]);
    let agent_file = write_subagent(&t.path, &agent("1", true));
    let s = scanner();
    let look = |chrome| scan_with(&s, &t.path, chrome).unwrap();
    assert!(!look(true).used_chrome);
    append(&agent_file, &(chrome_call(true) + "\n"));
    let parsed = s.parsed_lines();
    assert!(!look(false).used_chrome);
    assert_eq!(s.parsed_lines(), parsed);
    assert!(look(true).used_chrome);
}

// A read would move the file's offset past its call, so the call being found later shows it was left alone.
#[test]
fn no_subagent_file_is_read_without_a_clear() {
    let t = transcript(&[user("hello")]);
    write_subagent(&t.path, &chrome_call(true));
    let s = scanner();
    assert!(!scan_with(&s, &t.path, true).unwrap().used_chrome);
    append(&t.path, &(clear() + "\n"));
    assert!(scan_with(&s, &t.path, true).unwrap().used_chrome);
}

#[test]
fn no_subagent_file_is_read_once_chrome_use_is_known() {
    let t = transcript(&[clear(), chrome_call(false)]);
    write_subagent(&t.path, &chrome_call(true));
    let s = scanner();
    assert!(scan_with(&s, &t.path, true).unwrap().used_chrome);
    append(&t.path, &(clear() + "\n"));
    assert!(scan_with(&s, &t.path, true).unwrap().used_chrome);
}

#[test]
fn the_last_custom_title_wins() {
    let t = transcript(&[custom_title_line("first"), custom_title_line("second")]);
    let s = scanner();
    let before = scan(&s, &t.path);
    assert_eq!(before.custom_title.as_deref(), Some("second"));
    append(&t.path, &(custom_title_line("third") + "\n"));
    let after = scan(&s, &t.path);
    assert_eq!(after.custom_title.as_deref(), Some("third"));
    assert_eq!(after.version, before.version);
}

#[test]
fn custom_title_is_found_far_from_the_end() {
    let mut lines = vec![custom_title_line("tên đã đặt")];
    lines.extend(std::iter::repeat_n(assistant(&"x".repeat(1000)), 320));
    let t = transcript(&lines);
    assert!(size(&t.path) > 300_000);
    let r = scan(&scanner(), &t.path);
    assert_eq!(r.custom_title.as_deref(), Some("tên đã đặt"));
}

#[test]
fn quoted_custom_title_is_not_a_name() {
    let quoted = custom_title_line("quoted");
    let t = transcript(&[user(&quoted), tool_result_text_line(&quoted)]);
    assert_eq!(scan(&scanner(), &t.path).custom_title, None);
}

#[test]
fn an_empty_custom_title_clears_the_name() {
    let t = transcript(&[custom_title_line("old"), custom_title_line("")]);
    assert_eq!(scan(&scanner(), &t.path).custom_title, None);
}
