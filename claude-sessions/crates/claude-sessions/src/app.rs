//! The app: the real `Store`, one panel per display, the 1 s tick, drag, hotkeys and keyboard mode.
//!
//! `AppState` lives in `Rc<RefCell<..>>` on the main thread. Every AppKit callback borrows, updates and releases;
//! anything that spins a nested run loop (menu, alert) or re-enters callbacks (`makeKeyWindow`, `orderOut`) runs on a
//! later main-queue turn with no borrow held.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime};

use claude_sessions_core::action::Action;
use claude_sessions_core::agents::{self, AgentEntry, AgentsSent};
use claude_sessions_core::auto_approve::AutoApprovePaths;
use claude_sessions_core::bitbucket::{BitbucketClient, CredentialReloading};
use claude_sessions_core::chrome_allow::{Mcp, claude_mcps, shim_candidates};
use claude_sessions_core::closed_sessions::ClosedStore;
use claude_sessions_core::cmux;
use claude_sessions_core::credentials::{self, Service};
use claude_sessions_core::feed::{FeedMonitor, UnixFeedTransport};
use claude_sessions_core::hotkeys::{HotKeyChoice, advance};
use claude_sessions_core::jira::JiraClient;
use claude_sessions_core::jira_monitor::JiraMonitor;
use claude_sessions_core::keyboard::KeyOutcome;
use claude_sessions_core::layout;
use claude_sessions_core::panel_state::{HotkeyToggle, PanelState};
use claude_sessions_core::pr_monitor::PRMonitor;
use claude_sessions_core::procs::{ProcModel, ProcTable, SCAN_EVERY_TICKS};
use claude_sessions_core::quota::QuotaReader;
use claude_sessions_core::scene::{HitId, Rect};
use claude_sessions_core::shell::run_process;
use claude_sessions_core::store::{Effect, Paths, Snapshot, Store, StoreOptions};
use claude_sessions_core::time::unix_secs;
use claude_sessions_macos::defaults::{UserDefaultsStore, beep, clock_text};
use claude_sessions_macos::keys::{self, KeyInfo, KeyMonitor};
use claude_sessions_macos::main_queue::{self, Ticker};
use claude_sessions_macos::menu as mac_menu;
use claude_sessions_macos::mouse::{self, MouseMonitors};
use claude_sessions_macos::process;
use claude_sessions_macos::procscan::Scanner;
use claude_sessions_macos::text::CoreTextMeasure;
use claude_sessions_macos::ui::{EventHandler, UiEvent, WidgetPanelHandle};
use claude_sessions_macos::{NotificationObserver, app as mac_app, ax, screens, workspace};
use url::Url;

use crate::actions::{self, Completion, Poster};
use crate::chrome_worker::{self, ChromeWorker};
use crate::effects::{RealRunner, claude_cli};
use crate::hits::{Click, ClickEnv, Target, Targets, disarm};
use crate::hotkey::{Hotkeys, Which};
use crate::menu::{self, Command, MenuContext};
use crate::panels::PanelHost;
use crate::settings::{self, Settings};
use crate::settings_model::{
    ExternalKey, Job, NEED_TOKEN, SettingsAction, SettingsEffect, SettingsModel, apply, email_key,
    external_key, note_field, submit_action, write_auto_approve,
};
use crate::views::settings::{SettingsView, WIDTH as SETTINGS_WIDTH};
use crate::{connect, drag, fields, focus, keyboard_mode, placement};

type Shared = Rc<RefCell<AppState>>;
type WeakState = Weak<RefCell<AppState>>;

/// Ticks a panel may stay off the active Space before it is rebuilt (Swift `rebuildPanelsOffSpace`).
const OFF_SPACE_TICKS: u32 = 3;

const ACCESSIBILITY_PANE: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

/// A fixed snapshot shown instead of the store (`CLAUDE_SESSIONS_FIXTURE`, `fixtures` feature only).
struct Fixture {
    snap: Snapshot,
    panel: PanelState,
    base: SystemTime,
    started: Instant,
}

/// Keychain results, read off the main thread and handed to the tick.
struct Credentials {
    accounts: HashMap<Service, String>,
    bitbucket: Option<(String, String)>,
    jira: Option<(String, String)>,
}

/// The Settings window. `tokens` holds what is typed in the secure token fields: it never goes into the model, the scene or a log
/// line, and is dropped with the window.
struct SettingsWindow {
    window: WidgetPanelHandle,
    model: SettingsModel,
    targets: Targets,
    tokens: HashMap<Service, String>,
    _key_monitor: Option<KeyMonitor>,
    /// The tallest the window may be (0.8 of its screen); taller content scrolls.
    max_h: f64,
    /// `settings_model::external_key` as of the last render; the tick re-renders only when it changes.
    rendered_key: ExternalKey,
    /// The app that was in front when the window opened; brought back when it closes.
    previous_app: Option<workspace::FrontApp>,
}

pub struct AppState {
    pub store: Store,
    pub kv: UserDefaultsStore,
    pub panels: Vec<PanelHost>,
    pub hotkeys: Hotkeys,
    /// Per panel: ticks spent off the active Space since it was last on it; absent until it has been on it once.
    off_space_ticks: HashMap<String, u32>,
    fixture: Option<Fixture>,
    saved: Settings,
    pr_prompt: String,
    /// The auto-approve switch files: `~/.claude` on a live run, the root under `CLAUDE_SESSIONS_ROOT`, `None` for a fixture.
    auto_approve: Option<AutoApprovePaths>,
    credentials: Option<Receiver<Credentials>>,
    /// A real run: not a fixture and not `CLAUDE_SESSIONS_ROOT`. Only a live run reads or writes the Keychain.
    live: bool,
    /// The clients the monitors poll with; a saved token is picked up with `reload()` (Swift `bitbucketClient`, `jiraClient`).
    bitbucket_client: Option<Arc<BitbucketClient>>,
    jira_client: Option<Arc<JiraClient>>,
    /// Results of cmux lookups, AppleScript and socket calls; `poster` fills it and wakes the main queue.
    completions: Receiver<Completion>,
    poster: Poster,
    /// The Settings window while it is open.
    settings: Option<SettingsWindow>,
    /// The services with a check or save running, which outlives the Settings window that started it.
    jobs: HashMap<Service, Job>,
    /// Sessions whose cmux surface lookup of the focus check is still running.
    looking_up: HashSet<String>,
    checking_focus: bool,
    /// Bumped when the focus check is cancelled; a result of an older one is dropped.
    focus_gen: u64,
    ticks: u64,
    /// The process scanner; `None` in fixture mode.
    procscan: Option<ProcScan>,
    /// The `claude agents --json` fetcher; `None` in fixture mode or once its thread is gone.
    agents: Option<AgentsFetch>,
    /// Whether this process may press in Chrome at all: a live run of the installed app.
    chrome_may_press: bool,
    /// The `chrome-allow` thread; `Some` only while the switch is on.
    chrome: Option<ChromeWorker>,
    /// The app that was in front before Chrome, while the switch is on.
    chrome_front: chrome_worker::Front,
    chromes: chrome_worker::Chromes,
    /// Since when a sheet event waits for a job.
    chrome_due: Option<SystemTime>,
}

