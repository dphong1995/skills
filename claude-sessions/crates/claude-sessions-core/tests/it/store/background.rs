//! Background jobs: a watched job is an ordinary row; only an unwatched job goes to `snapshot.background`.

use super::*;
use claude_sessions_core::agents::AgentEntry;
use claude_sessions_core::procs::{ProcTable, SessionProcs};
use serde_json::json;
use std::process::{Child, Command};

const VIEWER: &str = "f9ad1ce1-f8a9-479a-8a72-1108c73f4733";
const JOB: &str = "eea5776c-b76f-4633-a47a-fbb84507b3eb";
const ORPHAN: &str = "b8aa8b4a-c9f7-4935-82d2-bcc859f50522";
const CWD: &str = "/Users/phong/talo6-dct-frontend";

fn sleeper() -> Child {
    Command::new("/bin/sleep").arg("60").spawn().unwrap()
}

fn end(mut c: Child) {
    c.kill().unwrap();
    c.wait().unwrap();
}

fn put_json(dir: &std::path::Path, file: &str, o: serde_json::Value) {
    std::fs::write(
        dir.join(format!("{file}.json")),
        serde_json::to_vec(&o).unwrap(),
    )
    .unwrap();
}

fn viewer(dir: &std::path::Path, pid: i32, status: &str) {
    put_json(
        dir,
        VIEWER,
        json!({"pid": pid, "sessionId": VIEWER, "cwd": CWD, "kind": "interactive",
            "name": "talo6-dct-frontend-2d", "nameSource": "derived", "status": status, "startedAt": 1000.0,
            "parkedJobId": "eea5776c", "entrypoint": "cli"}),
    );
}

fn job(dir: &std::path::Path, pid: i32, status: &str) {
    put_json(
        dir,
        JOB,
        json!({"pid": pid, "sessionId": JOB, "kind": "bg", "name": "eea5776c",
            "jobId": "eea5776c", "unwatched": true, "status": status}),
    );
}

fn orphan(dir: &std::path::Path, pid: i32) {
    put_json(
        dir,
        ORPHAN,
        json!({"pid": pid, "sessionId": ORPHAN, "kind": "bg", "name": "role_home",
            "jobId": "b8aa8b4a", "cwd": CWD, "status": "idle", "startedAt": 1000.0}),
    );
}

fn plain(dir: &std::path::Path, pid: i32) {
    put_json(
        dir,
        "65d2e58b",
        json!({"pid": pid, "sessionId": "65d2e58b", "kind": "interactive", "name": "skills-repo-12",
            "status": "idle", "startedAt": 1000.0, "entrypoint": "cli"}),
    );
}

fn reply(projects: &std::path::Path, id: &str, text: &str) {
    write_transcript(projects, CWD, id, &[assistant_line(Some(text), false)]);
}

const PLAIN: &str = "65d2e58b";

fn agent(id: &str) -> AgentEntry {
    AgentEntry {
        session_id: id.into(),
        kind: String::new(),
        pid: 0,
    }
}

fn names(store: &Store) -> Vec<String> {
    let mut n: Vec<String> = store.sessions.iter().map(|s| s.name.clone()).collect();
    n.sort();
    n
}

/// The 10:11 files: a viewer that parked eea5776c, that unwatched job, the watched role_home job and a plain tab.
fn tabs(dir: &std::path::Path, projects: &std::path::Path, kids: &[Child]) {
    let pid = |i: usize| kids[i].id() as i32;
    viewer(dir, pid(0), "idle");
    job(dir, pid(1), "idle");
    orphan(dir, pid(2));
    plain(dir, pid(3));
    reply(projects, ORPHAN, "orphan reply");
}

/// Stores a list fetched now for the session files the store saw at its last refresh.
fn set_list(store: &mut Store, ids: &[&str]) {
    let sent = store.agents_sent(SystemTime::now());
    store.set_agents(Some(ids.iter().map(|i| agent(i)).collect()), sent);
}

fn four() -> Vec<Child> {
    (0..4).map(|_| sleeper()).collect()
}

#[test]
fn tabs_show_the_watched_job_not_the_viewer() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    assert!(store.snapshot().background.is_empty());
    // The same with an agents list fetched after every startedAt that holds only the watched job and the plain tab.
    set_list(&mut store, &[ORPHAN, PLAIN]);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    assert!(store.snapshot().background.is_empty());
    kids.into_iter().for_each(end);
}

#[test]
fn parked_job_with_transcript_goes_to_chay_nen() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    reply(projects.path(), JOB, "from the job");
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    let bg = store.snapshot().background;
    assert_eq!(bg.len(), 1);
    assert_eq!(bg[0].id, JOB);
    assert_eq!(bg[0].job_id, "eea5776c");
    kids.into_iter().for_each(end);
}

