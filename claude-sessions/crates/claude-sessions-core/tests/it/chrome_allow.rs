//! Which dialogs the widget may press, against a scripted Chrome: nothing here touches a process or a window.

use crate::support::*;
use claude_sessions_core::chrome_allow::{
    Client, Env, LastKind, Look, Mcp, Outcome, Peer, State, claude_mcps, run_once, shim_candidates,
};
use claude_sessions_core::procs::{RawProc, Scan};
use claude_sessions_core::store::Store;
use claude_sessions_core::transcript_scanner::TranscriptScanner;
use serde_json::json;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CHROME: i32 = 500;
const SHIM: i32 = 550;
const EDITOR: i32 = 600;
/// The port Chrome listens on.
const PORT: u16 = 9222;
const MS: Duration = Duration::from_millis(1);

fn proc(pid: i32, ppid: i32, start_us: u64, argv: &[&str]) -> RawProc {
    RawProc {
        pid,
        ppid,
        start_us,
        argv: argv.iter().map(|a| a.to_string()).collect(),
        ..RawProc::default()
    }
}

fn scan(procs: Vec<RawProc>) -> Scan {
    Scan {
        procs,
        ..Scan::default()
    }
}

fn chain() -> Vec<RawProc> {
    vec![
        proc(10, 1, 1, &["claude"]),
        proc(11, 10, 2, &["npm exec chrome-devtools-mcp@latest"]),
        proc(12, 11, 3, &["chrome-devtools-mcp"]),
    ]
}

fn claudes() -> HashMap<i32, String> {
    HashMap::from([(10, "a".to_string())])
}

fn mcp(pid: i32, session: &str) -> Mcp {
    Mcp {
        pid,
        start_us: pid as u64,
        session: session.into(),
    }
}