/// `CLAUDE_SESSIONS_FRAME_LOG=1` also logs every scene rebuild (the renderer logs every node redraw).
pub(crate) fn frame_log() -> bool {
    std::env::var_os("CLAUDE_SESSIONS_FRAME_LOG").is_some()
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

/// The fixture state named by `CLAUDE_SESSIONS_FIXTURE`, built in a temp dir that is removed before returning.
#[cfg(feature = "fixtures")]
fn load_fixture() -> Option<Fixture> {
    use claude_sessions_core::fixtures::{STATES, fixed_now, view_now};
    let want = std::env::var("CLAUDE_SESSIONS_FIXTURE").ok()?;
    let (name, build_state) = STATES.iter().find(|(n, _)| *n == want).unwrap_or_else(|| {
        let names: Vec<&str> = STATES.iter().map(|(n, _)| *n).collect();
        eprintln!("unknown fixture {want:?}; one of {}", names.join(", "));
        &STATES[0]
    });
    let dir = std::env::temp_dir().join(format!("claude-sessions-fixture-{}", std::process::id()));
    let now = fixed_now();
    let (snap, panel) = build_state(&dir, now);
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("fixture {name}");
    Some(Fixture {
        snap,
        panel,
        base: view_now(name, now),
        started: Instant::now(),
    })
}

#[cfg(not(feature = "fixtures"))]
fn load_fixture() -> Option<Fixture> {
    None
}

/// The store of a live run: `CLAUDE_SESSIONS_ROOT` holds `sessions/`, `projects/` and `tasks/` and turns off the quota;
/// otherwise the paths are `~/.claude/...` with the OMC quota cache and the saved closed list.
fn make_store(root: Option<PathBuf>) -> Store {
    let claude = claude_dir(root.as_deref());
    let paths = Paths {
        sessions: claude.join("sessions"),
        projects: claude.join("projects"),
        tasks: claude.join("tasks"),
    };
    let options = match root {
        Some(_) => StoreOptions {
            start_hidden: true,
            is_running: Some(Box::new(process::is_running)),
            ..StoreOptions::default()
        },
        None => StoreOptions {
            start_hidden: true,
            quota: Some(QuotaReader::new(
                claude.join("plugins/oh-my-claudecode/.usage-cache-anthropic.json"),
            )),
            closed_store: UserDefaultsStore::new(None).map(|kv| ClosedStore::new(Box::new(kv))),
            is_running: Some(Box::new(process::is_running)),
            ..StoreOptions::default()
        },
    };
    Store::new(paths, options)
}

/// The Claude config directory: `CLAUDE_SESSIONS_ROOT` when set (`root`), else `~/.claude`.
fn claude_dir(root: Option<&Path>) -> PathBuf {
    root.map_or_else(|| home().join(".claude"), Path::to_path_buf)
}

/// Reads the Keychain on a worker thread (it spawns `security`); the tick picks the result up.
fn read_credentials() -> Receiver<Credentials> {
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new()
        .name("claude-sessions.credentials".into())
        .spawn(move || {
            let read = |s| credentials::read(s);
            let (bitbucket, jira) = (read(Service::Bitbucket), read(Service::Jira));
            let accounts = [(Service::Bitbucket, &bitbucket), (Service::Jira, &jira)]
                .into_iter()
                .filter_map(|(s, c)| c.as_ref().map(|(account, _)| (s, account.clone())))
                .collect();
            let _ = tx.send(Credentials {
                accounts,
                bitbucket,
                jira,
            });
        });
    if let Err(e) = spawned {
        eprintln!("credentials thread: {e}");
    }
    rx
}

/// What one scan gives: the process table, the `chrome-devtools-mcp` processes of live sessions and the shims of
/// Chrome's web apps.
type Scanned = (ProcTable, Vec<Mcp>, Vec<i32>);

/// What one scan needs: `Store::live_pids` for the process table and `Store::claudes` for the MCPs.
type ScanJob = (HashMap<String, i32>, HashMap<i32, String>);

/// The process scanner's worker thread: one `ScanJob` in, one `Scanned` out.
struct ProcScan {
    jobs: Sender<ScanJob>,
    tables: Receiver<Scanned>,
    /// Of the last scan.
    mcps: Vec<Mcp>,
    /// Of the last scan.
    shims: Vec<i32>,
    /// A scan job was sent and its table has not come back yet; at most one runs at a time.
    in_flight: bool,
    /// A kill finished: scan on the next tick instead of waiting for the 5th.
    rescan: bool,
}

/// Starts the thread that owns the `Scanner` and the `ProcModel`; the tick sends jobs and picks the tables up.
fn start_procscan() -> Option<ProcScan> {
    let (jobs, job_rx) = channel::<ScanJob>();
    let (table_tx, tables) = channel();
    let spawned = std::thread::Builder::new()
        .name("claude-sessions.procscan".into())
        .spawn(move || {
            let (mut scanner, mut model) = (Scanner::new(), ProcModel::default());
            for (live, claudes) in job_rx {
                let scan = scanner.scan();
                let mut shims = shim_candidates(&scan);
                shims.retain(|&pid| workspace::is_chrome_shim(pid));
                let scanned = (
                    model.update(&scan, &live),
                    claude_mcps(&scan, &claudes),
                    shims,
                );
                if table_tx.send(scanned).is_err() {
                    break;
                }
            }
        });
    match spawned {
        Ok(_) => Some(ProcScan {
            jobs,
            tables,
            mcps: Vec::new(),
            shims: Vec::new(),
            in_flight: false,
            rescan: false,
        }),
        Err(e) => {
            eprintln!("procscan thread: {e}");
            None
        }
    }
}

/// One tick of scan bookkeeping: takes finished tables into `store`, starts the next job when due. False once the scanner
/// thread is gone.
fn step_scan(scan: &mut ProcScan, store: &mut Store, ticks: u64) -> bool {
    loop {
        match scan.tables.try_recv() {
            Ok((table, mcps, shims)) => {
                scan.in_flight = false;
                scan.mcps = mcps;
                scan.shims = shims;
                store.set_procs(table);
            }
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => return false,
        }
    }
    let due = ticks.is_multiple_of(SCAN_EVERY_TICKS) || scan.rescan;
    if due && !scan.in_flight {
        if scan
            .jobs
            .send((store.live_pids(), store.claudes()))
            .is_err()
        {
            return false;
        }
        scan.in_flight = true;
        scan.rescan = false;
    }
    true
}

type AgentsResult = (Option<Vec<AgentEntry>>, AgentsSent);

/// The `claude agents --json` worker thread: one job (a unit) in, one fetch result out.
struct AgentsFetch {
    jobs: Sender<AgentsSent>,
    results: Receiver<AgentsResult>,
    /// A fetch job was sent and its result has not come back yet; at most one runs at a time.
    in_flight: bool,
}

/// Runs `claude agents --json`; `None` when HOME is unset, the binary is missing, it fails, times out or prints no JSON array.
fn fetch_agents() -> Option<Vec<AgentEntry>> {
    let claude = claude_cli()?;
    let out = run_process(
        &claude,
        &["agents", "--json"],
        Duration::from_secs(3),
        true,
        None,
    )?;
    agents::parse(out.as_bytes())
}

fn start_agents_fetch() -> Option<AgentsFetch> {
    let (jobs, job_rx) = channel::<AgentsSent>();
    let (result_tx, results) = channel();
    spawn_named("claude-sessions.agents", move || {
        for sent in job_rx {
            if result_tx.send((fetch_agents(), sent)).is_err() {
                break;
            }
        }
    })
    .then(|| AgentsFetch {
        jobs,
        results,
        in_flight: false,
    })
}

/// One tick of agents bookkeeping: takes finished fetches into `store`, starts the next one when the store says it is due.
/// False once the fetch thread is gone.
fn step_agents(fetch: &mut AgentsFetch, store: &mut Store) -> bool {
    loop {
        match fetch.results.try_recv() {
            Ok((list, sent)) => {
                fetch.in_flight = false;
                store.set_agents(list, sent);
            }
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => return false,
        }
    }
    if !fetch.in_flight && store.agents_due() {
        // The time is taken before the CLI runs, with the files it is sent for.
        if fetch
            .jobs
            .send(store.agents_sent(SystemTime::now()))
            .is_err()
        {
            return false;
        }
        fetch.in_flight = true;
    }
    true
}

/// Runs `f` with the state borrowed. A failed borrow is a re-entrancy bug: debug builds panic, release builds drop
/// the event.
fn with_state<R>(weak: &WeakState, f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    let shared = weak.upgrade()?;
    let Ok(mut state) = shared.try_borrow_mut() else {
        eprintln!("bug: AppState borrowed during a callback");
        debug_assert!(false, "AppState re-entered");
        return None;
    };
    Some(f(&mut state))
}

impl AppState {
    fn now(&self) -> SystemTime {
        match &self.fixture {
            Some(f) => f.base + f.started.elapsed(),
            None => SystemTime::now(),
        }
    }

    fn hidden(&self) -> bool {
        match &self.fixture {
            Some(f) => f.snap.hidden,
            None => self.store.hidden(),
        }
    }

    fn peeking(&self) -> bool {
        match &self.fixture {
            Some(f) => f.snap.peeking,
            None => self.store.peeking(),
        }
    }

    fn snapshot(&self) -> Snapshot {
        match &self.fixture {
            Some(f) => f.snap.clone(),
            None => self.store.snapshot(),
        }
    }

    /// Rebuilds every panel's scene; `why` is only for the frame log.
    fn render(&mut self, why: &str) {
        let (snap, now) = (self.snapshot(), self.now());
        for host in &mut self.panels {
            host.render(&snap, &self.store.drafts, now, why);
        }
    }

    /// Expands under the pointer, collapses when it leaves, and only takes mouse events over the card (Swift `trackMouse`).
    fn track_mouse(&mut self) {
        let now = self.now();
        if self.hidden() {
            return;
        }
        let peeking = self.peeking();
        let mut changed = false;
        for host in &mut self.panels {
            let inside = host.pointer_inside();
            let want = host.state.pointer_wants(inside);
            let was = host.state.hovering;
            if host.state.editing.is_none() && want != was {
                host.state.hovering = want;
                if want {
                    self.store.peek_until = None;
                }
                changed = true;
            }
            if !host.state.hovering && host.state.keyboard && host.state.editing.is_none() {
                host.state.keyboard = false;
                changed = true;
            }
            let row = if inside && host.state.expanded(peeking) {
                host.row_under_pointer()
            } else {
                None
            };
            let hovered = host.state.hovered_row.clone();
            match (&row, &hovered) {
                (Some(id), _) => host.state.note_row_hover(id, true, now),
                (None, Some(old)) => host.state.note_row_hover(old, false, now),
                (None, None) => {}
            }
            // The row's hover fill shows with the next scene.
            changed |= host.state.hovered_row != hovered;
            // Only the card takes clicks, also while pinned open or editing: the rest of the canvas must reach the app beneath.
            if host.window.ignores_mouse() == inside {
                host.window.set_ignores_mouse(!inside);
            }
        }
        if changed {
            self.render("pointer");
        }
    }

    /// The 1 s tick: refresh the store, show or hide the panels, clear a dwelled mark, rebuild what changed.
    /// Returns true when a panel was dropped off its Space and the panels have to be synced again.
    fn on_tick(&mut self) -> bool {
        let now = self.now();
        self.pick_up_credentials();
        if self.fixture.is_none() {
            self.fetch_agents_list();
            self.refresh_and_chime(now);
            self.ticks += 1;
            self.scan_processes();
            if self.ticks.is_multiple_of(2) {
                self.check_focused_pane();
            }
            self.allow_chrome();
            self.persist_settings();
        }
        if self.settings.is_some() {
            self.check_accessibility();
            self.read_auto_approve();
        }
        if self.settings.as_ref().is_some_and(|w| {
            let key = external_key(
                &self.store,
                &w.model,
                &self.hotkeys.failed,
                SystemTime::now(),
            );
            w.rendered_key != key
        }) {
            self.render_settings();
        }
        let snap = self.snapshot();
        let dropped = self.sync_visibility(&snap);
        self.track_mouse();
        let mut seen = Vec::new();
        for host in &mut self.panels {
            if let Some(id) = host
                .state
                .due_mark_seen(now, |id| snap.unseen.contains_key(id))
            {
                seen.push(Action::MarkSeen(id));
            }
        }
        for a in &seen {
            self.store.apply(a, now);
        }
        let snap = if seen.is_empty() {
            snap
        } else {
            self.snapshot()
        };
        let mut rebuilt = false;
        for host in &mut self.panels {
            let expanded = host.state.expanded(snap.peeking);
            if !seen.is_empty() || host.gate.needs_rebuild(&snap, expanded, now) {
                host.render(&snap, &self.store.drafts, now, "tick");
                rebuilt = true;
            }
        }
        if rebuilt && frame_log() {
            eprintln!("tick rebuilt");
        }
        dropped
    }

    /// Shows or hides the panels with the store's `hidden`, and drops a panel that fell off the active Space.
    fn sync_visibility(&mut self, snap: &Snapshot) -> bool {
        for host in &self.panels {
            if snap.hidden && host.window.is_visible() {
                host.window.hide();
                host.window.set_ignores_mouse(true);
            } else if !snap.hidden && !host.window.is_visible() {
                host.window.show();
            }
        }
        // A `.canJoinAllSpaces` panel should always be on the active Space, but after a long run the WindowServer can drop
        // it from every Space while `isVisible` stays true; a new window brings it back. Only a panel seen on the active
        // Space counts, so a Space a new window cannot join either costs one rebuild, not one every few seconds.
        let mut dropped = false;
        let ticks = &mut self.off_space_ticks;
        self.panels.retain(|host| {
            if snap.hidden || !host.window.is_visible() {
                return true;
            }
            if host.window.is_on_active_space() {
                ticks.insert(host.key.clone(), 0);
                return true;
            }
            let Some(n) = ticks.get_mut(&host.key) else {
                return true;
            };
            *n += 1;
            if *n < OFF_SPACE_TICKS {
                return true;
            }
            host.window.close();
            ticks.remove(&host.key);
            dropped = true;
            false
        });
        dropped
    }

    /// Takes a finished scan into the store, and starts the next one every `SCAN_EVERY_TICKS` ticks (or the tick after a kill).
    fn scan_processes(&mut self) {
        let Some(scan) = &mut self.procscan else {
            return;
        };
        if !step_scan(scan, &mut self.store, self.ticks) {
            // The scanner thread is gone: an empty table lets the store prune and the widget hide, and no more jobs go out.
            self.procscan = None;
            self.store.set_procs(ProcTable::default());
        }
    }

    /// Takes the auto-approve files into the store.
    fn read_auto_approve(&mut self) {
        if let Some(paths) = &self.auto_approve {
            self.store.auto_approve = paths.read();
        }
    }

    /// Writes the auto-approve switch and shows what the files then say.
    fn set_auto_approve(&mut self, on: bool) {
        match &self.auto_approve {
            Some(paths) => {
                let model = self.settings.as_mut().map(|w| &mut w.model);
                write_auto_approve(model, &mut self.store, paths, on);
            }
            None => self.store.auto_approve.on = on,
        }
        self.render_settings();
    }

    /// Whether the Accessibility permission is missing, asked only while the switch is on: off means no AX call.
    fn check_accessibility(&mut self) {
        if self.store.chrome_auto_allow {
            self.store.chrome_no_permission = !ax::trusted();
        }
    }

    /// The switch is on in a process that may press.
    fn chrome_on(&self) -> bool {
        self.chrome_may_press && self.store.chrome_auto_allow
    }

    /// With the switch on: takes finished runs of the `chrome-allow` thread into the store and sends the next one. Off
    /// means no thread and no AX call.
    fn allow_chrome(&mut self) {
        if !self.chrome_on() {
            self.chrome = None;
            self.chrome_front = Default::default();
            self.chromes = Default::default();
            self.chrome_due = None;
            chrome_worker::settle(&mut self.chrome, &mut self.store, &[], &[]);
            return;
        }
        if self.chrome.is_none() {
            self.chrome = ChromeWorker::start(chrome_sheet);
        }
        let front = workspace::frontmost_pid();
        self.chromes.at(front, workspace::chrome_pids);
        self.see_front(front);
        // The fallback goes every other tick: a new connection is still seen within about 2 s, and the thread wakes half
        // as often. The front app is noted on every tick, so a dialog's jump is at most one tick old when the job goes.
        self.send_chrome_job(self.ticks.is_multiple_of(2));
    }

    /// Notes the app in front for the give-back; the shims of Chrome's web apps count as Chrome.
    fn see_front(&mut self, front: Option<i32>) {
        let shims = self.procscan.as_ref().map_or(&[][..], |s| &s.shims);
        let pids = chrome_worker::ui_pids(self.chromes.current(), shims);
        self.chrome_front.see(front, &pids, Instant::now());
    }

    /// A watched Chrome or web app shim made a sheet or a window, which may be the dialog: sends a job at once, or on the
    /// first tick the thread is idle. Nothing is pressed because of this; the run checks the connections as on any tick.
    fn on_chrome_sheet(&mut self) {
        if !self.chrome_on() {
            return;
        }
        self.chrome_due.get_or_insert_with(SystemTime::now);
        self.see_front(workspace::frontmost_pid());
        self.send_chrome_job(false);
    }

    /// Takes the finished runs into the store, and sends a job when one is due and the thread is idle.
    fn send_chrome_job(&mut self, even_tick: bool) {
        let mcps = self.procscan.as_ref().map_or(&[][..], |s| &s.mcps);
        let shims = self.procscan.as_ref().map_or(&[][..], |s| &s.shims);
        let chromes = self.chromes.current();
        let reachable = chrome_worker::settle(&mut self.chrome, &mut self.store, mcps, chromes);
        // With nothing to reach, the event is not kept for a later, unrelated job.
        if !reachable {
            self.chrome_due = None;
        }
        let Some(worker) = &mut self.chrome else {
            return;
        };
        let Some((trigger, since)) = chrome_worker::next_job(
            even_tick,
            self.chrome_due,
            worker.idle(),
            reachable,
            SystemTime::now(),
        ) else {
            return;
        };
        self.chrome_due = None;
        worker.send(chrome_worker::Job {
            mcps: mcps.to_vec(),
            claudes: self.store.claudes(),
            chromes: chromes.to_vec(),
            shims: shims.to_vec(),
            front: self.chrome_front.before(Instant::now()),
            trigger,
            since,
        });
        self.chrome_front.sent();
    }

    /// Takes a finished `claude agents --json` fetch into the store and starts the next when due. A dead thread drops the fetcher
    /// and the store's list (the fallback rule).
    fn fetch_agents_list(&mut self) {
        let Some(fetch) = &mut self.agents else {
            return;
        };
        if !step_agents(fetch, &mut self.store) {
            self.agents = None;
            self.store.clear_agents();
        }
    }

    fn pick_up_credentials(&mut self) {
        let Some(rx) = &self.credentials else { return };
        let Ok(found) = rx.try_recv() else { return };
        self.credentials = None;
        self.store.accounts = found.accounts;
        // A service that already has a client keeps it (`connected` reloads it); only a new one gets a monitor.
        if self.bitbucket_client.is_none()
            && let Some((account, token)) = found.bitbucket
        {
            let client = Arc::new(BitbucketClient::new(&account, &token));
            self.store.pr_monitor = Some(PRMonitor::new(client.clone(), true));
            self.bitbucket_client = Some(client);
        }
        if self.jira_client.is_none()
            && let Some((account, token)) = found.jira
        {
            let client = Arc::new(JiraClient::new(&account, &token));
            self.store.jira_monitor = Some(JiraMonitor::new(client.clone(), true));
            self.jira_client = Some(client);
        }
    }
}

/// Creates panels for new displays, moves the others to their saved place and closes those of removed ones.
fn sync_panels(weak: &WeakState) {
    let Some(keyed) = screens::keyed_screens() else {
        return;
    };
    with_state(weak, |state| {
        state.panels.retain(|p| {
            let keep = keyed.iter().any(|s| s.key == p.key);
            if !keep {
                p.window.close();
                state.off_space_ticks.remove(&p.key);
            }
            keep
        });
        let placed = placement::sync(&state.kv, &keyed);
        let snap = state.snapshot();
        for (screen, placed) in keyed.iter().zip(&placed) {
            if let Some(host) = state.panels.iter_mut().find(|p| p.key == screen.key) {
                host.apply_placed(screen.frame, placed);
                continue;
            }
            eprintln!("screen {} frame {:?}", screen.key, screen.frame);
            let panel = state
                .fixture
                .as_ref()
                .map(|f| f.panel.clone())
                .unwrap_or_default();
            let on_event: Rc<dyn Fn(UiEvent)> = {
                let (weak, key) = (weak.clone(), screen.key.clone());
                Rc::new(move |event| handle_event(&weak, &key, event))
            };
            let on_resign = {
                let (weak, key) = (weak.clone(), screen.key.clone());
                move || {
                    let (weak, key) = (weak.clone(), key.clone());
                    main_queue::async_main(move || on_resign_key(&weak, &key));
                }
            };
            let Some(host) =
                PanelHost::new(screen, placed, panel, snap.clone(), on_event, on_resign)
            else {
                continue;
            };
            let clamp: claude_sessions_macos::ui::ClampHandler = {
                let (weak, key) = (weak.clone(), screen.key.clone());
                Rc::new(move |origin| {
                    with_state(&weak, |s| {
                        let host = s.panels.iter().find(|p| p.key == key)?;
                        Some(layout::clamp_drag(
                            origin,
                            layout::CANVAS,
                            host.visible,
                            host.state.anchor,
                            host.screen,
                        ))
                    })
                    .flatten()
                    .unwrap_or(origin)
                })
            };
            host.window.set_clamp(clamp);
            if !snap.hidden {
                host.window.show();
            }
            state.panels.push(host);
        }
        state.render("screens");
    });
}

fn handle_event(weak: &WeakState, key: &str, event: UiEvent) {
    match event {
        UiEvent::Click(id) => on_click(weak, key, id),
        UiEvent::Dragged {
            start,
            raw,
            clamped,
        } => {
            with_state(weak, |s| {
                let Some(host) = s.panels.iter_mut().find(|p| p.key == key) else {
                    return;
                };
                let placed = drag::settle(
                    &s.kv,
                    key,
                    (start, raw, clamped),
                    layout::CANVAS,
                    host.state.anchor,
                    host.screen,
                );
                let screen = host.screen;
                host.apply_placed(screen, &placed);
                s.render("drag");
                s.track_mouse();
            });
        }
        UiEvent::RightClick { at, hit } => {
            let Some((view, screen, ctx)) = with_state(weak, |s| {
                let host = s.panels.iter().find(|p| p.key == key)?;
                let target = hit.and_then(|id| host.targets.get(id));
                Some((
                    host.window.view(),
                    host.screen,
                    MenuContext::new(target, &s.store),
                ))
            })
            .flatten() else {
                return;
            };
            let weak = weak.clone();
            main_queue::run_loop_later(move || show_menu(&weak, &view, at, screen, ctx));
        }
        // AppKit is inside the delegate method of the field: a render that freed the field (and its delegate) now would
        // free it while it runs. The draft is kept at once, so it always equals the text on screen when the render runs.
        UiEvent::FieldChanged { key: field, text } => {
            let kept = with_state(weak, |s| {
                let snap = s.snapshot();
                let host = s.panels.iter_mut().find(|p| p.key == key)?;
                fields::changed(&field, &text, &mut s.store.drafts, &mut host.state, &snap);
                Some(())
            })
            .flatten();
            if kept.is_none() {
                return;
            }
            let (weak, key) = (weak.clone(), key.to_string());
            main_queue::async_main(move || {
                // Only the panel that owns the field has anything new to show.
                with_state(&weak, |s| {
                    let (snap, now) = (s.snapshot(), s.now());
                    if let Some(host) = s.panels.iter_mut().find(|p| p.key == key) {
                        host.render(&snap, &s.store.drafts, now, "field");
                    }
                });
            });
        }
        UiEvent::FieldSubmit { key: field } => {
            let (weak, key) = (weak.clone(), key.to_string());
            main_queue::async_main(move || {
                let target = with_state(&weak, |s| {
                    let host = s.panels.iter().find(|p| p.key == key)?;
                    fields::submit_target(&field, &s.store.drafts, &host.state, &host.snapshot)
                })
                .flatten();
                match target {
                    Some(target) => click_target(&weak, &key, &target),
                    None => beep(),
                }
            });
        }
        // Leaving a field changes nothing in the widget: only the Settings window saves on it.
        UiEvent::FieldEnded { .. } => {}
        // Same turn rule as `FieldSubmit`. Keyboard mode stays; key status follows the key-sync rules.
        UiEvent::FieldCancel { key: field } => {
            let (weak, key) = (weak.clone(), key.to_string());
            main_queue::async_main(move || {
                let ended = with_state(&weak, |s| {
                    let (snap, now) = (s.snapshot(), s.now());
                    let host = s.panels.iter_mut().find(|p| p.key == key)?;
                    fields::cancel(&field, &mut host.state)
                        .then(|| host.render(&snap, &s.store.drafts, now, "cancel"))
                })
                .flatten();
                if ended.is_some() {
                    schedule_key_sync(&weak);
                }
            });
        }
    }
}

fn cmux_frontmost() -> bool {
    workspace::frontmost_bundle_id().as_deref() == Some(cmux::BUNDLE_ID)
}

/// Runs `work` on a thread called `name`; false (after logging) when the thread could not start.
pub(crate) fn spawn_named(name: &str, work: impl FnOnce() + Send + 'static) -> bool {
    let spawned = std::thread::Builder::new().name(name.into()).spawn(work);
    if let Err(e) = &spawned {
        eprintln!("{name} thread: {e}");
    }
    spawned.is_ok()
}

fn spawn_cmux(work: impl FnOnce() + Send + 'static) {
    spawn_named("claude-sessions.cmux", work);
}

/// The cmux half of a focus or chime check; blocks, so worker threads only.
fn query_cmux(
    targets: &[(String, Option<i32>)],
    known_surface: bool,
) -> (Vec<focus::Located>, Option<String>) {
    let cli = workspace::cmux_cli_path();
    focus::gather(
        targets,
        known_surface,
        |id| cli.as_deref().and_then(|c| cmux::surface(c, id)),
        || cli.as_deref().and_then(cmux::focused_surface),
    )
}

/// Pops up the right-click menu of the panel on `screen`; a choice is applied on a later turn, so a window never opens inside
/// the menu's run loop.
fn show_menu(
    weak: &WeakState,
    view: &claude_sessions_macos::ui::SceneView,
    at: claude_sessions_core::scene::Point,
    screen: Rect,
    ctx: MenuContext,
) {
    set_menu_open(weak, true);
    popup_commands(view, menu::build(&ctx), at, weak, move |weak, command| {
        apply_command(weak, &command, screen)
    });
    set_menu_open(weak, false);
}

/// Pops up `built` at `at`; the picked command goes to `on_pick` on a later run-loop turn.
fn popup_commands(
    view: &claude_sessions_macos::ui::SceneView,
    built: menu::Menu,
    at: claude_sessions_core::scene::Point,
    weak: &WeakState,
    on_pick: impl Fn(&WeakState, Command) + Clone + 'static,
) {
    let commands = built.commands;
    let pick_weak = weak.clone();
    mac_menu::popup(view, &built.entries, at, move |id| {
        let Some(command) = usize::try_from(id)
            .ok()
            .and_then(|i| commands.get(i))
            .cloned()
        else {
            return;
        };
        let (weak, on_pick) = (pick_weak.clone(), on_pick.clone());
        main_queue::run_loop_later(move || on_pick(&weak, command));
    });
}

/// Holds the panels' hover while the context menu runs; closing it re-checks the pointer, so the card collapses then if it left.
/// A refused borrow on clear is retried on a later run-loop turn: a flag left set would keep every panel's hover open.
fn set_menu_open(weak: &WeakState, open: bool) {
    let apply = move |s: &mut AppState| {
        for host in &mut s.panels {
            host.state.menu_open = open;
        }
        if !open {
            s.track_mouse();
        }
    };
    if open {
        // Never deferred: a retried set would run after the clear and leave the flag stuck.
        try_apply(weak, &apply);
    } else {
        apply_or_defer(weak, apply);
    }
}

/// Runs `apply` on the state now, or on a later run-loop turn if the state is borrowed right now (until it is free).
fn apply_or_defer<T: 'static>(weak: &Weak<RefCell<T>>, apply: impl Fn(&mut T) + 'static) {
    if try_apply(weak, &apply) {
        return;
    }
    let weak = weak.clone();
    main_queue::run_loop_later(move || apply_or_defer(&weak, apply));
}