#[test]
fn watched_job_is_an_ordinary_row() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    orphan(dir.path(), a.id() as i32);
    reply(projects.path(), ORPHAN, "orphan reply");
    store.refresh(SystemTime::now());
    assert_eq!(store.sessions.len(), 1);
    let s = &store.sessions[0];
    assert_eq!(s.id, ORPHAN);
    assert_eq!(s.status, "idle");
    assert_eq!(s.last_reply.as_deref(), Some("orphan reply"));
    assert!(store.snapshot().background.is_empty());
    end(a);
}

#[test]
fn new_session_shows_before_the_agents_list_knows_it() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    set_list(&mut store, &[ORPHAN]);
    // The file appeared after the fetch was sent: the list cannot cover it.
    put_json(
        dir.path(),
        PLAIN,
        json!({"pid": a.id(), "sessionId": PLAIN, "kind": "interactive", "name": "fresh",
            "status": "idle", "startedAt": 1000.0, "entrypoint": "cli"}),
    );
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["fresh"]);
    end(a);
}

#[test]
fn clear_in_the_same_file_shows_the_new_session_at_once() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    store.refresh(SystemTime::now());
    set_list(&mut store, &[ORPHAN]);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home"]);
    // /clear: same file, same startedAt, new sessionId.
    put_json(
        dir.path(),
        "65d2e58b",
        json!({"pid": kids[3].id(), "sessionId": "cleared", "kind": "interactive", "name": "cleared",
            "status": "idle", "startedAt": 1000.0, "entrypoint": "cli"}),
    );
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["cleared", "role_home"]);
    kids.into_iter().for_each(end);
}

#[test]
fn only_cli_sessions_are_hidden_by_the_list() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    put_json(
        dir.path(),
        "65d2e58b",
        json!({"pid": kids[3].id(), "sessionId": PLAIN, "kind": "interactive", "name": "in vscode",
            "status": "idle", "startedAt": 1000.0, "entrypoint": "claude-vscode"}),
    );
    store.refresh(SystemTime::now());
    set_list(&mut store, &[ORPHAN]);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["in vscode", "role_home"]);
    kids.into_iter().for_each(end);
}

#[test]
fn an_empty_or_foreign_list_is_not_used() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    store.refresh(SystemTime::now());
    set_list(&mut store, &[]);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    set_list(&mut store, &["unknown"]);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    kids.into_iter().for_each(end);
}

#[test]
fn an_old_list_or_a_dead_fetcher_falls_back_to_files() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    let t0 = SystemTime::now();
    store.refresh(t0);
    let sent = store.agents_sent(t0);
    store.set_agents(Some(vec![agent(ORPHAN)]), sent);
    store.refresh(secs(t0, 59));
    assert_eq!(names(&store), ["role_home"]);
    store.refresh(secs(t0, 61));
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    store.refresh(secs(t0, 62));
    let sent = store.agents_sent(secs(t0, 62));
    store.set_agents(Some(vec![agent(ORPHAN)]), sent);
    store.refresh(secs(t0, 63));
    assert_eq!(names(&store), ["role_home"]);
    store.clear_agents();
    store.refresh(secs(t0, 64));
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    kids.into_iter().for_each(end);
}

#[test]
fn a_list_from_the_future_is_not_used_and_a_fetch_is_due() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    let t0 = SystemTime::now();
    store.refresh(secs(t0, 100));
    let sent = store.agents_sent(secs(t0, 100));
    store.set_agents(Some(vec![agent(ORPHAN)]), sent);
    // The wall clock moved back: the list is older than any age, so the files decide and a refetch is due.
    store.refresh(t0);
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    assert!(store.agents_due());
    kids.into_iter().for_each(end);
}

#[test]
fn agents_list_hides_what_it_omits() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    store.refresh(SystemTime::now());
    set_list(&mut store, &[ORPHAN]);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home"]);
    kids.into_iter().for_each(end);
}

#[test]
fn agents_failure_falls_back_to_files() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    store.refresh(SystemTime::now());
    let sent = store.agents_sent(SystemTime::now());
    store.set_agents(None, sent);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    // A failure after a good list keeps the list.
    set_list(&mut store, &[ORPHAN]);
    let sent = store.agents_sent(SystemTime::now());
    store.set_agents(None, sent);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home"]);
    kids.into_iter().for_each(end);
}