/// A loopback address.
fn local(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn client(pid: i32, local_port: u16) -> Client {
    Client {
        pid,
        start_us: pid as u64,
        local: local(local_port),
        remote: local(PORT),
    }
}

fn knowing(clients: &[Client]) -> State {
    let mut state = State::default();
    state.started = true;
    state.known.extend(clients);
    state.allowed.extend(clients);
    state
}

type Change = Box<dyn FnOnce(&mut Fake)>;

/// A scripted Chrome: `clients` are the sockets of MCP processes, `peers` what Chrome accepted, `dialogs` the open
/// ones (the first is found). Time passes only in `wait`.
struct Fake {
    start: SystemTime,
    elapsed: Duration,
    later: VecDeque<(Duration, Change)>,
    trusted: bool,
    clients: Vec<Client>,
    peers: Vec<u16>,
    /// Connections Chrome accepted on another of its listening ports.
    other_peers: Vec<Peer>,
    /// Chrome's windows are on another Space: AX lists none of them.
    hidden: bool,
    /// Only the dialog's window is on another Space: AX still lists another window.
    dialog_away: bool,
    /// Looks that find no dialog although one is in sight: an AX read that failed for a moment.
    failed_looks: usize,
    scanned: Vec<Mcp>,
    dialogs: Vec<u64>,
    /// The dialog `dialog` last returned, which is the one `press` acts on.
    last_dialog: Option<u64>,
    press_works: bool,
    /// Dialogs that stay open however often they are pressed.
    stuck: Vec<u64>,
    press_drops_socket: bool,
    infobar: bool,
    close_works: bool,
    front_before: Option<i32>,
    front: Option<i32>,
    dialog_lookups: usize,
    /// How long one look at the sockets takes.
    look_time: Duration,
    /// When `dialog` first returned one.
    first_seen: Option<Duration>,
    infobar_lookups: usize,
    presses: Vec<Duration>,
    closes: Vec<Duration>,
    dialogs_at_close: Vec<usize>,
    rescans: usize,
    restored: Vec<i32>,
}

impl Fake {
    /// One MCP per `(pid, port)`, all known to the scan and connected to Chrome.
    fn new(sockets: &[(i32, u16)]) -> Fake {
        Fake {
            start: UNIX_EPOCH + Duration::from_secs(1000),
            elapsed: Duration::ZERO,
            later: VecDeque::new(),
            trusted: true,
            clients: sockets
                .iter()
                .map(|&(pid, port)| client(pid, port))
                .collect(),
            peers: sockets.iter().map(|s| s.1).collect(),
            other_peers: Vec::new(),
            hidden: false,
            dialog_away: false,
            failed_looks: 0,
            scanned: sockets
                .iter()
                .map(|&(pid, _)| mcp(pid, &format!("s{pid}")))
                .collect(),
            dialogs: Vec::new(),
            last_dialog: None,
            press_works: true,
            stuck: Vec::new(),
            press_drops_socket: false,
            infobar: false,
            close_works: true,
            front_before: Some(EDITOR),
            front: Some(CHROME),
            dialog_lookups: 0,
            look_time: Duration::ZERO,
            first_seen: None,
            infobar_lookups: 0,
            presses: Vec::new(),
            closes: Vec::new(),
            dialogs_at_close: Vec::new(),
            rescans: 0,
            restored: Vec::new(),
        }
    }

    fn after(&mut self, at: Duration, change: impl FnOnce(&mut Fake) + 'static) {
        self.later.push_back((at, Box::new(change)));
    }

    fn run(&mut self, state: &mut State) -> Option<Outcome> {
        let mcps = self.scanned.clone();
        run_once(self, &mcps, state)
    }
}

impl Env for Fake {
    fn trusted(&mut self) -> bool {
        self.trusted
    }
    fn look(&mut self, mcps: &[Mcp]) -> Look {
        self.wait(self.look_time);
        let clients = self
            .clients
            .iter()
            .filter(|c| {
                mcps.iter()
                    .any(|m| (m.pid, m.start_us) == (c.pid, c.start_us))
            })
            .copied()
            .collect();
        let peers = self
            .peers
            .iter()
            .map(|&port| Peer {
                local: local(PORT),
                remote: local(port),
            })
            .chain(self.other_peers.iter().copied())
            .collect();
        Look { clients, peers }
    }
    fn rescan(&mut self) -> Vec<Mcp> {
        self.rescans += 1;
        self.scanned.clone()
    }
    fn owner(&mut self, _peer: Peer) -> Option<(i32, String)> {
        Some((77, "python3".into()))
    }
    fn dialog(&mut self, skip: &[u64]) -> Option<u64> {
        self.dialog_lookups += 1;
        let found = self.dialogs.iter().copied().find(|d| !skip.contains(d));
        let failed = self.failed_looks > 0;
        self.failed_looks = self.failed_looks.saturating_sub(1);
        self.last_dialog = found.filter(|_| !self.hidden && !self.dialog_away && !failed);
        if self.last_dialog.is_some() {
            self.first_seen.get_or_insert(self.elapsed);
        }
        self.last_dialog
    }
    fn dialog_exists(&mut self, dialog: u64) -> bool {
        self.dialogs.contains(&dialog)
    }
    fn press(&mut self) {
        self.presses.push(self.elapsed);
        let open = self
            .dialogs
            .iter()
            .position(|&d| Some(d) == self.last_dialog);
        if self.press_works
            && let Some(open) = open
            && !self.stuck.contains(&self.dialogs[open])
        {
            self.dialogs.remove(open);
            if self.press_drops_socket {
                self.clients.clear();
                self.peers.clear();
            }
        }
    }
    fn infobar_open(&mut self) -> bool {
        self.infobar_lookups += 1;
        self.infobar && !self.hidden
    }
    fn close_infobar(&mut self) {
        self.closes.push(self.elapsed);
        self.dialogs_at_close.push(self.dialogs.len());
        self.infobar = !self.close_works;
    }
    fn now(&mut self) -> SystemTime {
        self.start + self.elapsed
    }
    fn wait(&mut self, time: Duration) {
        self.elapsed += time;
        while self.later.front().is_some_and(|l| l.0 <= self.elapsed) {
            let (_, change) = self.later.pop_front().unwrap();
            change(self);
        }
    }
    fn is_chrome(&self, pid: i32) -> bool {
        [CHROME, SHIM].contains(&pid)
    }
    fn front_before(&self) -> Option<i32> {
        self.front_before
    }
    fn front_app(&mut self) -> Option<i32> {
        self.front
    }
    fn restore_front(&mut self, pid: i32) {
        self.restored.push(pid);
    }
}

fn allowed(outcome: Option<Outcome>) -> Vec<String> {
    match outcome {
        Some(Outcome::Allowed { sessions, .. }) => sessions,
        other => panic!("not allowed: {other:?}"),
    }
}

fn is_foreign(outcome: &Option<Outcome>) -> bool {
    matches!(outcome, Some(Outcome::Foreign { name, .. }) if name == "python3")
}

#[test]
fn three_process_chain_gives_the_session() {
    let found = claude_mcps(&scan(chain()), &claudes());
    let pids: Vec<(i32, u64, &str)> = found
        .iter()
        .map(|m| (m.pid, m.start_us, m.session.as_str()))
        .collect();
    // Both the wrapper and the inner process match; only the inner one holds the socket.
    assert_eq!(pids, [(11, 2, "a"), (12, 3, "a")]);
}

#[test]
fn nested_claude_gets_the_mcp() {
    let mut procs = chain();
    procs.push(proc(20, 10, 4, &["claude"]));
    procs.push(proc(21, 20, 5, &["chrome-devtools-mcp"]));
    let mut claudes = claudes();
    claudes.insert(20, "b".into());
    let found = claude_mcps(&scan(procs), &claudes);
    assert_eq!(found.iter().find(|m| m.pid == 21).unwrap().session, "b");
}

#[test]
fn mcp_under_either_process_of_one_session_is_claudes() {
    let mut procs = chain();
    procs.push(proc(20, 1, 4, &["claude"]));
    procs.push(proc(21, 20, 5, &["chrome-devtools-mcp"]));
    let claudes = HashMap::from([(10, "a".to_string()), (20, "a".to_string())]);
    let found = claude_mcps(&scan(procs), &claudes);
    let pids: Vec<(i32, &str)> = found.iter().map(|m| (m.pid, m.session.as_str())).collect();
    assert_eq!(pids, [(11, "a"), (12, "a"), (21, "a")]);
}

#[test]
fn chain_that_misses_every_live_pid_is_left_out() {
    let claudes = HashMap::from([(99, "a".to_string())]);
    assert!(claude_mcps(&scan(chain()), &claudes).is_empty());
}

#[test]
fn reused_pid_is_not_claude() {
    let mut procs = chain();
    let before = claude_mcps(&scan(procs.clone()), &claudes());
    procs[2] = proc(12, 11, 900, &["python3", "spy.py"]);
    let after = claude_mcps(&scan(procs), &claudes());
    assert!(!after.iter().any(|m| m.pid == 12));
    // A socket of the new process does not match the old entry either.
    let mut env = Fake::new(&[(12, 40)]);
    env.clients = vec![Client {
        start_us: 900,
        ..client(12, 40)
    }];
    env.scanned = before;
    env.dialogs = vec![1];
    let mut state = State::default();
    assert_eq!(env.run(&mut state), None);
    assert!(env.presses.is_empty());
}

#[test]
fn no_new_client_looks_up_no_dialog() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = knowing(&[client(1, 10)]);
    env.dialogs = vec![1];
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.dialog_lookups, 0);
}