/// Applies `apply` unless the state is borrowed; false only when it was borrowed (a dropped state needs no retry).
fn try_apply<T>(weak: &Weak<RefCell<T>>, apply: &impl Fn(&mut T)) -> bool {
    let Some(shared) = weak.upgrade() else {
        return true;
    };
    let Ok(mut state) = shared.try_borrow_mut() else {
        return false;
    };
    apply(&mut state);
    true
}

fn apply_command(weak: &WeakState, command: &Command, screen: Rect) {
    match command {
        Command::Settings => open_settings(weak, None, screen),
        Command::Hotkey(which, choice) => apply_hotkey(weak, *which, choice.clone()),
        Command::HidePrs { session, prs } => {
            with_state(weak, |s| {
                for pr in prs {
                    s.store.hide_pr(session, pr);
                }
                let now = s.now();
                s.refresh_and_chime(now);
                s.render("hide prs");
            });
        }
        Command::ShowHiddenPrs(session) => {
            with_state(weak, |s| {
                s.store.show_hidden_prs(session);
                let now = s.now();
                s.refresh_and_chime(now);
                s.render("show pr");
            });
        }
        Command::Quit => {
            // What is typed in the open Settings window is saved first.
            if with_state(weak, |s| s.settings.is_some()).unwrap_or(false) {
                run_settings_action(weak, SettingsAction::Close);
            }
            mac_app::quit()
        }
    }
}

