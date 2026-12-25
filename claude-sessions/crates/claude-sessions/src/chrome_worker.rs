//! The `claude-sessions.chrome-allow` thread: the real side of `chrome_allow::run_once` over AX, the socket lists and
//! the front app. It runs one job at a time, off the main thread, because AX and the socket calls block.

use crate::app::spawn_named;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime};

use claude_sessions_core::chrome_allow::{
    Client, Env, Look, Mcp, Outcome, Peer, State, claude_mcps, run_once,
};
use claude_sessions_core::store::Store;
use claude_sessions_macos::procscan::{Scanner, server_sockets, tcp_connections};
use claude_sessions_macos::{ax, login_item, main_queue, workspace};

/// How long the worker waits for the main thread to say which app is in front.
const FRONT_WAIT: Duration = Duration::from_secs(2);

/// How old a jump of Chrome to the front may be and still be taken for a dialog's doing. Ticks are about 1 s apart and a
/// job goes every other one, so this covers only a jump made about when the dialog showed: a restore lost after a long
/// run is accepted, pulling a user who went to Chrome themselves back out of it is not.
const PULL: Duration = Duration::from_secs(2);

/// Questions of the worker waiting for the main thread.
static FRONT_ASKS: Mutex<Vec<Sender<Option<i32>>>> = Mutex::new(Vec::new());

/// Main thread only: AppKit keeps the front app fresh there.
fn answer_front() {
    let Ok(mut asks) = FRONT_ASKS.lock() else {
        return;
    };
    for ask in asks.drain(..) {
        let _ = ask.send(workspace::frontmost_pid());
    }
}

/// Whether this process may press at all: the app installed under `~/Applications`, without `CLAUDE_SESSIONS_ROOT`.
pub fn may_press() -> bool {
    let (Some(exe), Some(home)) = (std::env::current_exe().ok(), std::env::var_os("HOME")) else {
        return false;
    };
    let root_env = std::env::var_os("CLAUDE_SESSIONS_ROOT").is_some();
    // `<bundle>.app/Contents/MacOS/<exe>`
    exe.ancestors().nth(3).is_some_and(|bundle| {
        bundle.extension().is_some_and(|e| e == "app")
            && login_item::allowed(root_env, bundle, &PathBuf::from(home))
    })
}

/// What one run came to, and the sessions connected to Chrome after it.
type RunResult = (Option<Outcome>, BTreeSet<String>);

/// What made a job go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Chrome made a sheet or a window.
    Event,
    /// The fallback, every other tick.
    Tick,
}

/// Whether a job goes now, as which trigger and from when its times count. `due` is the event no job has gone for yet;
/// it is served on any tick, the fallback only on an even one.
pub fn next_job(
    even_tick: bool,
    due: Option<SystemTime>,
    idle: bool,
    reachable: bool,
    now: SystemTime,
) -> Option<(Trigger, SystemTime)> {
    if !(idle && reachable) {
        return None;
    }
    due.map(|since| (Trigger::Event, since))
        .or_else(|| even_tick.then_some((Trigger::Tick, now)))
}

/// The watch of one Chrome, kept across jobs: its pid and the watch.
struct Watched<W>(Option<(i32, W)>);

impl<W> Default for Watched<W> {
    fn default() -> Self {
        Watched(None)
    }
}

impl<W> Watched<W> {
    /// Keeps the watch of `chrome`, or drops it and makes one with `new`; a failed one is tried again next time. Without
    /// the permission none is kept.
    fn follow(&mut self, chrome: i32, trusted: bool, new: impl FnOnce(i32) -> Option<W>) {
        if trusted && self.0.as_ref().is_some_and(|w| w.0 == chrome) {
            return;
        }
        self.0 = None;
        if trusted {
            self.0 = new(chrome).map(|watch| (chrome, watch));
        }
    }
}

/// What one run works on, taken on the main thread.
pub struct Job {
    pub mcps: Vec<Mcp>,
    /// Session id -> claude pid, for a rescan.
    pub live: HashMap<String, i32>,
    /// The running Chromes.
    pub chromes: Vec<i32>,
    /// The app to give the front back to, from [`Front::before`].
    pub front: Option<i32>,
    pub trigger: Trigger,
    /// When the main thread got the event or the tick.
    pub since: SystemTime,
}