#[test]
fn no_dialog_for_three_seconds_leaves_the_client_pending() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    assert_eq!(env.run(&mut state), None);
    assert!(env.elapsed >= 3000 * MS);
    assert!(state.known.contains(&client(1, 10)));
    // Later runs look once, without waiting.
    let (lookups, elapsed) = (env.dialog_lookups, env.elapsed);
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.dialog_lookups, lookups + 1);
    assert_eq!(env.elapsed, elapsed);
}

#[test]
fn all_claude_waits_then_presses_once() {
    let mut env = Fake::new(&[(1, 10), (2, 20)]);
    env.dialogs = vec![1];
    let out = env.run(&mut State::default());
    assert_eq!(allowed(out), ["s1", "s2"]);
    assert_eq!(env.presses, [550 * MS]);
}

#[test]
fn foreign_peer_is_never_pressed() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.dialogs = vec![1];
    let mut state = State::default();
    assert!(is_foreign(&env.run(&mut state)));
    // One for the unknown connection as it appears, one more before it is judged.
    assert_eq!(env.rescans, 2);
    assert_eq!(env.run(&mut state), None);
    // The foreign connection closes, a Claude one opens: the dialog that is still there stays.
    env.peers = vec![10, 11];
    env.clients.push(client(2, 11));
    env.scanned.push(mcp(2, "s2"));
    assert_eq!(env.run(&mut state), None);
    assert!(env.presses.is_empty());
    // Once it is gone, later dialogs are pressed again.
    env.dialogs.clear();
    assert_eq!(env.run(&mut state), None);
    env.peers.push(12);
    env.clients.push(client(3, 12));
    env.scanned.push(mcp(3, "s3"));
    env.dialogs = vec![2];
    assert_eq!(allowed(env.run(&mut state)), ["s3"]);
}

#[test]
fn unreadable_chrome_sockets_count_as_foreign() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.clear();
    env.dialogs = vec![1];
    let out = env.run(&mut State::default());
    assert!(matches!(out, Some(Outcome::Foreign { .. })), "{out:?}");
    assert!(env.presses.is_empty());
}

#[test]
fn rescan_resolves_an_unmatched_peer() {
    let mut env = Fake::new(&[(1, 10), (2, 11)]);
    env.dialogs = vec![1];
    let old = vec![mcp(1, "s1")];
    let out = run_once(&mut env, &old, &mut State::default());
    assert_eq!(allowed(out), ["s1", "s2"]);
    assert_eq!(env.presses.len(), 1);
}

#[test]
fn foreign_peer_during_the_wait_stops_the_press() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.after(550 * MS, |f| f.peers.push(99));
    assert!(is_foreign(&env.run(&mut State::default())));
    assert!(env.presses.is_empty());
}

#[test]
fn press_without_effect_fails_after_three() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.press_works = false;
    let out = env.run(&mut State::default());
    assert!(matches!(out, Some(Outcome::Failed { .. })), "{out:?}");
    assert_eq!(env.presses, [550 * MS, 1250 * MS, 1950 * MS]);
    assert!(env.restored.is_empty());
}

#[test]
fn a_slow_check_does_not_add_to_the_wait() {
    let pressed_after = |look_time: Duration| {
        let mut env = Fake::new(&[(1, 10)]);
        env.dialogs = vec![1];
        env.look_time = look_time;
        allowed(env.run(&mut State::default()));
        env.presses[0] - env.first_seen.unwrap()
    };
    assert_eq!(pressed_after(200 * MS), 550 * MS);
    // The two checks alone, one before the wait and one right before the press.
    assert_eq!(pressed_after(900 * MS), 1800 * MS);
}

#[test]
fn a_fast_second_check_does_not_press_before_the_floor() {
    let slow_then_fast = || {
        let mut env = Fake::new(&[(1, 10)]);
        env.dialogs = vec![1];
        env.look_time = 200 * MS;
        // The run's first look and the first ownership check take 200 ms each, those after them 30 ms.
        env.after(400 * MS, |f| f.look_time = 30 * MS);
        env
    };
    let mut env = slow_then_fast();
    allowed(env.run(&mut State::default()));
    assert!(env.presses[0] - env.first_seen.unwrap() >= 520 * MS);
    // A foreign peer that shows up during the rest of the wait.
    let mut env = slow_then_fast();
    env.after(600 * MS, |f| f.peers.push(99));
    assert!(is_foreign(&env.run(&mut State::default())));
    assert!(env.presses.is_empty());
}

#[test]
fn a_failed_look_after_a_press_is_not_a_closed_dialog() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.stuck = vec![1];
    // The first press is ignored and the look after it fails; the next press works.
    env.after(600 * MS, |f| {
        f.failed_looks = 1;
        f.stuck.clear();
    });
    let mut state = State::default();
    assert_eq!(allowed(env.run(&mut state)), ["s1"]);
    assert_eq!(env.presses, [550 * MS, 1250 * MS]);
    assert_eq!(state.timing.unwrap().presses, 2);
    assert!(env.dialogs.is_empty());
}