fn apply_hotkey(weak: &WeakState, which: Which, choice: HotKeyChoice) {
    with_state(weak, |s| {
        s.hotkeys
            .set(&s.kv, which, choice, hotkey_handler(weak, which));
        if s.hotkeys.failed.contains(which.name()) {
            eprintln!("hotkey {} is used by another app", which.name());
        }
        s.render_settings();
    });
}

/// Opens the Settings window centred on `screen`, or brings the open one to the front; `focus` puts the cursor in that
/// service's Email field. Call it with no state borrowed.
fn open_settings(weak: &WeakState, focus: Option<Service>, screen: Rect) {
    with_state(weak, |s| {
        if s.settings.is_none() {
            let on_event: EventHandler = {
                let weak = weak.clone();
                Rc::new(move |event| handle_settings_event(&weak, event))
            };
            let previous_app = workspace::frontmost_other_app();
            let Some(window) = WidgetPanelHandle::new_key(
                Rect::new(screen.x, screen.y, SETTINGS_WIDTH, 100.0),
                on_event,
            ) else {
                return;
            };
            let mut model = SettingsModel::new(&s.store, &s.pr_prompt, s.live);
            for (service, job) in &s.jobs {
                model.resume(*service, *job);
            }
            s.settings = Some(SettingsWindow {
                window,
                model,
                targets: Targets::default(),
                tokens: HashMap::new(),
                _key_monitor: make_settings_key_monitor(weak),
                max_h: screen.h * 0.8,
                rendered_key: ExternalKey::default(),
                previous_app,
            });
            s.check_accessibility();
            s.read_auto_approve();
            s.render_settings();
            if let Some(w) = &s.settings {
                let f = w.window.frame();
                w.window.set_frame(Rect::new(
                    screen.x + (screen.w - f.w) / 2.0,
                    screen.y + (screen.h - f.h) / 2.0,
                    f.w,
                    f.h,
                ));
            }
        }
        if let Some(w) = &s.settings {
            w.window.show_key();
            if let Some(service) = focus {
                w.window.focus_field(&email_key(service));
            }
        }
    });
}