/// Which app was in front before a dialog pulled Chrome there, over ticks on which no job could be sent.
#[derive(Default)]
pub struct Front {
    /// The last app in front that was not Chrome.
    other: Option<i32>,
    /// Since when Chrome is in front.
    chrome_since: Option<Instant>,
    /// Chrome already was in front when a job was last sent.
    seen_by_job: bool,
}

impl Front {
    /// The app in front at this tick.
    pub fn see(&mut self, front: Option<i32>, chromes: &[i32], now: Instant) {
        match front {
            Some(pid) if chromes.contains(&pid) => {
                self.chrome_since.get_or_insert(now);
            }
            _ => {
                self.other = front;
                self.chrome_since = None;
                self.seen_by_job = false;
            }
        }
    }

    /// The app for the next job; `None` when the user went to Chrome themselves.
    pub fn before(&self, now: Instant) -> Option<i32> {
        let own = self.seen_by_job
            || self
                .chrome_since
                .is_some_and(|since| now.duration_since(since) >= PULL);
        self.other.filter(|_| !own)
    }

    pub fn sent(&mut self) {
        self.seen_by_job = self.chrome_since.is_some();
    }
}

/// Ticks a list of the running Chromes is trusted while the front app stays the same.
const CHROMES_FOR: u32 = 5;

/// The running Chromes, asked for only when they can have changed: each question is a synchronous XPC call to
/// LaunchServices on the main thread, which wakes it and `lsd`. A Chrome that starts or quits mostly changes the front
/// app; one that does so in the background is seen within [`CHROMES_FOR`] ticks.
#[derive(Default)]
pub struct Chromes {
    pids: Vec<i32>,
    front: Option<i32>,
    /// Ticks the list is still good for.
    left: u32,
}

impl Chromes {
    /// The running Chromes at this tick, with `front` in front.
    pub fn at(&mut self, front: Option<i32>, ask: impl FnOnce() -> Vec<i32>) -> &[i32] {
        if self.left == 0 || front != self.front {
            self.pids = ask();
            self.front = front;
            self.left = CHROMES_FOR;
        }
        self.left -= 1;
        &self.pids
    }

    /// The list of the last tick, without counting one.
    pub fn current(&self) -> &[i32] {
        &self.pids
    }
}

/// The Chrome an MCP of the job is connected to; none connected -> the first.
fn pick_chrome(chromes: &[i32], mcps: &[Mcp]) -> i32 {
    let connected = || {
        let conns: Vec<_> = mcps.iter().flat_map(|m| tcp_connections(m.pid)).collect();
        chromes.iter().copied().find(|&chrome| {
            server_sockets(chrome).accepted.iter().any(|a| {
                conns
                    .iter()
                    .any(|c| (c.local, c.remote) == (a.remote, a.local))
            })
        })
    };
    let chosen = (chromes.len() > 1).then(connected).flatten();
    chosen.or(chromes.first().copied()).unwrap_or_default()
}

pub struct ChromeWorker {
    jobs: Sender<Job>,
    results: Receiver<RunResult>,
    in_flight: bool,
    /// Set on drop: a run still going must not touch Chrome after the switch went off.
    cancelled: Arc<AtomicBool>,
}