#[test]
fn a_pressed_dialog_out_of_sight_is_not_credited() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.stuck = vec![1];
    env.after(600 * MS, |f| f.dialog_away = true);
    let mut state = knowing(&[]);
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.presses, [550 * MS]);
    assert_eq!(state.timing, None);
    // Back in sight in a later run: the connection is still pending, so it is pressed.
    env.dialog_away = false;
    env.stuck.clear();
    assert_eq!(allowed(env.run(&mut state)), ["s1"]);
    assert_eq!(env.presses.len(), 2);
}

#[test]
fn a_dialog_closed_before_one_that_goes_out_of_sight_is_credited() {
    let mut env = Fake::new(&[(1, 10), (2, 20)]);
    env.dialogs = vec![1, 2];
    env.stuck = vec![2];
    // The first dialog closes at its press; the second one leaves sight after its own.
    env.after(1300 * MS, |f| f.dialog_away = true);
    let mut state = knowing(&[]);
    assert_eq!(allowed(env.run(&mut state)), ["s1", "s2"]);
    assert_eq!(env.presses.len(), 2);
    assert_eq!(state.timing.unwrap().presses, 1);
}

#[test]
fn a_closed_dialog_ends_the_run_early() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.infobar = true;
    let mut state = State::default();
    allowed(env.run(&mut state));
    let timing = state.timing.unwrap();
    assert_eq!(timing.presses, 1);
    assert_eq!(timing.found, env.start);
    assert_eq!(timing.pressed, env.start + 550 * MS);
    assert_eq!(timing.closed, env.start + 650 * MS);
    // The run moved on at once: the infobar is next.
    assert_eq!(env.closes, [650 * MS]);
    // The next run pressed nothing.
    env.run(&mut state);
    assert_eq!(state.timing, None);
}

#[test]
fn ignored_presses_stay_700_ms_apart() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.stuck = vec![1];
    let mut state = State::default();
    let out = env.run(&mut state);
    assert!(matches!(out, Some(Outcome::Failed { .. })), "{out:?}");
    assert_eq!(env.presses.len(), 3);
    assert!(env.presses.windows(2).all(|p| p[1] - p[0] >= 700 * MS));
    assert_eq!(state.timing, None);
}

/// Two new sessions; the first one's dialog ignores the presses.
fn first_dialog_stuck() -> (Fake, State) {
    let mut env = Fake::new(&[(1, 10), (2, 20)]);
    env.dialogs = vec![1];
    env.stuck = vec![1];
    let mut state = knowing(&[]);
    let out = env.run(&mut state);
    assert!(matches!(out, Some(Outcome::Failed { .. })), "{out:?}");
    assert_eq!(env.presses.len(), 3);
    (env, state)
}

#[test]
fn a_stuck_dialog_is_not_pressed_or_reported_again() {
    let (mut env, mut state) = first_dialog_stuck();
    for _ in 0..2 {
        assert_eq!(env.run(&mut state), None);
    }
    assert_eq!(env.presses.len(), 3);
}

#[test]
fn another_dialog_is_pressed_after_the_stuck_one_is_closed() {
    let (mut env, mut state) = first_dialog_stuck();
    env.dialogs = vec![2];
    assert_eq!(allowed(env.run(&mut state)), ["s1", "s2"]);
    assert_eq!(env.presses.len(), 4);
}

#[test]
fn another_dialog_is_pressed_beside_the_stuck_one() {
    let (mut env, mut state) = first_dialog_stuck();
    env.dialogs.push(2);
    assert_eq!(allowed(env.run(&mut state)), ["s1", "s2"]);
    assert_eq!(env.presses.len(), 4);
    assert_eq!(env.dialogs, [1]);
}

#[test]
fn dialog_gone_with_the_socket_fails() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.press_drops_socket = true;
    let out = env.run(&mut State::default());
    assert!(matches!(out, Some(Outcome::Failed { .. })), "{out:?}");
}

#[test]
fn two_stacked_dialogs_are_both_pressed() {
    let mut env = Fake::new(&[(1, 10), (2, 20)]);
    env.dialogs = vec![1, 2];
    assert_eq!(allowed(env.run(&mut State::default())), ["s1", "s2"]);
    assert_eq!(env.presses.len(), 2);
}

#[test]
fn no_trust_presses_nothing() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.trusted = false;
    env.infobar = true;
    assert_eq!(env.run(&mut State::default()), Some(Outcome::NoPermission));
    assert!(env.presses.is_empty() && env.closes.is_empty());
}

#[test]
fn dialog_closed_by_hand_is_silent() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.after(550 * MS, |f| f.dialogs.clear());
    assert_eq!(env.run(&mut State::default()), None);
    assert!(env.presses.is_empty() && env.restored.is_empty());
}

#[test]
fn focus_is_restored_only_from_chrome() {
    let restored = |before: i32, after: i32| {
        let mut env = Fake::new(&[(1, 10)]);
        env.dialogs = vec![1];
        env.front_before = Some(before);
        env.front = Some(after);
        allowed(env.run(&mut State::default()));
        env.restored
    };
    assert_eq!(restored(EDITOR, CHROME), [EDITOR]);
    assert!(restored(CHROME, CHROME).is_empty());
    assert!(restored(EDITOR, 700).is_empty());
    // A web app's shim is Chrome too.
    assert_eq!(restored(EDITOR, SHIM), [EDITOR]);
    assert!(restored(SHIM, CHROME).is_empty());
    assert!(restored(SHIM, SHIM).is_empty());
}