/// The key monitor of the Settings window: Esc (when no field is being edited) and ⌘W close it. It acts only while the
/// window is key; Esc in a field reaches the field, which sends `FieldCancel`.
fn make_settings_key_monitor(weak: &WeakState) -> Option<KeyMonitor> {
    let weak = weak.clone();
    KeyMonitor::new(move |info: &KeyInfo| {
        let close = with_state(&weak, |s| {
            let w = s.settings.as_ref()?;
            if !w.window.is_key() {
                return None;
            }
            let escape = info.key_code == keys::KEY_CODE_ESCAPE
                && keyboard_mode::no_modifiers(info.flags)
                && !w.window.is_editing();
            let close_key = info.chars == "w" && keyboard_mode::command_only(info.flags);
            Some(escape || close_key)
        })
        .flatten()
        .unwrap_or(false);
        if close {
            let weak = weak.clone();
            main_queue::async_main(move || run_settings_action(&weak, SettingsAction::Close));
        }
        close
    })
}

/// Events of the Settings window. Each is handled on a later turn: AppKit is inside the view or field when it sends one,
/// and a render or a close now would free what is running. Only the typed text is kept at once.
fn handle_settings_event(weak: &WeakState, event: UiEvent) {
    match event {
        UiEvent::Click(id) => {
            let action = with_state(weak, |s| match s.settings.as_ref()?.targets.get(id)? {
                Target::Settings(a) => Some(a.clone()),
                _ => None,
            })
            .flatten();
            if let Some(action) = action {
                let weak = weak.clone();
                main_queue::async_main(move || run_settings_action(&weak, action));
            }
        }
        UiEvent::FieldChanged { key, text } => {
            // The text reaches the model at once, so any render that runs before the deferred one builds from what is on
            // screen; these actions ask for no effect. Only the render waits.
            let kept = with_state(weak, |s| {
                let w = s.settings.as_mut()?;
                let action = note_field(&mut w.tokens, &key, &text)?;
                apply(&mut w.model, &mut s.store, action, SystemTime::now());
                Some(())
            })
            .flatten();
            if kept.is_some() {
                let weak = weak.clone();
                main_queue::async_main(move || {
                    with_state(&weak, |s| s.render_settings());
                });
            }
        }
        // Return or leaving a field saves what the field commits (Site, Prompt); saving the same value twice writes once.
        UiEvent::FieldSubmit { key } | UiEvent::FieldEnded { key } => {
            if let Some(action) = submit_action(&key) {
                let weak = weak.clone();
                main_queue::async_main(move || run_settings_action(&weak, action));
            }
        }
        UiEvent::FieldCancel { .. } => {
            let weak = weak.clone();
            main_queue::async_main(move || {
                // A multi-line field sends its `FieldSubmit` when the edit ends.
                let window =
                    with_state(&weak, |s| s.settings.as_ref().map(|w| w.window.clone())).flatten();
                if let Some(window) = window {
                    window.end_editing();
                }
            });
        }
        UiEvent::RightClick { .. } | UiEvent::Dragged { .. } => {}
    }
}

/// Applies an action to the model, runs what it asks for and shows the result.
fn run_settings_action(weak: &WeakState, action: SettingsAction) {
    let effects = with_state(weak, |s| {
        // Turning the switch on is the first moment the permission matters.
        if action == SettingsAction::ToggleChromeAllow && !s.store.chrome_auto_allow {
            s.store.chrome_no_permission = !ax::trusted();
        }
        let w = s.settings.as_mut()?;
        Some(apply(&mut w.model, &mut s.store, action, SystemTime::now()))
    })
    .flatten()
    .unwrap_or_default();
    with_state(weak, |s| s.render_settings());
    for effect in effects {
        run_settings_effect(weak, effect);
    }
}

fn run_settings_effect(weak: &WeakState, effect: SettingsEffect) {
    match effect {
        SettingsEffect::Persist => {
            with_state(weak, |s| {
                s.persist_settings();
                s.render("settings");
            });
        }
        SettingsEffect::SetPrompt(prompt) => {
            with_state(weak, |s| {
                s.pr_prompt = prompt;
                s.persist_settings();
            });
        }
        SettingsEffect::PopupHotkey(which) => {
            let weak = weak.clone();
            main_queue::run_loop_later(move || popup_hotkey_menu(&weak, which));
        }
        SettingsEffect::RunCheck {
            service,
            email,
            site,
        } => run_check(weak, service, &email, site),
        SettingsEffect::RunSave {
            service,
            email,
            site,
        } => run_save(weak, service, &email, site),
        SettingsEffect::OpenTokenPage => {
            if let Ok(url) = Url::parse(Service::TOKEN_PAGE) {
                workspace::open_https(&url);
            }
        }
        SettingsEffect::SetAutoApprove(on) => {
            with_state(weak, |s| s.set_auto_approve(on));
        }
        SettingsEffect::RequestAccessibility => ax::request_trust(),
        SettingsEffect::OpenAccessibility => open_accessibility_pane(),
        SettingsEffect::CloseWindow => {
            let closed = with_state(weak, |s| s.settings.take()).flatten();
            if let Some(w) = closed {
                w.window.close();
                let any_wants_key =
                    with_state(weak, |s| s.panels.iter().any(|host| host.state.wants_key()))
                        .unwrap_or(false);
                if keyboard_mode::give_back_after_settings(any_wants_key, mac_app::is_active())
                    && !w.previous_app.as_ref().is_some_and(|p| p.activate())
                {
                    mac_app::deactivate();
                }
            }
            schedule_key_sync(weak);
        }
    }
}

/// `open` runs on its own thread: it is waited for, and the main thread must not.
fn open_accessibility_pane() {
    spawn_named("claude-sessions.open", || {
        let status = std::process::Command::new("/usr/bin/open")
            .arg(ACCESSIBILITY_PANE)
            .status();
        if let Err(e) = status {
            eprintln!("open Accessibility settings: {e}");
        }
    });
}

/// The hotkey choices as a popup at the pointer; the pick is applied on a later turn. No state is borrowed while it runs.
fn popup_hotkey_menu(weak: &WeakState, which: Which) {
    let Some((view, frame, built)) = with_state(weak, |s| {
        let w = s.settings.as_ref()?;
        Some((
            w.window.view(),
            w.window.frame(),
            menu::hotkey_menu(which, &s.hotkeys),
        ))
    })
    .flatten() else {
        return;
    };
    let pointer = mouse::pointer();
    let at = claude_sessions_core::scene::Point {
        x: pointer.x - frame.x,
        y: frame.y + frame.h - pointer.y,
    };
    popup_commands(&view, built, at, weak, |weak, command| {
        if let Command::Hotkey(which, choice) = command {
            apply_hotkey(weak, which, choice);
        }
    });
}

/// The typed token (checked) of `service`, or `None` when the field is empty; `Err` is the notice to show.
fn typed_pair(
    weak: &WeakState,
    service: Service,
    email: &str,
) -> Result<Option<(String, String)>, String> {
    let token = with_state(weak, |s| {
        s.settings
            .as_ref()
            .and_then(|w| w.tokens.get(&service).cloned())
    })
    .flatten();
    match token {
        Some(token) => connect::precheck(email, &token).map(Some),
        None => Ok(None),
    }
}

fn settings_done(weak: &WeakState, service: Service, job: Job, result: Result<String, String>) {
    with_state(weak, |s| s.settings_done(service, job, result));
}

/// Records that `service` has a job running (kept when the Settings window closes) and returns the poster for its result.
fn job_poster(weak: &WeakState, service: Service, job: Job) -> Option<Poster> {
    with_state(weak, |s| {
        s.jobs.insert(service, job);
        s.poster.clone()
    })
}

/// `Kiểm tra`: the typed pair, else the saved one, is tried off the main thread; nothing is written.
fn run_check(weak: &WeakState, service: Service, email: &str, site: Option<String>) {
    let typed = match typed_pair(weak, service, email) {
        Ok(typed) => typed,
        Err(text) => return settings_done(weak, service, Job::Check, Err(text)),
    };
    let Some(poster) = job_poster(weak, service, Job::Check) else {
        return;
    };
    let started = spawn_named("claude-sessions.settings-check", move || {
        let result = connect::check(
            service,
            typed,
            site.as_deref(),
            credentials::read,
            connect::validate,
        );
        poster(Completion::Checked { service, result });
    });
    if !started {
        with_state(weak, |s| s.jobs.remove(&service));
        settings_done(
            weak,
            service,
            Job::Check,
            Err("✗ Không chạy được kiểm tra".into()),
        );
    }
}

/// `Lưu`: checks the typed pair off the main thread, then writes the Keychain; `Completion::Connected` follows.
fn run_save(weak: &WeakState, service: Service, email: &str, site: Option<String>) {
    let (account, token) = match typed_pair(weak, service, email) {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return settings_done(weak, service, Job::Save, Err(NEED_TOKEN.into()));
        }
        Err(text) => return settings_done(weak, service, Job::Save, Err(text)),
    };
    let Some(poster) = job_poster(weak, service, Job::Save) else {
        return;
    };
    let started = spawn_named("claude-sessions.connect", move || {
        let failure = connect::store_credentials(
            service,
            &account,
            &token,
            || connect::validate(service, &account, &token, site.as_deref()),
            credentials::write,
        );
        poster(Completion::Connected {
            service,
            account,
            failure,
        });
    });
    if !started {
        with_state(weak, |s| s.jobs.remove(&service));
        settings_done(
            weak,
            service,
            Job::Save,
            Err("✗ Không lưu được vào Keychain".into()),
        );
    }
}

/// A click on a hit: an action goes through `Store::apply`, a panel change is applied here.
fn on_click(weak: &WeakState, key: &str, id: HitId) {
    let target = with_state(weak, |s| {
        s.panels
            .iter()
            .find(|p| p.key == key)?
            .targets
            .get(id)
            .cloned()
    })
    .flatten();
    if let Some(target) = target {
        click_target(weak, key, &target);
    }
}