impl Drop for ChromeWorker {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl ChromeWorker {
    /// `on_sheet` runs on the main thread when the watched Chrome makes a sheet or a window.
    pub fn start(on_sheet: fn()) -> Option<ChromeWorker> {
        let (jobs, job_rx) = channel::<Job>();
        let (result_tx, results) = channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let env_cancelled = cancelled.clone();
        let spawned = spawn_named("claude-sessions.chrome-allow", move || {
            // Built here: AX elements stay on this thread.
            let mut env = RealEnv::new(env_cancelled);
            let mut state = State::default();
            let mut was_missing = false;
            let mut watched = Watched::default();
            // The Chromes a failed watch was already logged for.
            let mut unwatchable = HashSet::new();
            for mut job in job_rx {
                let mcps = std::mem::take(&mut job.mcps);
                env.chrome = pick_chrome(&job.chromes, &mcps);
                env.job = job;
                let trusted = env.trusted();
                watched.follow(env.chrome, trusted, |pid| {
                    let watch = ax::SheetWatch::new(pid, on_sheet);
                    if watch.is_none() && unwatchable.insert(pid) {
                        eprintln!("chrome-allow: cannot watch Chrome {pid}");
                    }
                    watch
                });
                let outcome = run_once(&mut env, &mcps, &mut state);
                if let Some(timing) = state.timing {
                    let ms = |at: SystemTime| {
                        at.duration_since(env.job.since)
                            .unwrap_or_default()
                            .as_millis()
                    };
                    eprintln!(
                        "chrome-allow: timing trigger={} found_ms={} pressed_ms={} closed_ms={} presses={}",
                        match env.job.trigger {
                            Trigger::Event => "event",
                            Trigger::Tick => "tick",
                        },
                        ms(timing.found),
                        ms(timing.pressed),
                        ms(timing.closed),
                        timing.presses,
                    );
                }
                let missing = !ax::trusted();
                if missing && !was_missing {
                    eprintln!("chrome-allow: {:?}", Outcome::NoPermission);
                }
                was_missing = missing;
                if let Some(o) = &outcome
                    && *o != Outcome::NoPermission
                {
                    eprintln!("chrome-allow: {o:?}");
                }
                if result_tx.send((outcome, state.connected(&mcps))).is_err() {
                    break;
                }
            }
        });
        spawned.then(|| ChromeWorker {
            jobs,
            results,
            in_flight: false,
            cancelled,
        })
    }

