//! Background jobs: a viewer tab and its parked job are one row; a job with no viewer goes to `snapshot.background`.

use super::*;
use claude_sessions_core::feed::FeedMonitor;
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
            "name": "talo6-dct-frontend-2d", "nameSource": "derived", "status": status,
            "parkedJobId": "eea5776c"}),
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
            "jobId": "b8aa8b4a", "status": "idle"}),
    );
}

fn plain(dir: &std::path::Path, pid: i32) {
    put_json(
        dir,
        "65d2e58b",
        json!({"pid": pid, "sessionId": "65d2e58b", "kind": "interactive", "name": "skills-repo-12",
            "status": "idle"}),
    );
}

fn reply(projects: &std::path::Path, id: &str, text: &str) {
    write_transcript(projects, CWD, id, &[assistant_line(Some(text), false)]);
}

#[test]
fn cmux_tabs_show_one_row_each() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids: Vec<Child> = (0..4).map(|_| sleeper()).collect();
    let pid = |i: usize| kids[i].id() as i32;
    viewer(dir.path(), pid(0), "idle");
    job(dir.path(), pid(1), "idle");
    orphan(dir.path(), pid(2));
    plain(dir.path(), pid(3));
    reply(projects.path(), JOB, "from the job");
    reply(projects.path(), ORPHAN, "orphan reply");
    store.refresh(SystemTime::now());
    let snap = store.snapshot();
    let mut names: Vec<&str> = snap.sessions.iter().map(|s| s.name.as_str()).collect();
    names.sort();
    assert_eq!(names, vec!["skills-repo-12", "talo6-dct-frontend-2d"]);
    assert!(snap.sessions.iter().all(|s| s.id != JOB));
    assert_eq!(snap.background.len(), 1);
    assert_eq!(snap.background[0].name, "role_home");
    assert_eq!(snap.background[0].job_id, "b8aa8b4a");
    assert_eq!(snap.background[0].id, ORPHAN);
    kids.into_iter().for_each(end);
}

#[test]
fn merged_row_keeps_viewer_id_and_pid() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let (a, b) = (sleeper(), sleeper());
    viewer(dir.path(), a.id() as i32, "idle");
    job(dir.path(), b.id() as i32, "busy");
    reply(projects.path(), JOB, "from the job");
    store.refresh(SystemTime::now());
    assert_eq!(store.sessions.len(), 1);
    let s = &store.sessions[0];
    assert_eq!(s.id, VIEWER);
    assert_eq!(s.pid, a.id() as i32);
    assert_eq!(s.conversation(), JOB);
    assert_eq!(s.status, "busy");
    put_json(
        dir.path(),
        JOB,
        json!({"pid": b.id(), "sessionId": JOB, "kind": "bg", "name": "eea5776c",
            "jobId": "eea5776c", "status": "idle"}),
    );
    store.refresh(SystemTime::now());
    assert_eq!(
        store.sessions[0].last_reply.as_deref(),
        Some("from the job")
    );
    end(a);
    end(b);
}

#[test]
fn viewer_without_live_job_keeps_its_row() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    viewer(dir.path(), a.id() as i32, "idle");
    job(dir.path(), 999_999, "idle");
    store.refresh(SystemTime::now());
    assert_eq!(store.sessions.len(), 1);
    assert_eq!(store.sessions[0].id, VIEWER);
    assert_eq!(store.sessions[0].conversation(), VIEWER);
    assert!(store.snapshot().background.is_empty());
    end(a);
}

#[test]
fn orphan_job_without_transcript_is_hidden() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    orphan(dir.path(), a.id() as i32);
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
    assert_eq!(store.sessions[0].conversation(), "a");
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
            "status": "idle", "statusUpdatedAt": status_at_ms, "startedAt": started_ms}),
    );
}

#[test]
fn feed_question_of_the_job_reaches_the_merged_row() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let t = FakeFeedTransport::new();
    *t.items.lock().unwrap() = vec![feed_item("R1", JOB, SystemTime::now())];
    let mut store = make_store_with(
        dir.path(),
        StoreSetup {
            projects: Some(projects.path().into()),
            feed: Some(FeedMonitor::without_worker(t.clone())),
            ..Default::default()
        },
    );
    let (a, b) = (sleeper(), sleeper());
    viewer(dir.path(), a.id() as i32, "idle");
    job(dir.path(), b.id() as i32, "busy");
    store.refresh(SystemTime::now());
    assert_eq!(store.sessions.len(), 1);
    let s = &store.sessions[0];
    assert_eq!(s.id, VIEWER);
    assert_eq!(
        s.question.as_ref().map(|q| q.request_id.as_str()),
        Some("R1")
    );
    assert!(s.question_live);
    end(a);
    end(b);
}

#[test]
fn orphan_job_without_transcript_keeps_its_lookup_memo() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    orphan(dir.path(), a.id() as i32);
    store.refresh(SystemTime::now());
    store.refresh(SystemTime::now());
    assert_eq!(store.cache_counts()["urlTried"], 1);
    end(a);
}