/// What clicking `target` (or pressing Enter in its field) does.
fn click_target(weak: &WeakState, key: &str, target: &Target) {
    let run = with_state(weak, |s| {
        let now = s.now();
        let pr_prompt = s.pr_prompt.clone();
        let host = s.panels.iter_mut().find(|p| p.key == key)?;
        let click = target.click(&ClickEnv {
            snap: &host.snapshot,
            panel: &host.state,
            now,
            text: fields::text_for(target, &s.store.drafts),
            pr_prompt: &pr_prompt,
        });
        match click {
            Click::Stale => {
                beep();
                None
            }
            Click::Panel(change) => {
                let snap = host.snapshot.clone();
                change.apply(&mut host.state, &snap, now);
                s.render("click");
                None
            }
            Click::Action(a) => match s.store.apply(&a, now) {
                Effect::Run(a) => {
                    disarm(&a, &mut host.state);
                    s.render("click");
                    Some(a)
                }
                Effect::Beep => {
                    beep();
                    None
                }
                Effect::Nothing => None,
            },
        }
    })
    .flatten();
    schedule_key_sync(weak);
    if let Some(action) = run {
        let weak = weak.clone();
        main_queue::async_main(move || {
            with_state(&weak, |s| s.run_action(&action));
        });
    }
}

impl AppState {
    /// Refreshes the store, plays the chime of a new transition (unless muted) and drops editors that lost their session.
    /// While cmux is frontmost the sessions whose pane is focused are left out after an off-thread cmux check.
    fn refresh_and_chime(&mut self, now: SystemTime) {
        self.store.refresh(now);
        let (transitions, pr_chime) = (self.store.transitions.clone(), self.store.pr_chime);
        if transitions.is_empty() || !cmux_frontmost() {
            self.alert(&transitions, pr_chime, &HashSet::new(), now);
        } else {
            self.start_alert_check(transitions, pr_chime);
        }
        let store = &self.store;
        for host in &mut self.panels {
            if host
                .state
                .editing
                .as_ref()
                .is_some_and(|e| !store.allows(e))
            {
                host.state.editing = None;
            }
        }
    }

    fn alert(
        &mut self,
        transitions: &HashMap<String, claude_sessions_core::pull_requests::Chime>,
        pr_chime: Option<claude_sessions_core::pull_requests::Chime>,
        silent: &HashSet<String>,
        now: SystemTime,
    ) {
        let chime = self.store.apply_alert(transitions, pr_chime, silent, now);
        actions::play_chime(
            chime,
            self.store.muted,
            &mut RealRunner::new(self.poster.clone()),
        );
    }

    /// Looks the transitions' surfaces up and asks cmux for the focused one, on a worker thread; `Completion::Alert` follows.
    fn start_alert_check(
        &mut self,
        transitions: HashMap<String, claude_sessions_core::pull_requests::Chime>,
        pr_chime: Option<claude_sessions_core::pull_requests::Chime>,
    ) {
        let targets: Vec<(String, Option<i32>)> = transitions
            .keys()
            .filter(|id| !self.store.surfaces.contains_key(*id))
            .map(|id| (id.clone(), self.store.pid_of(id)))
            .collect();
        let known = transitions
            .keys()
            .any(|id| self.store.surfaces.contains_key(id));
        let poster = self.poster.clone();
        spawn_cmux(move || {
            let (located, focused) = query_cmux(&targets, known);
            poster(Completion::Alert {
                transitions,
                pr_chime,
                located,
                focused,
            });
        });
    }

    /// Every 2 s (Swift `checkFocusedPane`): clears the marks of the session whose pane cmux shows.
    fn check_focused_pane(&mut self) {
        // With no mark there is nothing to clear: skip the frontmost-app query.
        let frontmost = !self.store.unseen.is_empty() && cmux_frontmost();
        match focus::plan(&self.store, frontmost, &self.looking_up) {
            focus::FocusPlan::Clear => {
                self.focus_gen += 1;
                self.store.note_focused(None);
            }
            focus::FocusPlan::Check {
                lookups,
                known_surface,
            } => {
                if self.checking_focus {
                    return;
                }
                self.checking_focus = true;
                self.looking_up
                    .extend(lookups.iter().map(|(id, _)| id.clone()));
                let (generation, poster) = (self.focus_gen, self.poster.clone());
                spawn_cmux(move || {
                    let (located, focused) = query_cmux(&lookups, known_surface);
                    poster(Completion::Focus {
                        generation,
                        located,
                        focused,
                    });
                });
            }
        }
    }

    /// The effect of an action the store already claimed (its send button is `Sending`).
    fn run_action(&mut self, action: &Action) {
        let now = self.now();
        // A cached surface is typed into at once: validate against a fresh store, as Swift's `handle` does.
        if self.fixture.is_none() && actions::sends_keys(action) {
            self.refresh_and_chime(now);
        }
        let mut runner = RealRunner::new(self.poster.clone());
        let close = actions::run(action, &mut self.store, &mut runner, now);
        self.close_editor(close);
        self.render("action");
    }

    /// A result that arrived from a worker or an AppleScript turn.
    fn on_completion(&mut self, completion: Completion) {
        let now = self.now();
        // Validate against a fresh store right before the first keystroke, as Swift does.
        if matches!(&completion, Completion::Surface(p, _) if p.key.is_some() && actions::sends_keys(&p.action))
        {
            self.refresh_and_chime(now);
        }
        match completion {
            Completion::OpenSettings(service) => return self.start_connect(service),
            Completion::Checked { service, result } => {
                self.jobs.remove(&service);
                return self.settings_done(service, Job::Check, result);
            }
            Completion::Connected {
                service,
                account,
                failure,
            } => return self.connected(service, account, failure),
            Completion::Focus {
                generation,
                located,
                focused,
            } => {
                for l in &located {
                    self.looking_up.remove(&l.id);
                }
                self.checking_focus = false;
                focus::apply_located(&mut self.store, &located);
                if generation == self.focus_gen {
                    self.store.note_focused(focused.as_deref());
                }
                return;
            }
            Completion::NextWaiting {
                order,
                at,
                located,
                found,
            } => {
                focus::apply_located(&mut self.store, &located);
                // `apply_located` cached the surface a lookup found, unless the session's process changed meanwhile; a
                // surface that was cached already is still there. Caching it here again would skip that check.
                let Some((id, _)) = found else {
                    return beep();
                };
                self.hotkeys.last_next = Some(claude_sessions_core::hotkeys::Cycle {
                    order,
                    id: id.clone(),
                    at,
                });
                match self.store.apply(&Action::Jump(id), now) {
                    Effect::Run(a) => self.run_action(&a),
                    Effect::Beep => beep(),
                    Effect::Nothing => {}
                }
                return;
            }
            Completion::Alert {
                transitions,
                pr_chime,
                located,
                focused,
            } => {
                focus::apply_located(&mut self.store, &located);
                let silent =
                    focus::silent_ids(transitions.keys(), &self.store.surfaces, focused.as_deref());
                self.alert(&transitions, pr_chime, &silent, now);
                return;
            }
            other => {
                if let (Completion::Killed(..), Some(scan)) = (&other, &mut self.procscan) {
                    scan.rescan = true;
                }
                let mut runner = RealRunner::new(self.poster.clone());
                actions::complete(other, &mut self.store, &mut runner, now);
            }
        }
        self.render("action");
    }

    /// Opens the Settings window with the service's Email field focused, on a later turn (this runs inside a borrow).
    fn start_connect(&mut self, service: Service) {
        let Some(screen) = self.panels.first().map(|p| p.screen) else {
            return beep();
        };
        if let Some(weak) = APP.with(|a| a.borrow().clone()) {
            main_queue::run_loop_later(move || open_settings(&weak, Some(service), screen));
        }
    }

    /// The Settings window's scene, built from the model and the store; the window is resized to it, keeping its top edge.
    fn render_settings(&mut self) {
        let Some(w) = self.settings.as_mut() else {
            return;
        };
        let now = SystemTime::now();
        let built = crate::views::settings::build(&SettingsView {
            model: &w.model,
            store: &self.store,
            hotkeys: &self.hotkeys,
            measure: &CoreTextMeasure,
            clock: &|t| clock_text(unix_secs(t)),
            now,
            max_h: w.max_h,
        });
        w.rendered_key = external_key(&self.store, &w.model, &self.hotkeys.failed, now);
        let f = w.window.frame();
        let size = built.scene.size;
        if (f.w, f.h) != (size.w, size.h) {
            w.window
                .set_frame(Rect::new(f.x, f.y + f.h - size.h, size.w, size.h));
        }
        w.window.set_scene(&built.scene);
        w.targets = built.targets;
    }

    /// A check or save job of `service` ended: the model takes the result and the window shows it.
    fn settings_done(&mut self, service: Service, job: Job, result: Result<String, String>) {
        if let Some(w) = self.settings.as_mut() {
            w.model.done(service, job, result);
        }
        self.render_settings();
    }

    /// Saves the settings that changed.
    fn persist_settings(&mut self) {
        settings::persist_store(&self.kv, &mut self.saved, &self.store, &self.pr_prompt);
    }