    /// Takes finished runs into `store`. False once the thread is gone.
    fn drain(&mut self, store: &mut Store) -> bool {
        loop {
            match self.results.try_recv() {
                Ok((outcome, connected)) => {
                    self.in_flight = false;
                    if let Some(o) = outcome {
                        store.set_chrome_outcome(o);
                    }
                    store.set_chrome_connected(connected);
                }
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
    }

    /// No job is running.
    pub fn idle(&self) -> bool {
        !self.in_flight
    }

    /// Sends `job`; only while [`idle`](Self::idle).
    pub fn send(&mut self, job: Job) {
        self.in_flight = self.jobs.send(job).is_ok();
    }
}

/// Takes the finished runs of `worker` into `store`, drops a worker whose thread is gone, and alone decides the sessions
/// connected to Chrome: the last run's, and none without a worker (the switch off, or no thread), an MCP or a Chrome,
/// since no job goes out then and no run would empty the list. Returns whether there is a Chrome an MCP could reach.
pub fn settle(
    worker: &mut Option<ChromeWorker>,
    store: &mut Store,
    mcps: &[Mcp],
    chromes: &[i32],
) -> bool {
    if worker.as_mut().is_some_and(|w| !w.drain(store)) {
        *worker = None;
    }
    let reachable = !mcps.is_empty() && !chromes.is_empty();
    if worker.is_none() || !reachable {
        store.set_chrome_connected(Default::default());
    }
    reachable
}

struct RealEnv {
    cancelled: Arc<AtomicBool>,
    job: Job,
    /// The Chrome this run looks at.
    chrome: i32,
    /// The dialogs given a number: the last one found and those passed over.
    dialogs: Vec<(u64, ax::AllowDialog)>,
    /// The number of the dialog `dialog` last returned.
    dialog: Option<u64>,
    /// The last number `dialog` returned, kept while a look finds nothing: a pressed dialog is still asked about.
    kept: Option<u64>,
    next_dialog: u64,
    infobar: Option<ax::Infobar>,
}

impl RealEnv {
    fn new(cancelled: Arc<AtomicBool>) -> RealEnv {
        RealEnv {
            cancelled,
            job: Job {
                mcps: Vec::new(),
                live: HashMap::new(),
                chromes: Vec::new(),
                front: None,
                trigger: Trigger::Tick,
                since: SystemTime::UNIX_EPOCH,
            },
            chrome: 0,
            dialogs: Vec::new(),
            dialog: None,
            kept: None,
            next_dialog: 0,
            infobar: None,
        }
    }

    fn known_dialog(&self, id: u64) -> Option<&ax::AllowDialog> {
        self.dialogs.iter().find(|d| d.0 == id).map(|d| &d.1)
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

impl Env for RealEnv {
    fn trusted(&mut self) -> bool {
        !self.cancelled() && ax::trusted()
    }

    fn look(&mut self, mcps: &[Mcp]) -> Look {
        let chrome = server_sockets(self.chrome);
        let clients = mcps
            .iter()
            .flat_map(|m| {
                tcp_connections(m.pid)
                    .into_iter()
                    .filter(|c| chrome.listening.contains(&c.remote.port()))
                    .map(|c| Client {
                        pid: m.pid,
                        start_us: m.start_us,
                        local: c.local,
                        remote: c.remote,
                    })
            })
            .collect();
        let peers = chrome
            .accepted
            .iter()
            .map(|c| Peer {
                local: c.local,
                remote: c.remote,
            })
            .collect();
        Look { clients, peers }
    }

    fn rescan(&mut self) -> Vec<Mcp> {
        // A new `Scanner`: its argv cache is keyed by pid and start time, so a kept one could judge a process by the
        // argv from before an exec.
        claude_mcps(&Scanner::new().scan(), &self.job.live)
    }

    fn owner(&mut self, peer: Peer) -> Option<(i32, String)> {
        Scanner::new()
            .scan()
            .procs
            .into_iter()
            .find(|p| {
                tcp_connections(p.pid)
                    .iter()
                    .any(|c| (c.local, c.remote) == (peer.remote, peer.local))
            })
            .filter(|p| !p.comm.is_empty())
            .map(|p| (p.pid, p.comm))
    }

    fn dialog(&mut self, skip: &[u64]) -> Option<u64> {
        if self.cancelled() {
            return None;
        }
        let skipped: Vec<&ax::AllowDialog> = skip
            .iter()
            .filter_map(|&id| self.known_dialog(id))
            .collect();
        let found = ax::find_allow_dialog(self.chrome, &skipped);
        self.dialog = found.map(|dialog| {
            if let Some((id, _)) = self.dialogs.iter().find(|d| d.1 == dialog) {
                return *id;
            }
            self.next_dialog += 1;
            self.dialogs.push((self.next_dialog, dialog));
            self.next_dialog
        });
        self.kept = self.dialog.or(self.kept);
        let kept = self.kept;
        self.dialogs
            .retain(|d| skip.contains(&d.0) || Some(d.0) == kept);
        self.dialog
    }

    fn dialog_exists(&mut self, dialog: u64) -> bool {
        self.cancelled() || self.known_dialog(dialog).is_some_and(|d| !d.is_gone())
    }

    fn press(&mut self) {
        if !self.cancelled()
            && let Some(dialog) = self.dialog.and_then(|id| self.known_dialog(id))
        {
            dialog.press();
        }
    }

    fn infobar_open(&mut self) -> bool {
        self.infobar = (!self.cancelled())
            .then(|| ax::find_automation_infobar(self.chrome))
            .flatten();
        self.infobar.is_some()
    }

    fn close_infobar(&mut self) {
        if !self.cancelled()
            && let Some(infobar) = &self.infobar
        {
            infobar.close();
        }
    }

    fn now(&mut self) -> SystemTime {
        SystemTime::now()
    }

    fn wait(&mut self, time: Duration) {
        std::thread::sleep(time);
    }

    fn chrome_pid(&self) -> i32 {
        self.chrome
    }

    fn front_before(&self) -> Option<i32> {
        self.job.front
    }

    fn front_app(&mut self) -> Option<i32> {
        let (ask, answer) = channel();
        FRONT_ASKS.lock().ok()?.push(ask);
        main_queue::wake_main(answer_front);
        answer.recv_timeout(FRONT_WAIT).ok().flatten()
    }

    fn restore_front(&mut self, pid: i32) {
        if !self.cancelled() {
            ax::set_frontmost(pid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use claude_sessions_core::chrome_allow::LastKind;
    use claude_sessions_core::store::{Paths, StoreOptions};

    const CHROME: i32 = 500;
    const EDITOR: i32 = 600;

    /// A store that lists session `a`.
    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let session = format!(
            r#"{{"pid": {}, "sessionId": "a", "cwd": "/tmp/app", "status": "idle"}}"#,
            std::process::id()
        );
        std::fs::write(dir.path().join("a.json"), session).unwrap();
        let paths = Paths {
            sessions: dir.path().into(),
            projects: dir.path().join("projects"),
            tasks: dir.path().join("tasks"),
        };
        let mut store = Store::new(paths, StoreOptions::default());
        store.refresh(SystemTime::now());
        (dir, store)
    }

    /// A worker with no thread; the test holds its end of the results channel.
    fn worker() -> (Option<ChromeWorker>, Sender<RunResult>) {
        let (jobs, _) = channel();
        let (result_tx, results) = channel();
        let worker = ChromeWorker {
            jobs,
            results,
            in_flight: true,
            cancelled: Arc::default(),
        };
        (Some(worker), result_tx)
    }

    fn mcps() -> [Mcp; 1] {
        [Mcp {
            pid: 1,
            start_us: 1,
            session: "a".into(),
        }]
    }

    fn run() -> RunResult {
        let outcome = Outcome::Failed {
            at: SystemTime::now(),
        };
        (Some(outcome), BTreeSet::from(["a".to_string()]))
    }

    fn connected(store: &Store) -> bool {
        store.snapshot().chrome_connected.contains("a")
    }

    /// A worker and a store whose last run found `a` connected.
    fn settled() -> (
        Option<ChromeWorker>,
        Sender<RunResult>,
        tempfile::TempDir,
        Store,
    ) {
        let (mut worker, results) = worker();
        let (dir, mut store) = store();
        results.send(run()).unwrap();
        assert!(settle(&mut worker, &mut store, &mcps(), &[CHROME]));
        assert!(connected(&store));
        (worker, results, dir, store)
    }

    #[test]
    fn the_last_run_stands_while_chrome_is_reachable() {
        let (mut worker, _results, _dir, mut store) = settled();
        settle(&mut worker, &mut store, &mcps(), &[CHROME]);
        assert!(connected(&store));
        assert!(worker.is_some_and(|w| w.idle()));
    }

    #[test]
    fn nothing_is_connected_without_a_worker() {
        // The switch off: the app drops the worker first.
        let (_worker, _results, _dir, mut store) = settled();
        settle(&mut None, &mut store, &mcps(), &[CHROME]);
        assert!(!connected(&store));
    }

    #[test]
    fn nothing_is_connected_without_a_chrome() {
        let (mut worker, _results, _dir, mut store) = settled();
        assert!(!settle(&mut worker, &mut store, &mcps(), &[]));
        assert!(!connected(&store));
    }

    #[test]
    fn nothing_is_connected_without_an_mcp() {
        let (mut worker, _results, _dir, mut store) = settled();
        assert!(!settle(&mut worker, &mut store, &[], &[CHROME]));
        assert!(!connected(&store));
    }

    #[test]
    fn a_dead_worker_is_dropped_after_its_last_outcome() {
        let (mut worker, results, _dir, mut store) = settled();
        results.send(run()).unwrap();
        drop(results);
        settle(&mut worker, &mut store, &mcps(), &[CHROME]);
        assert!(worker.is_none());
        assert!(!connected(&store));
        assert_eq!(store.chrome_last.map(|l| l.kind), Some(LastKind::Failed));
    }

    #[test]
    fn a_late_run_does_not_refill_while_chrome_is_unreachable() {
        let (mut worker, results) = worker();
        let (_dir, mut store) = store();
        results.send(run()).unwrap();
        settle(&mut worker, &mut store, &mcps(), &[]);
        assert!(!connected(&store));
        assert_eq!(store.chrome_last.map(|l| l.kind), Some(LastKind::Failed));
        assert!(worker.is_some_and(|w| w.idle()));
    }

    #[test]
    fn chromes_are_asked_for_on_a_front_change_and_every_few_ticks() {
        let mut chromes = Chromes::default();
        let asked = std::cell::Cell::new(0);
        let mut at = |front| {
            chromes
                .at(front, || {
                    asked.set(asked.get() + 1);
                    vec![CHROME]
                })
                .to_vec()
        };
        for _ in 0..CHROMES_FOR {
            assert_eq!(at(Some(EDITOR)), [CHROME]);
        }
        assert_eq!(asked.get(), 1);
        at(Some(EDITOR));
        assert_eq!(asked.get(), 2);
        // A dialog pulls a Chrome forward: the list is fresh on that tick.
        at(Some(CHROME));
        assert_eq!(asked.get(), 3);
    }

    #[test]
    fn front_is_given_back_after_a_run_that_outlived_the_dialog() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut front = Front::default();
        front.see(Some(EDITOR), &[CHROME], at(0));
        front.sent();
        // A dialog pulls Chrome forward while the run is still going.
        for secs in 1..3 {
            front.see(Some(EDITOR), &[CHROME], at(secs));
        }
        front.see(Some(CHROME), &[CHROME], at(3));
        assert_eq!(front.before(at(4)), Some(EDITOR));
        front.sent();
        // Chrome stayed there through a job: it is where the user is.
        front.see(Some(CHROME), &[CHROME], at(5));
        assert_eq!(front.before(at(5)), None);
    }

    #[test]
    fn front_is_not_taken_from_a_user_a_few_seconds_in_chrome() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut front = Front::default();
        front.see(Some(EDITOR), &[CHROME], at(0));
        for secs in 1..=6 {
            front.see(Some(CHROME), &[CHROME], at(secs));
        }
        assert_eq!(front.before(at(6)), None);
    }

    #[test]
    fn front_is_given_back_after_one_tick_in_chrome() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut front = Front::default();
        front.see(Some(EDITOR), &[CHROME], at(0));
        front.see(Some(CHROME), &[CHROME], at(1));
        assert_eq!(front.before(at(2) - Duration::from_millis(1)), Some(EDITOR));
    }

    #[test]
    fn front_is_left_to_a_user_long_in_chrome() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut front = Front::default();
        front.see(Some(EDITOR), &[CHROME, 501], at(0));
        front.see(Some(501), &[CHROME, 501], at(1));
        // No job for a while (no MCP), then one.
        front.see(Some(501), &[CHROME, 501], at(11));
        assert_eq!(front.before(at(11)), None);
    }

    /// The watch after following `chrome`, with the pids `new` was asked for.
    fn follow(watched: &mut Watched<i32>, chrome: i32, made: Option<i32>) -> Vec<i32> {
        let mut asked = Vec::new();
        watched.follow(chrome, true, |pid| {
            asked.push(pid);
            made
        });
        asked
    }

    #[test]
    fn the_same_pid_keeps_the_watch() {
        let mut watched = Watched::default();
        assert_eq!(follow(&mut watched, CHROME, Some(1)), [CHROME]);
        assert!(follow(&mut watched, CHROME, Some(2)).is_empty());
        assert_eq!(watched.0, Some((CHROME, 1)));
    }

    #[test]
    fn a_new_chrome_pid_replaces_the_watch() {
        let mut watched = Watched::default();
        follow(&mut watched, CHROME, Some(1));
        assert_eq!(follow(&mut watched, 501, Some(2)), [501]);
        assert_eq!(watched.0, Some((501, 2)));
    }

    #[test]
    fn a_failed_watch_is_tried_again() {
        let mut watched = Watched::default();
        follow(&mut watched, CHROME, None);
        assert_eq!(watched.0, None);
        assert_eq!(follow(&mut watched, CHROME, Some(1)), [CHROME]);
        assert_eq!(watched.0, Some((CHROME, 1)));
    }

    #[test]
    fn no_permission_drops_the_watch() {
        let mut watched = Watched::default();
        follow(&mut watched, CHROME, Some(1));
        watched.follow(CHROME, false, |_| {
            panic!("registered without the permission")
        });
        assert_eq!(watched.0, None);
    }

    #[test]
    fn an_event_while_busy_is_sent_on_the_next_idle_tick() {
        let at = |secs| SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        let due = Some(at(1));
        assert_eq!(next_job(false, due, false, true, at(1)), None);
        assert_eq!(next_job(true, due, false, true, at(2)), None);
        assert_eq!(
            next_job(false, due, true, true, at(3)),
            Some((Trigger::Event, at(1)))
        );
        assert_eq!(next_job(false, None, true, true, at(3)), None);
        assert_eq!(
            next_job(true, None, true, true, at(4)),
            Some((Trigger::Tick, at(4)))
        );
        assert_eq!(next_job(true, due, true, false, at(4)), None);
    }
}