#[test]
fn job_processes_show_under_the_merged_row_and_orphans_count_as_live() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let kids: Vec<Child> = (0..3).map(|_| sleeper()).collect();
    let pid = |i: usize| kids[i].id() as i32;
    viewer(dir.path(), pid(0), "idle");
    job(dir.path(), pid(1), "busy");
    orphan(dir.path(), pid(2));
    store.refresh(SystemTime::now());
    let live = store.live_pids();
    assert_eq!(live.get(VIEWER), Some(&pid(0)));
    assert_eq!(live.get(JOB), Some(&pid(1)));
    assert_eq!(live.get(ORPHAN), Some(&pid(2)));
    // The row stays keyed by the viewer for focus and surfaces.
    assert_eq!(store.pid_of(JOB), None);
    let mut table = ProcTable::default();
    table.live.insert(
        JOB.to_string(),
        SessionProcs {
            session: JOB.to_string(),
            commands: vec![],
            claude_and_mcp: None,
            pwd: None,
            started_us: 1,
        },
    );
    store.set_procs(table);
    let snap = store.snapshot();
    assert_eq!(
        snap.procs.get(VIEWER).map(|p| p.session.as_str()),
        Some(JOB)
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
    let order = |s: &Store| -> Vec<String> {
        s.snapshot()
            .background
            .iter()
            .map(|r| r.job_id.clone())
            .collect()
    };
    assert_eq!(order(&store), ["aaaaaaaa", "bbbbbbbb"]);
    end(a);
    end(b);
}

#[test]
fn closed_merged_tab_resumes_the_job_conversation_and_is_not_listed_while_the_job_runs() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let (a, b) = (sleeper(), sleeper());
    viewer(dir.path(), a.id() as i32, "idle");
    job(dir.path(), b.id() as i32, "idle");
    reply(projects.path(), JOB, "from the job");
    store.refresh(SystemTime::now());
    assert_eq!(store.sessions.len(), 1);
    end(a);
    store.refresh(SystemTime::now());
    let snap = store.snapshot();
    assert_eq!(snap.closed.len(), 1);
    assert_eq!(snap.closed[0].id, JOB);
    // The job is a live background row now: `Vừa đóng` does not list it a second time.
    assert_eq!(snap.background.len(), 1);
    assert_eq!(snap.background[0].id, JOB);
    assert!(snap.closed_rows.iter().all(|r| r.id != JOB));
    end(b);
}

#[test]
fn reopening_a_closed_merged_tab_takes_its_job_out_of_the_closed_list() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let (a, b) = (sleeper(), sleeper());
    viewer(dir.path(), a.id() as i32, "idle");
    job(dir.path(), b.id() as i32, "idle");
    reply(projects.path(), JOB, "from the job");
    store.refresh(SystemTime::now());
    end(a);
    store.refresh(SystemTime::now());
    assert_eq!(store.snapshot().closed.len(), 1);
    // `claude attach`: a new viewer parks the same job and merges with it.
    let c = sleeper();
    put_json(
        dir.path(),
        "second-viewer",
        json!({"pid": c.id(), "sessionId": "second-viewer", "cwd": CWD, "kind": "interactive",
            "name": "again", "status": "idle", "parkedJobId": "eea5776c"}),
    );
    store.refresh(SystemTime::now());
    let snap = store.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    assert_eq!(snap.sessions[0].conversation(), JOB);
    assert!(snap.closed.is_empty(), "{:?}", snap.closed);
    end(b);
    end(c);
}

#[test]
fn only_background_jobs_keep_the_widget_shown() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let a = sleeper();
    orphan(dir.path(), a.id() as i32);
    reply(projects.path(), ORPHAN, "orphan reply");
    let t0 = SystemTime::now();
    store.refresh(t0);
    store.refresh(secs(t0, 3600));
    assert_eq!(store.snapshot().background.len(), 1);
    assert!(!store.hidden());
    end(a);
}

#[test]
fn activity_follows_the_conversation_when_a_viewer_parks_a_job() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut store = with_projects(dir.path(), projects.path());
    let (a, b) = (sleeper(), sleeper());
    let bash = |cmd: &str| tool_use_line("t1", "Bash", json!({"command": cmd}), false);
    write_transcript(
        projects.path(),
        CWD,
        VIEWER,
        &[bash("viewer-cmd"), String::new()],
    );
    put_json(
        dir.path(),
        VIEWER,
        json!({"pid": a.id(), "sessionId": VIEWER, "cwd": CWD, "kind": "interactive",
            "name": "v", "status": "busy"}),
    );
    store.refresh(SystemTime::now());
    assert_eq!(
        store.sessions[0].activity.as_deref(),
        Some("Bash: viewer-cmd")
    );
    // The viewer parks a job: the row now reads the job's transcript, longer than the viewer's.
    viewer(dir.path(), a.id() as i32, "busy");
    job(dir.path(), b.id() as i32, "busy");
    let filler = assistant_line(Some(&"x".repeat(300)), false);
    write_transcript(
        projects.path(),
        CWD,
        JOB,
        &[bash("job-cmd"), filler.clone(), filler, String::new()],
    );
    store.refresh(SystemTime::now());
    assert_eq!(store.sessions[0].conversation(), JOB);
    assert_eq!(store.sessions[0].activity.as_deref(), Some("Bash: job-cmd"));
    end(a);
    end(b);
}