#[test]
fn viewer_shown_when_no_watched_job() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let (a, b) = (sleeper(), sleeper());
    viewer(dir.path(), a.id() as i32, "idle");
    job(dir.path(), b.id() as i32, "busy");
    reply(projects.path(), JOB, "from the job");
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["talo6-dct-frontend-2d"]);
    assert_eq!(store.snapshot().background.len(), 1);
    end(a);
    end(b);
}

#[test]
fn agents_due_follows_the_session_files() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let t0 = SystemTime::now();
    store.refresh(t0);
    assert!(!store.agents_due());
    let a = sleeper();
    plain(dir.path(), a.id() as i32);
    store.refresh(t0);
    assert!(store.agents_due());
    store.set_agents(Some(vec![]), store.agents_sent(t0));
    assert!(!store.agents_due());
    store.refresh(secs(t0, 31));
    assert!(store.agents_due());
    end(a);
}

#[test]
fn agents_due_ignores_status_rewrites_and_keeps_a_gap() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let t0 = SystemTime::now();
    let (a, b) = (sleeper(), sleeper());
    plain(dir.path(), a.id() as i32);
    store.refresh(t0);
    store.set_agents(Some(vec![]), store.agents_sent(t0));
    // Only the status changes: the file is rewritten but nothing the list depends on moved.
    put_json(
        dir.path(),
        "65d2e58b",
        json!({"pid": a.id(), "sessionId": "65d2e58b", "kind": "interactive", "name": "skills-repo-12",
            "status": "busy", "startedAt": 1000.0, "entrypoint": "cli", "statusUpdatedAt": 5000.0}),
    );
    store.refresh(secs(t0, 5));
    assert!(!store.agents_due());
    // A new session file is due, but not within 2 s of the last fetch.
    put_json(
        dir.path(),
        VIEWER,
        json!({"pid": b.id(), "sessionId": VIEWER, "kind": "interactive", "name": "v", "status": "idle"}),
    );
    store.refresh(secs(t0, 1));
    assert!(!store.agents_due());
    store.refresh(secs(t0, 3));
    assert!(store.agents_due());
    end(a);
    end(b);
}

#[test]
fn orphan_job_without_transcript_is_hidden() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    job(dir.path(), a.id() as i32, "idle");
    store.refresh(SystemTime::now());
    assert!(store.sessions.is_empty());
    assert!(store.snapshot().background.is_empty());
    end(a);
}

#[test]
fn files_without_kind_are_unchanged() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    write_session(dir.path(), "a", me(), "idle", 5.0, "plain", FRONTEND);
    store.refresh(SystemTime::now());
    assert_eq!(store.sessions.len(), 1);
    assert_eq!(store.sessions[0].kind, None);
    assert!(store.snapshot().background.is_empty());
}

fn put_orphan(
    dir: &std::path::Path,
    id: &str,
    job: &str,
    pid: i32,
    status_at_ms: f64,
    started_ms: f64,
) {
    put_json(
        dir,
        id,
        json!({"pid": pid, "sessionId": id, "kind": "bg", "name": id, "jobId": job, "cwd": CWD,
            "unwatched": true, "status": "idle", "statusUpdatedAt": status_at_ms, "startedAt": started_ms}),
    );
}

#[test]
fn unwatched_job_without_transcript_keeps_its_lookup_memo() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    job(dir.path(), a.id() as i32, "idle");
    store.refresh(SystemTime::now());
    store.refresh(SystemTime::now());
    assert_eq!(store.cache_counts()["urlTried"], 1);
    end(a);
}

#[test]
fn processes_of_an_unwatched_job_are_not_leftovers() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids: Vec<Child> = (0..2).map(|_| sleeper()).collect();
    let pid = |i: usize| kids[i].id() as i32;
    orphan(dir.path(), pid(0));
    job(dir.path(), pid(1), "busy");
    store.refresh(SystemTime::now());
    let live = store.live_pids();
    assert_eq!(live.get(ORPHAN), Some(&pid(0)));
    assert_eq!(live.get(JOB), Some(&pid(1)));
    let mut table = ProcTable::default();
    table.live.insert(
        ORPHAN.to_string(),
        SessionProcs {
            session: ORPHAN.to_string(),
            commands: vec![],
            claude_and_mcp: None,
            pwd: None,
            started_us: 1,
        },
    );
    store.set_procs(table);
    let snap = store.snapshot();
    assert_eq!(
        snap.procs.get(ORPHAN).map(|p| p.session.as_str()),
        Some(ORPHAN)
    );
    kids.into_iter().for_each(end);
}