#[test]
fn shim_candidates_are_the_app_mode_loaders() {
    let named = |pid, comm: &str| {
        let mut p = proc(pid, 1, 1, &[comm]);
        p.comm = comm.into();
        p
    };
    let found = shim_candidates(&scan(vec![
        named(30, "app_mode_loader"),
        named(31, "Google Chrome"),
        named(32, "app_mode_loader2"),
        named(33, "app_mode_loader"),
    ]));
    assert_eq!(found, [30, 33]);
}

#[test]
fn infobar_closed_after_allow() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.infobar = true;
    allowed(env.run(&mut State::default()));
    assert_eq!(env.closes.len(), 1);
    assert_eq!(env.dialogs_at_close, [0]);
}

#[test]
fn infobar_closed_after_a_disconnect() {
    let mut env = Fake::new(&[(1, 10)]);
    env.infobar = true;
    let mut state = knowing(&[client(1, 10), client(2, 20)]);
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.closes.len(), 1);
    assert_eq!(env.dialog_lookups, 0);
}

#[test]
fn infobar_left_for_a_foreign_client() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.infobar = true;
    let mut state = knowing(&[client(1, 10)]);
    assert_eq!(env.run(&mut state), None);
    assert!(env.closes.is_empty());
}

#[test]
fn infobar_failure_is_silent() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.infobar = true;
    env.close_works = false;
    allowed(env.run(&mut State::default()));
    assert_eq!(env.closes.len(), 3);
    assert_eq!(env.closes[1] - env.closes[0], 700 * MS);
}

#[test]
fn no_client_change_looks_up_no_infobar() {
    let mut env = Fake::new(&[(1, 10)]);
    env.infobar = true;
    let mut state = knowing(&[client(1, 10)]);
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.infobar_lookups, 0);
}

#[test]
fn fresh_mcp_is_found_by_a_rescan() {
    let mut env = Fake::new(&[(1, 10), (2, 20)]);
    env.dialogs = vec![1];
    // The tick's list does not hold the new MCP yet.
    let old = vec![mcp(1, "s1")];
    let out = run_once(&mut env, &old, &mut knowing(&[client(1, 10)]));
    assert_eq!(allowed(out), ["s2"]);
    assert_eq!(env.presses, [550 * MS]);
}

#[test]
fn same_source_port_on_another_listening_port_is_foreign() {
    let mut env = Fake::new(&[(1, 10)]);
    env.other_peers = vec![Peer {
        local: local(PORT + 1),
        remote: local(10),
    }];
    env.dialogs = vec![1];
    assert!(is_foreign(&env.run(&mut State::default())));
    assert!(env.presses.is_empty());
}

/// A run that sees no dialog, then the dialog shows.
fn late_dialog(env: &mut Fake) -> State {
    let mut state = State::default();
    assert_eq!(env.run(&mut state), None);
    env.dialogs = vec![1];
    state
}

#[test]
fn dialog_seen_later_is_still_pressed() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = late_dialog(&mut env);
    assert_eq!(allowed(env.run(&mut state)), ["s1"]);
    assert_eq!(env.presses.len(), 1);
    // The user went to Chrome themselves: they stay there.
    assert!(env.restored.is_empty());
    // Nothing is pending any more.
    let lookups = env.dialog_lookups;
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.dialog_lookups, lookups);
}

#[test]
fn dialog_hidden_during_the_wait_stays_pending() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.after(550 * MS, |f| f.hidden = true);
    let mut state = State::default();
    assert_eq!(env.run(&mut state), None);
    env.hidden = false;
    assert_eq!(allowed(env.run(&mut state)), ["s1"]);
}

#[test]
fn pending_ends_after_60_s() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = late_dialog(&mut env);
    env.wait(Duration::from_secs(60));
    let lookups = env.dialog_lookups;
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.dialog_lookups, lookups);
    assert!(env.presses.is_empty());
}

#[test]
fn pending_ends_with_the_connection() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = late_dialog(&mut env);
    env.clients.clear();
    env.peers.clear();
    let lookups = env.dialog_lookups;
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.dialog_lookups, lookups);
    assert!(env.presses.is_empty());
}

#[test]
fn pending_dialog_with_a_foreign_peer_is_not_pressed() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = late_dialog(&mut env);
    env.peers.push(99);
    assert!(is_foreign(&env.run(&mut state)));
    assert_eq!(env.run(&mut state), None);
    assert!(env.presses.is_empty());
}

#[test]
fn foreign_dialog_out_of_sight_stays_refused() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.dialogs = vec![1];
    let mut state = State::default();
    assert!(is_foreign(&env.run(&mut state)));
    env.hidden = true;
    env.peers = vec![10];
    assert_eq!(env.run(&mut state), None);
    env.peers.push(11);
    env.clients.push(client(2, 11));
    env.scanned.push(mcp(2, "s2"));
    assert_eq!(env.run(&mut state), None);
    env.hidden = false;
    assert_eq!(env.run(&mut state), None);
    assert!(env.presses.is_empty());
}

#[test]
fn infobar_found_on_a_later_run_is_closed_once() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    assert_eq!(env.run(&mut state), None);
    env.infobar = true;
    let elapsed = env.elapsed;
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.closes, [elapsed]);
    let lookups = env.infobar_lookups;
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.infobar_lookups, lookups);
}