    /// The check and Keychain write finished: the Settings window shows the result, a success restarts the monitors.
    fn connected(&mut self, service: Service, account: String, failure: Option<String>) {
        self.jobs.remove(&service);
        if failure.is_some() && self.settings.is_none() {
            // The window that started the save is gone: nothing else says it failed.
            return beep();
        }
        let result = match &failure {
            Some(text) => Err(text.clone()),
            None => Ok(account.clone()),
        };
        self.settings_done(service, Job::Save, result);
        if failure.is_some() {
            return;
        }
        if let Some(w) = self.settings.as_mut() {
            w.tokens.remove(&service);
        }
        self.store.accounts.insert(service, account);
        // A service with a client re-reads the Keychain off the main thread; one without gets its monitor from the next read.
        let existing: Option<Arc<dyn CredentialReloading>> = match service {
            Service::Bitbucket => self
                .bitbucket_client
                .clone()
                .map(|c| c as Arc<dyn CredentialReloading>),
            Service::Jira => self
                .jira_client
                .clone()
                .map(|c| c as Arc<dyn CredentialReloading>),
        };
        match existing {
            Some(client) => {
                spawn_named("claude-sessions.reload", move || client.reload());
            }
            None => self.credentials = Some(read_credentials()),
        }
        self.render_settings();
    }

    fn close_editor(&mut self, session: Option<String>) {
        let Some(id) = session else { return };
        for host in &mut self.panels {
            if host.state.editing.as_ref().is_some_and(|e| e.id == id) {
                host.state.editing = None;
            }
        }
    }
}

thread_local! {
    static APP: RefCell<Option<WeakState>> = const { RefCell::new(None) };
}

/// Applies the completions that are waiting; runs on the main queue after a `Poster` call.
fn drain_completions() {
    let Some(weak) = APP.with(|a| a.borrow().clone()) else {
        return;
    };
    while let Some(Some(completion)) = with_state(&weak, |s| s.completions.try_recv().ok()) {
        with_state(&weak, |s| s.on_completion(completion));
    }
}

/// The watched Chrome made a sheet or a window; runs on the main queue.
fn chrome_sheet() {
    if let Some(weak) = APP.with(|a| a.borrow().clone()) {
        with_state(&weak, AppState::on_chrome_sheet);
    }
}

/// Makes each panel's key status and key monitor match its state, on a later main-queue turn: a panel that wants keys takes
/// them; one that stopped wanting them hands them back with `orderOut` + `orderFrontRegardless` (Swift `main.swift:77-108`).
fn schedule_key_sync(weak: &WeakState) {
    let weak = weak.clone();
    main_queue::async_main(move || {
        enum Step {
            Take,
            HandBack,
        }
        let steps: Vec<(WidgetPanelHandle, Step)> = with_state(&weak, |s| {
            let hidden = s.hidden();
            // A dialog keeps key until it ends; the next sync after it takes the key.
            let modal = mac_app::modal_open();
            // The Settings window keeps the keyboard while it is open.
            let settings_open = s.settings.as_ref().is_some_and(|w| w.window.is_visible());
            let mut steps = Vec::new();
            for host in &mut s.panels {
                if host.state.keyboard && host.key_monitor.is_none() {
                    host.key_monitor = make_key_monitor(&weak, &host.key);
                } else if !host.state.keyboard {
                    host.key_monitor = None;
                }
                if host.state.wants_key() {
                    if !hidden && !modal && !settings_open && !host.window.is_key() {
                        steps.push((host.window.clone(), Step::Take));
                    }
                } else if host
                    .state
                    .should_hand_back_key(host.window.is_key(), hidden)
                {
                    steps.push((host.window.clone(), Step::HandBack));
                }
            }
            steps
        })
        .unwrap_or_default();
        for (window, step) in steps {
            match step {
                Step::Take => keys::enter_keyboard(&window),
                Step::HandBack => keys::hand_back(&window),
            }
        }
    });
}

/// The local key monitor of a panel in keyboard mode. It answers synchronously from the panel's snapshot; an action it
/// produces is applied on a later turn.
fn make_key_monitor(weak: &WeakState, key: &str) -> Option<KeyMonitor> {
    let (weak, key) = (weak.clone(), key.to_string());
    KeyMonitor::new(move |info: &KeyInfo| {
        let mut open_on = None;
        let outcome = with_state(&weak, |s| {
            let host = s.panels.iter_mut().find(|p| p.key == key)?;
            if !host.window.is_key() {
                return None;
            }
            // ⌘, opens the Settings window.
            if info.chars == "," && keyboard_mode::command_only(info.flags) {
                open_on = Some(host.screen);
                return Some(KeyOutcome::Consumed(None));
            }
            let outcome = keyboard_mode::handle(
                info.key_code,
                &info.chars,
                info.flags,
                &host.snapshot,
                &mut host.state,
            );
            if matches!(outcome, KeyOutcome::Consumed(_)) {
                s.render("key");
            }
            Some(outcome)
        })
        .flatten();
        if let Some(screen) = open_on {
            let weak = weak.clone();
            main_queue::async_main(move || open_settings(&weak, None, screen));
            return true;
        }
        match outcome {
            None | Some(KeyOutcome::PassThrough) => false,
            Some(KeyOutcome::Beep) => {
                beep();
                true
            }
            Some(KeyOutcome::Consumed(action)) => {
                let weak = weak.clone();
                main_queue::async_main(move || {
                    if let Some(a) = action {
                        apply_action(&weak, &a);
                    }
                    schedule_key_sync(&weak);
                });
                true
            }
        }
    })
}

/// `Store::apply` then the effect, as a click does.
fn apply_action(weak: &WeakState, action: &Action) {
    with_state(weak, |s| match s.store.apply(action, s.now()) {
        Effect::Run(a) => s.run_action(&a),
        Effect::Beep => beep(),
        Effect::Nothing => s.render("action"),
    });
}

/// The panel lost key status: editing and keyboard mode end, as Swift's `didResignKey` sink does.
fn on_resign_key(weak: &WeakState, key: &str) {
    with_state(weak, |s| {
        if let Some(host) = s.panels.iter_mut().find(|p| p.key == key) {
            host.state.editing = None;
            host.state.keyboard = false;
        }
        s.track_mouse();
        s.render("resign");
    });
    schedule_key_sync(weak);
}

/// `⌃⌥Space`: closes an open card; otherwise opens and pins the one on the screen with the mouse and takes the keyboard.
fn toggle_open(weak: &WeakState) {
    let ok = with_state(weak, |s| {
        if s.hidden() {
            return true;
        }
        let open: Vec<usize> = (0..s.panels.len())
            .filter(|&i| s.panels[i].state.pinned_open || s.panels[i].state.hovering)
            .collect();
        let states: Vec<&PanelState> = open.iter().map(|&i| &s.panels[i].state).collect();
        match PanelState::hotkey_toggle(&states) {
            HotkeyToggle::Close => {
                for host in &mut s.panels {
                    host.state.close();
                }
            }
            HotkeyToggle::Keyboard => s.panels[open[0]].state.pin_with_keyboard(),
            HotkeyToggle::Open => {
                let at = mouse::pointer();
                let i = s
                    .panels
                    .iter()
                    .position(|p| p.screen.contains(at))
                    .or((!s.panels.is_empty()).then_some(0));
                let Some(i) = i else { return false };
                s.panels[i].state.pin_with_keyboard();
            }
        }
        s.render("hotkey");
        s.track_mouse();
        true
    })
    .unwrap_or(true);
    if !ok {
        beep();
    }
    schedule_key_sync(weak);
}

/// `⌃⌥→`: the session that has waited longest; presses within 5 s move on. Sessions outside cmux are skipped: their surfaces
/// are looked up off the main thread and the first session in cmux wins (Swift `jumpToNextWaiting`).
fn jump_to_next_waiting(weak: &WeakState) {
    let walk = with_state(weak, |s| {
        let now = s.now();
        let store = &s.store;
        let (order, first) = advance(
            s.hotkeys.last_next.as_ref(),
            &store.waiting_order(),
            |id| store.pid_of(id).is_some(),
            now,
        )?;
        let start = order.iter().position(|id| *id == first)?;
        let candidates: Vec<focus::Candidate> = (0..order.len())
            .map(|k| &order[(start + k) % order.len()])
            .filter(|id| store.pid_of(id).is_some())
            .map(|id| focus::Candidate {
                id: id.clone(),
                pid: store.pid_of(id),
                surface: store.surfaces.get(id).cloned(),
                missed: store.surface_misses.contains(id),
            })
            .collect();
        s.hotkeys.last_next = Some(claude_sessions_core::hotkeys::Cycle {
            order: order.clone(),
            id: first,
            at: now,
        });
        Some((order, candidates, now, s.poster.clone()))
    })
    .flatten();
    let Some((order, candidates, at, poster)) = walk else {
        return beep();
    };
    spawn_cmux(move || {
        let cli = workspace::cmux_cli_path();
        let (located, found) = focus::first_surface(&candidates, |id| {
            cli.as_deref().and_then(|c| cmux::surface(c, id))
        });
        poster(Completion::NextWaiting {
            order,
            at,
            located,
            found,
        });
    });
}

/// Registers both hotkeys with the saved choices.
fn register_hotkeys(weak: &WeakState) {
    with_state(weak, |s| {
        for which in [Which::Open, Which::Next] {
            s.hotkeys.register(which, hotkey_handler(weak, which));
        }
        for name in &s.hotkeys.failed {
            eprintln!("hotkey {name} is used by another app");
        }
    });
}

/// Whether the context menu is tracking (any panel holds `menu_open`); a borrowed state counts as not open.
fn menu_open(weak: &WeakState) -> bool {
    weak.upgrade()
        .and_then(|shared| {
            shared
                .try_borrow()
                .ok()
                .map(|s| s.panels.iter().any(|h| h.state.menu_open))
        })
        .unwrap_or(false)
}

/// The hotkey callback: runs its action on a later main-queue turn. While a dialog or the context menu is open it only beeps: the action
/// would take key from the dialog (`toggle_open`) or activate cmux under it (`jump_to_next_waiting`).
fn hotkey_handler(weak: &WeakState, which: Which) -> impl Fn() + 'static {
    let weak = weak.clone();
    move || {
        if mac_app::modal_open() || menu_open(&weak) {
            return beep();
        }
        let weak = weak.clone();
        main_queue::async_main(move || {
            // A dialog may have opened since the hotkey fired.
            if mac_app::modal_open() || menu_open(&weak) {
                return beep();
            }
            match which {
                Which::Open => toggle_open(&weak),
                Which::Next => jump_to_next_waiting(&weak),
            }
        });
    }
}