/// A viewer has no row, but its claude runs on: its processes stay with a live session, and its connections to Chrome
/// are Claude's.
#[test]
fn hidden_viewer_still_counts_as_a_live_claude() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids = four();
    tabs(dir.path(), projects.path(), &kids);
    let viewer_pid = kids[0].id() as i32;
    let pid = Some(viewer_pid);
    // Hidden by the session files.
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    assert_eq!(store.live_pids().get(VIEWER).copied(), pid);
    assert_eq!(
        store.claudes().get(&viewer_pid).map(String::as_str),
        Some(VIEWER)
    );
    // Hidden by the agents list.
    set_list(&mut store, &[ORPHAN, PLAIN]);
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["role_home", "skills-repo-12"]);
    assert_eq!(store.live_pids().get(VIEWER).copied(), pid);
    assert_eq!(
        store.claudes().get(&viewer_pid).map(String::as_str),
        Some(VIEWER)
    );
    kids.into_iter().for_each(end);
}

#[test]
fn background_rows_keep_started_order_when_status_flips() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let (a, b) = (sleeper(), sleeper());
    // `since` order (j2 newer) differs from started order (j1 newer).
    put_orphan(
        dir.path(),
        "j1-session",
        "aaaaaaaa",
        a.id() as i32,
        1_000.0,
        9_000.0,
    );
    put_orphan(
        dir.path(),
        "j2-session",
        "bbbbbbbb",
        b.id() as i32,
        5_000.0,
        2_000.0,
    );
    reply(projects.path(), "j1-session", "one");
    reply(projects.path(), "j2-session", "two");
    store.refresh(SystemTime::now());
    let order: Vec<String> = store
        .snapshot()
        .background
        .iter()
        .map(|r| r.job_id.clone())
        .collect();
    assert_eq!(order, ["aaaaaaaa", "bbbbbbbb"]);
    end(a);
    end(b);
}

#[test]
fn closed_list_does_not_repeat_a_running_background_row() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let (a, b) = (sleeper(), sleeper());
    put_json(
        dir.path(),
        JOB,
        json!({"pid": a.id(), "sessionId": JOB, "cwd": CWD, "kind": "interactive", "name": "was a tab",
            "status": "idle"}),
    );
    store.refresh(SystemTime::now());
    end(a);
    store.refresh(SystemTime::now());
    assert_eq!(store.snapshot().closed.len(), 1);
    job(dir.path(), b.id() as i32, "idle");
    reply(projects.path(), JOB, "from the job");
    store.refresh(SystemTime::now());
    let snap = store.snapshot();
    assert_eq!(snap.background.len(), 1);
    assert!(snap.closed_rows.iter().all(|r| r.id != JOB));
    end(b);
}

#[test]
fn only_background_jobs_keep_the_widget_shown() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    job(dir.path(), a.id() as i32, "idle");
    reply(projects.path(), JOB, "job reply");
    let t0 = SystemTime::now();
    store.refresh(t0);
    store.refresh(secs(t0, 3600));
    assert_eq!(store.snapshot().background.len(), 1);
    assert!(!store.hidden());
    end(a);
}

#[test]
fn every_running_claude_is_listed_by_pid() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let mut kids: Vec<Child> = (0..6).map(|_| sleeper()).collect();
    let pids: Vec<i32> = kids.iter().map(|k| k.id() as i32).collect();
    // One conversation in two processes; `old` has the earlier status.
    for (file, pid, at) in [("old", pids[0], 1_000.0), ("new", pids[1], 9_000.0)] {
        put_json(
            dir.path(),
            file,
            json!({"pid": pid, "sessionId": PLAIN, "kind": "interactive", "name": file, "status": "idle",
                "statusUpdatedAt": at, "entrypoint": "cli"}),
        );
    }
    viewer(dir.path(), pids[2], "idle");
    job(dir.path(), pids[3], "idle");
    orphan(dir.path(), pids[4]);
    put_json(
        dir.path(),
        "spare",
        json!({"pid": pids[5], "sessionId": "spare", "spare": true}),
    );
    store.refresh(SystemTime::now());
    assert_eq!(names(&store), ["new", "role_home"]);
    let claude = |pid: i32, id: &str| (pid, id.to_string());
    let mut all = std::collections::HashMap::from([
        claude(pids[0], PLAIN),
        claude(pids[1], PLAIN),
        claude(pids[2], VIEWER),
        claude(pids[3], JOB),
        claude(pids[4], ORPHAN),
    ]);
    assert_eq!(store.claudes(), all);
    assert_eq!(store.live_pids().get(PLAIN), Some(&pids[1]));
    end(kids.remove(0));
    store.refresh(SystemTime::now());
    all.remove(&pids[0]);
    assert_eq!(store.claudes(), all);
    kids.into_iter().for_each(end);
}