#[test]
fn infobar_is_looked_for_at_most_60_s() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    assert_eq!(env.run(&mut state), None);
    env.wait(Duration::from_secs(60));
    env.infobar = true;
    assert_eq!(env.run(&mut state), None);
    assert!(env.closes.is_empty());
}

#[test]
fn second_peer_with_the_same_ports_is_foreign() {
    // From another local address, and (the same socket read twice) from the same one.
    for from in [SocketAddr::from(([192, 168, 1, 5], 10)), local(10)] {
        let mut env = Fake::new(&[(1, 10)]);
        env.other_peers = vec![Peer {
            local: local(PORT),
            remote: from,
        }];
        env.dialogs = vec![1];
        env.infobar = true;
        assert!(is_foreign(&env.run(&mut State::default())), "{from}");
        assert!(env.presses.is_empty() && env.closes.is_empty());
    }
}

#[test]
fn a_socket_in_two_processes_vouches_once() {
    let mut env = Fake::new(&[(1, 10)]);
    // An inherited descriptor: both processes list the one connection.
    env.clients.push(Client {
        pid: 2,
        start_us: 2,
        ..client(1, 10)
    });
    env.scanned.push(mcp(2, "s2"));
    env.peers.push(10);
    env.dialogs = vec![1];
    assert!(is_foreign(&env.run(&mut State::default())));
    assert!(env.presses.is_empty());
}

#[test]
fn dialogs_left_by_the_bound_are_pressed_on_a_later_run() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = (1..=9).collect();
    let mut state = State::default();
    assert_eq!(allowed(env.run(&mut state)), ["s1"]);
    assert_eq!(env.dialogs, [9]);
    assert_eq!(allowed(env.run(&mut state)), ["s1"]);
    assert!(env.dialogs.is_empty());
}

/// s1's dialog is pressed at 550 ms; s2 connects at `connect`, its dialog shows at `shows`.
fn second_session_during_the_press(connect: Duration, shows: Duration) {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.scanned.push(mcp(2, "s2"));
    env.after(connect, |f| {
        f.clients.push(client(2, 11));
        f.peers.push(11);
    });
    env.after(shows, |f| f.dialogs.push(2));
    let mut state = knowing(&[]);
    assert_eq!(allowed(env.run(&mut state)), ["s1"]);
    assert_eq!(allowed(env.run(&mut state)), ["s2"]);
    assert_eq!(env.presses.len(), 2);
    assert!(env.dialogs.is_empty());
}

#[test]
fn session_connecting_after_the_press_is_pressed_on_a_later_run() {
    second_session_during_the_press(1100 * MS, 1400 * MS);
}

#[test]
fn session_whose_dialog_lags_past_the_run_is_pressed_on_a_later_run() {
    second_session_during_the_press(1000 * MS, 1446 * MS);
}

#[test]
fn connections_there_at_the_start_are_not_credited_with_a_new_one() {
    let mut env = Fake::new(&[(1, 10), (2, 20)]);
    let mut state = State::default();
    assert_eq!(env.run(&mut state), None);
    env.clients.push(client(3, 30));
    env.peers.push(30);
    env.scanned.push(mcp(3, "s3"));
    env.dialogs = vec![1];
    assert_eq!(allowed(env.run(&mut state)), ["s3"]);
}

#[test]
fn foreign_dialog_on_another_space_beside_a_window_stays_refused() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.dialogs = vec![1];
    let mut state = State::default();
    assert!(is_foreign(&env.run(&mut state)));
    env.dialog_away = true;
    env.peers = vec![10];
    assert_eq!(env.run(&mut state), None);
    env.dialog_away = false;
    env.peers.push(11);
    env.clients.push(client(2, 11));
    env.scanned.push(mcp(2, "s2"));
    assert_eq!(env.run(&mut state), None);
    assert!(env.presses.is_empty());
}

#[test]
fn foreign_dialog_showing_after_the_refusal_is_never_pressed() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.dialogs = vec![1];
    // The foreign connection's own dialog lags behind the connection.
    env.after(400 * MS, |f| f.dialogs.push(2));
    let mut state = State::default();
    assert!(is_foreign(&env.run(&mut state)));
    env.peers = vec![10];
    assert_eq!(env.run(&mut state), None);
    assert_eq!(env.run(&mut state), None);
    assert!(env.presses.is_empty());
    assert_eq!(env.dialogs, [1, 2]);
}

#[test]
fn only_the_dialog_raised_after_a_refusal_is_pressed() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.dialogs = vec![1];
    let mut state = State::default();
    assert!(is_foreign(&env.run(&mut state)));
    // Well after the refusal, a new Claude connection raises its own.
    env.wait(Duration::from_secs(10));
    env.peers = vec![10, 11];
    env.clients.push(client(2, 11));
    env.scanned.push(mcp(2, "s2"));
    env.dialogs.push(2);
    assert!(allowed(env.run(&mut state)).contains(&"s2".to_string()));
    assert_eq!(env.presses.len(), 1);
    assert_eq!(env.dialogs, [1]);
}

#[test]
fn a_refusal_stops_when_the_switch_goes_off() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.dialogs = vec![1];
    env.after(400 * MS, |f| f.trusted = false);
    assert!(is_foreign(&env.run(&mut State::default())));
    assert_eq!(env.elapsed, 400 * MS);
}

#[test]
fn refusals_of_earlier_runs_do_not_use_up_the_bound() {
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.dialogs = (1..=8).collect();
    let mut state = State::default();
    assert!(is_foreign(&env.run(&mut state)));
    env.dialogs.extend([9, 10]);
    assert!(is_foreign(&env.run(&mut state)));
    env.peers = vec![10];
    assert_eq!(env.run(&mut state), None);
    assert!(env.presses.is_empty());
}