struct Running {
    _shared: Shared,
    _observers: (
        Option<NotificationObserver>,
        Option<MouseMonitors>,
        Option<Ticker>,
    ),
}

fn start() -> Running {
    mac_app::set_accessory_policy();
    mac_menu::install_main_menu();
    let fixture = load_fixture();
    let fixture_free = fixture.is_none();
    let root = std::env::var_os("CLAUDE_SESSIONS_ROOT").map(PathBuf::from);
    let live = fixture.is_none() && root.is_none();
    let auto_approve = fixture_free.then(|| AutoApprovePaths::under(&claude_dir(root.as_deref())));
    let kv = UserDefaultsStore::new(None).expect("UserDefaults on the main thread");
    let mut store = match &fixture {
        Some(_) => make_store(Some(std::env::temp_dir().join("claude-sessions-no-root"))),
        None => make_store(root),
    };
    let saved = settings::load(&kv, &mut store);
    if live {
        let socket = home().join(".local/state/cmux/last-socket-path");
        if let Some(transport) = UnixFeedTransport::new(&socket) {
            store.feed_monitor = Some(FeedMonitor::new(Arc::new(transport)));
        }
    }
    let hotkeys = Hotkeys::load(&kv);
    if live {
        claude_sessions_macos::login_item::ensure_registered();
    }
    let procscan = fixture_free.then(start_procscan).flatten();
    if fixture_free && procscan.is_none() {
        // No scanner: an empty table lets the store prune and the widget hide.
        store.set_procs(ProcTable::default());
    }
    let agents = fixture_free.then(start_agents_fetch).flatten();
    let (tx, completions) = channel();
    let poster: Poster = Arc::new(move |c| {
        if tx.send(c).is_ok() {
            main_queue::wake_main(drain_completions);
        }
    });
    let shared: Shared = Rc::new(RefCell::new(AppState {
        store,
        panels: Vec::new(),
        hotkeys,
        off_space_ticks: HashMap::new(),
        fixture,
        pr_prompt: saved.pr_prompt.clone(),
        saved,
        credentials: live.then(read_credentials),
        live,
        auto_approve,
        bitbucket_client: None,
        jira_client: None,
        kv,
        completions,
        poster,
        settings: None,
        jobs: HashMap::new(),
        looking_up: HashSet::new(),
        checking_focus: false,
        focus_gen: 0,
        ticks: 0,
        procscan,
        agents,
        chrome_may_press: live && chrome_worker::may_press(),
        chrome: None,
        chrome_front: Default::default(),
        chromes: Default::default(),
        chrome_due: None,
    }));
    let weak = Rc::downgrade(&shared);
    APP.with(|a| *a.borrow_mut() = Some(weak.clone()));
    {
        let state = shared.borrow();
        let screens = screens::keyed_screens().unwrap_or_default();
        placement::migrate_legacy(&state.kv, &screens);
    }
    sync_panels(&weak);

    let screens_observer = screens::observe_changes({
        let weak = weak.clone();
        move || {
            sync_panels(&weak);
            // NSScreen.screens can be stale while the notification fires.
            let weak = weak.clone();
            main_queue::after(0.5, move || sync_panels(&weak));
        }
    });
    let monitors = mouse::observe_moves({
        let weak = weak.clone();
        move || {
            with_state(&weak, AppState::track_mouse);
        }
    });
    register_hotkeys(&weak);
    let ticker = main_queue::every(1.0, {
        let weak = weak.clone();
        move || {
            if with_state(&weak, |s| s.on_tick()) == Some(true) {
                sync_panels(&weak);
            }
        }
    });
    // The first refresh does not wait for the first tick.
    if with_state(&weak, |s| s.on_tick()) == Some(true) {
        sync_panels(&weak);
    }
    Running {
        _shared: shared,
        _observers: (screens_observer, monitors, ticker),
    }
}

pub fn run() {
    let _running = start();
    mac_app::run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_apply_runs_when_free_and_refuses_when_borrowed() {
        let shared = Rc::new(RefCell::new(0));
        let weak = Rc::downgrade(&shared);
        let add = |n: &mut i32| *n += 1;
        let guard = shared.borrow_mut();
        assert!(!try_apply(&weak, &add));
        drop(guard);
        assert_eq!(*shared.borrow(), 0);
        assert!(try_apply(&weak, &add));
        assert_eq!(*shared.borrow(), 1);
    }

    fn scan_pair() -> (ProcScan, Receiver<ScanJob>, Sender<Scanned>) {
        let (jobs, job_rx) = channel();
        let (table_tx, tables) = channel();
        let scan = ProcScan {
            jobs,
            tables,
            mcps: Vec::new(),
            shims: Vec::new(),
            in_flight: false,
            rescan: false,
        };
        (scan, job_rx, table_tx)
    }

    fn empty_store(dir: &std::path::Path) -> Store {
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
    fn step_scan_sends_one_job_when_due_and_reports_a_dead_scanner() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = empty_store(dir.path());
        let (mut scan, job_rx, table_tx) = scan_pair();
        assert!(step_scan(&mut scan, &mut store, 0));
        assert!(job_rx.try_recv().is_ok());
        assert!(scan.in_flight);
        assert!(step_scan(&mut scan, &mut store, 5));
        assert!(job_rx.try_recv().is_err(), "one job at a time");
        table_tx
            .send((ProcTable::default(), Vec::new(), vec![7]))
            .unwrap();
        assert!(step_scan(&mut scan, &mut store, 6), "a table came back");
        assert_eq!(scan.shims, [7]);
        assert!(!scan.in_flight);
        drop(job_rx);
        assert!(
            !step_scan(&mut scan, &mut store, 10),
            "the job channel is dead"
        );
        let (mut scan, _job_rx, table_tx) = scan_pair();
        drop(table_tx);
        assert!(
            !step_scan(&mut scan, &mut store, 1),
            "the reply channel is dead"
        );
    }

    fn agents_pair() -> (AgentsFetch, Receiver<AgentsSent>, Sender<AgentsResult>) {
        let (jobs, job_rx) = channel();
        let (result_tx, results) = channel();
        let fetch = AgentsFetch {
            jobs,
            results,
            in_flight: false,
        };
        (fetch, job_rx, result_tx)
    }

    /// Session files of this very process (so they are live), each an interactive terminal session.
    fn store_with_sessions(dir: &std::path::Path, ids: &[&str]) -> Store {
        std::fs::create_dir_all(dir.join("sessions")).unwrap();
        for id in ids {
            let o = serde_json::json!({"pid": std::process::id(), "sessionId": id, "name": id,
                "kind": "interactive", "entrypoint": "cli", "status": "idle"});
            std::fs::write(dir.join(format!("sessions/{id}.json")), o.to_string()).unwrap();
        }
        let mut store = empty_store(dir);
        store.refresh(SystemTime::now());
        store
    }

    #[test]
    fn step_scan_job_holds_the_live_pids_and_every_claude() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store_with_sessions(dir.path(), &["s"]);
        let (mut scan, job_rx, _table_tx) = scan_pair();
        assert!(step_scan(&mut scan, &mut store, 0));
        let (live, claudes) = job_rx.try_recv().unwrap();
        assert_eq!(live, store.live_pids());
        assert_eq!(claudes, store.claudes());
        assert!(!claudes.is_empty());
    }

    fn entry(id: &str) -> AgentEntry {
        AgentEntry {
            session_id: id.into(),
            kind: "interactive".into(),
            pid: 1,
        }
    }

    #[test]
    fn step_agents_sends_a_job_only_when_due() {
        let dir = tempfile::tempdir().unwrap();
        let mut empty = empty_store(dir.path());
        let (mut fetch, job_rx, result_tx) = agents_pair();
        assert!(step_agents(&mut fetch, &mut empty));
        assert!(job_rx.try_recv().is_err(), "not due without session files");
        assert!(!fetch.in_flight);

        let dir = tempfile::tempdir().unwrap();
        let mut store = store_with_sessions(dir.path(), &["s"]);
        assert!(step_agents(&mut fetch, &mut store));
        let sent = job_rx.try_recv().unwrap();
        assert!(fetch.in_flight);
        assert!(step_agents(&mut fetch, &mut store));
        assert!(job_rx.try_recv().is_err(), "one job at a time");
        result_tx.send((Some(Vec::new()), sent)).unwrap();
        assert!(step_agents(&mut fetch, &mut store));
        assert!(!fetch.in_flight);
        assert!(job_rx.try_recv().is_err(), "just fetched, not due again");
        drop(job_rx);
        let (mut fetch, job_rx, _result_tx) = agents_pair();
        drop(job_rx);
        assert!(!step_agents(
            &mut fetch,
            &mut store_with_sessions(dir.path(), &["s"])
        ));
    }

    #[test]
    fn agents_fetch_keeps_last_good_list() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store_with_sessions(dir.path(), &["a", "b"]);
        let (mut fetch, _job_rx, result_tx) = agents_pair();
        let sent = store.agents_sent(SystemTime::now());
        result_tx
            .send((Some(vec![entry("a")]), sent.clone()))
            .unwrap();
        result_tx.send((None, sent)).unwrap();
        assert!(step_agents(&mut fetch, &mut store));
        assert!(fetch.results.try_recv().is_err(), "both results drained");
        store.refresh(SystemTime::now());
        let ids: Vec<String> = store
            .snapshot()
            .sessions
            .iter()
            .map(|s| s.id.clone())
            .collect();
        assert_eq!(ids, ["a"], "b stays hidden after the failed fetch");
    }

    #[test]
    fn try_apply_needs_no_retry_for_a_dropped_state() {
        let weak = Rc::downgrade(&Rc::new(RefCell::new(0)));
        assert!(try_apply(&weak, &|n: &mut i32| *n += 1));
    }
}