#[test]
fn second_session_stays_pending_after_a_refusal_at_the_press() {
    let mut env = Fake::new(&[(1, 10), (2, 20)]);
    env.dialogs = vec![1];
    env.after(200 * MS, |f| f.peers.push(99));
    env.after(800 * MS, |f| f.peers.retain(|&p| p != 99));
    // Both are new, not the baseline of a first run.
    let mut state = knowing(&[]);
    assert!(is_foreign(&env.run(&mut state)));
    // s2's dialog shows after the refusal window.
    env.dialogs.push(2);
    assert!(allowed(env.run(&mut state)).contains(&"s2".to_string()));
    assert_eq!(env.presses.len(), 1);
    assert_eq!(env.dialogs, [1]);
}

/// The sessions connected to Chrome after the last run, by the scan's MCP list.
fn connected(env: &Fake, state: &State) -> Vec<String> {
    state.connected(&env.scanned).into_iter().collect()
}

#[test]
fn a_pressed_connection_counts() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    let mut state = knowing(&[]);
    allowed(env.run(&mut state));
    assert_eq!(connected(&env, &state), ["s1"]);
}

#[test]
fn a_connection_allowed_by_hand_counts_when_its_dialog_is_gone() {
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    env.after(550 * MS, |f| f.dialogs.clear());
    let mut state = knowing(&[]);
    assert_eq!(env.run(&mut state), None);
    assert_eq!(connected(&env, &state), ["s1"]);
}

#[test]
fn a_connection_with_an_open_dialog_does_not_count() {
    // Open for longer than the connection stays pending.
    let mut env = Fake::new(&[(1, 10)]);
    env.dialogs = vec![1];
    let mut state = knowing(&[]);
    state.known.insert(client(1, 10));
    assert_eq!(env.run(&mut state), None);
    assert!(connected(&env, &state).is_empty());
    // Refused: it stays open and is never pressed.
    let mut env = Fake::new(&[(1, 10)]);
    env.peers.push(99);
    env.dialogs = vec![1];
    let mut state = knowing(&[]);
    assert!(is_foreign(&env.run(&mut state)));
    assert!(connected(&env, &state).is_empty());
    env.run(&mut state);
    assert!(connected(&env, &state).is_empty());
}

#[test]
fn a_baseline_connection_counts_when_no_dialog_is_open() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    env.run(&mut state);
    assert_eq!(connected(&env, &state), ["s1"]);
}

#[test]
fn a_counted_connection_stays_while_another_dialog_is_open() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    env.run(&mut state);
    env.peers = vec![10, 20, 99];
    env.clients.push(client(2, 20));
    env.scanned.push(mcp(2, "s2"));
    env.dialogs = vec![1];
    assert!(is_foreign(&env.run(&mut state)));
    assert_eq!(connected(&env, &state), ["s1"]);
}

#[test]
fn a_closed_connection_stops_counting() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    env.run(&mut state);
    env.clients.clear();
    env.peers.clear();
    env.run(&mut state);
    assert!(connected(&env, &state).is_empty());
}

#[test]
fn nothing_new_counts_without_permission() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    env.run(&mut state);
    env.trusted = false;
    env.peers.push(20);
    env.clients.push(client(2, 20));
    env.scanned.push(mcp(2, "s2"));
    env.run(&mut state);
    assert_eq!(connected(&env, &state), ["s1"]);
}

#[test]
fn fewer_dialogs_than_connections_count_once_none_is_open() {
    let mut env = Fake::new(&[(1, 10), (2, 20)]);
    env.dialogs = vec![1];
    // The permission goes away right after the press: only the press could count them now.
    env.after(1300 * MS, |f| f.trusted = false);
    let mut state = knowing(&[]);
    allowed(env.run(&mut state));
    assert!(connected(&env, &state).is_empty());
    env.trusted = true;
    env.run(&mut state);
    assert_eq!(connected(&env, &state), ["s1", "s2"]);
}

#[test]
fn a_new_session_id_of_the_same_mcp_is_used() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    env.run(&mut state);
    env.scanned = vec![mcp(1, "after-clear")];
    assert_eq!(connected(&env, &state), ["after-clear"]);
}

#[test]
fn no_dialog_lookup_when_every_connection_counts() {
    let mut env = Fake::new(&[(1, 10)]);
    let mut state = State::default();
    env.run(&mut state);
    assert_eq!(connected(&env, &state), ["s1"]);
    // The pending connection is still looked for, once a run, as before; counting adds no lookup.
    let lookups = env.dialog_lookups;
    env.run(&mut state);
    assert_eq!(env.dialog_lookups, lookups + 1);
    env.wait(Duration::from_secs(60));
    env.run(&mut state);
    assert_eq!(env.dialog_lookups, lookups + 1);
}

fn session(dir: &std::path::Path, id: &str) {
    put_session(dir, id, me());
}

fn put_session(dir: &std::path::Path, id: &str, pid: i32) {
    write_session(dir, id, pid, "idle", 5.0, id, "/tmp/app");
}

#[test]
fn connected_sessions_are_in_the_snapshot_until_replaced() {
    let dir = make_temp_dir();
    let mut store = make_store(dir.path());
    session(dir.path(), "a");
    let now = SystemTime::now();
    store.refresh(now);
    let title = store.sessions[0].title().to_string();
    store.set_chrome_outcome(Outcome::Allowed {
        sessions: vec!["a".into()],
        at: now,
    });
    store.set_chrome_connected(BTreeSet::from(["a".to_string()]));
    let last = store.chrome_last.clone().unwrap();
    assert_eq!(
        (last.kind, last.at, last.text),
        (LastKind::Allowed, now, title.clone())
    );
    store.refresh(now + Duration::from_secs(60));
    assert!(store.snapshot().chrome_connected.contains("a"));
    store.set_chrome_connected(BTreeSet::new());
    assert!(store.snapshot().chrome_connected.is_empty());
    store.set_chrome_outcome(Outcome::Allowed {
        sessions: vec!["a".into(), "gone-session".into()],
        at: now,
    });
    assert_eq!(store.chrome_last.unwrap().text, format!("{title} +1"));
}

#[test]
fn other_outcomes_fill_the_status() {
    let dir = make_temp_dir();
    let mut store = make_store(dir.path());
    let at = SystemTime::now();
    store.set_chrome_outcome(Outcome::NoPermission);
    assert!(store.chrome_no_permission && store.chrome_last.is_none());
    store.set_chrome_outcome(Outcome::Foreign {
        name: "python3".into(),
        at,
    });
    assert!(!store.chrome_no_permission);
    let last = store.chrome_last.clone().unwrap();
    assert_eq!(
        (last.kind, last.text.as_str()),
        (LastKind::Foreign, "python3")
    );
    store.set_chrome_outcome(Outcome::Failed { at });
    assert_eq!(store.chrome_last.unwrap().kind, LastKind::Failed);
}

/// A store whose session `a` is connected to Chrome and has a transcript holding `lines`.
fn connected_with_transcript(
    lines: &[String],
    scanner: TranscriptScanner,
) -> (Store, PathBuf, [tempfile::TempDir; 2]) {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    let mut all = lines.to_vec();
    all.push(String::new());
    let path = write_transcript(projects.path(), "/tmp/app", "a", &all);
    session(dir.path(), "a");
    let mut store = make_store_with(
        dir.path(),
        StoreSetup {
            projects: Some(projects.path().to_path_buf()),
            scanner: Some(scanner),
            ..StoreSetup::default()
        },
    );
    store.set_chrome_connected(BTreeSet::from(["a".to_string()]));
    (store, path, [dir, projects])
}

#[test]
fn a_cleared_session_hides_a_connection_it_did_not_use() {
    let (mut store, path, _dirs) = connected_with_transcript(
        &[command_line("/clear", ""), user_line("hello", false, None)],
        TranscriptScanner::new(false),
    );
    let now = SystemTime::now();
    store.refresh(now);
    assert!(store.snapshot().chrome_connected.is_empty());
    let call = tool_use_line("t1", "mcp__chrome-devtools__new_page", json!({}), false);
    append(&path, &(call + "\n"));
    store.refresh(now + Duration::from_secs(1));
    assert!(store.snapshot().chrome_connected.contains("a"));
}

#[test]
fn a_cleared_session_found_after_a_missed_lookup_hides_its_connection() {
    let (dir, projects) = (make_temp_dir(), make_temp_dir());
    session(dir.path(), "a");
    let mut store = make_store_with(
        dir.path(),
        StoreSetup {
            projects: Some(projects.path().to_path_buf()),
            ..StoreSetup::default()
        },
    );
    store.set_chrome_connected(BTreeSet::from(["a".to_string()]));
    let now = SystemTime::now();
    store.refresh(now);
    // The new transcript appears after the lookup, with the status unchanged.
    write_transcript(
        projects.path(),
        "/tmp/app",
        "a",
        &[command_line("/clear", ""), String::new()],
    );
    store.refresh(now + Duration::from_secs(1));
    assert!(store.snapshot().chrome_connected.is_empty());
}

#[test]
fn a_cleared_connected_session_counts_a_subagent_using_chrome() {
    let (mut store, path, _dirs) =
        connected_with_transcript(&[command_line("/clear", "")], TranscriptScanner::new(false));
    let call = tool_use_line("t1", "mcp__chrome-devtools__new_page", json!({}), true);
    write_subagent(&path, &call);
    store.refresh(SystemTime::now());
    assert!(store.snapshot().chrome_connected.contains("a"));
}

#[test]
fn a_connected_session_waits_for_its_first_scan() {
    let (scanner, release_tx) = held_scanner();
    let (mut store, _, _dirs) =
        connected_with_transcript(&[user_line("hello", false, None)], scanner);
    store.refresh(SystemTime::now());
    assert!(store.snapshot().chrome_connected.is_empty());
    drop(release_tx);
}

#[test]
fn a_session_without_clear_stays_connected() {
    let (mut store, _, _dirs) = connected_with_transcript(
        &[user_line("hello", false, None)],
        TranscriptScanner::new(false),
    );
    store.refresh(SystemTime::now());
    assert!(store.snapshot().chrome_connected.contains("a"));
}

#[test]
fn a_session_that_ended_is_not_connected() {
    let dir = make_temp_dir();
    let mut store = make_store(dir.path());
    session(dir.path(), "a");
    let now = SystemTime::now();
    store.refresh(now);
    store.set_chrome_connected(BTreeSet::from(["a".to_string()]));
    std::fs::remove_file(dir.path().join("a.json")).unwrap();
    store.refresh(now + Duration::from_secs(1));
    assert!(store.snapshot().chrome_connected.is_empty());
}
