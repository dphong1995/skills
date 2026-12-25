//! All session state: reads the session files and transcripts, orders the rows, keeps the NEW marks, send states and the
//! closed list, and hands out a `Snapshot`. Time is a parameter of `refresh`; nothing here reads the clock but `Store::new`.

mod links;
mod model;
mod reads;
mod refresh;
mod sends;

use self::links::{ButtonEntry, buttons, help, menu};
pub use self::links::{PR_LIST_MAX, display_status, link_text, pr_item, pr_tone};
pub use self::model::*;
use crate::agents::{AgentEntry, AgentKey, AgentsSent};
use crate::auto_approve::AutoApprove;
use crate::chrome_allow::{LastKind, LastPress, Outcome};
use crate::closed_sessions::{ClosedSession, ClosedSessions, ClosedStore};
use crate::credentials::{ConnectionState, Service};
use crate::feed::{self, BlockState, FeedMonitor, FeedQuestion};
use crate::file_stamp::FileStamp;
use crate::git_branch::GitBranchReader;
use crate::jira::{self, JiraIssue};
use crate::jira_monitor::{JiraMonitor, JiraTarget};
use crate::panel_state::{EditKind, Editing};
use crate::pr_monitor::{PRMonitor, PRTarget};
use crate::procs::{ProcTable, SessionProcs};
use crate::pull_requests::{self, PRRef, PRStatus};
use crate::quota::QuotaReader;
use crate::tasks::{self, Todo};
use crate::time::{add_secs, secs_since};
use crate::transcript::{self, MainTurn, PendingState};
use crate::transcript_scanner::{ScanResult, ScanTarget, TranscriptScanner};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use unicode_segmentation::UnicodeSegmentation;

/// A session that left the list is closed once its process is gone, for at most this long.
const DEPARTED_WINDOW: f64 = 10.0;
const SEND_TIMEOUT: f64 = 15.0;
const HIDE_AFTER: f64 = 30.0;
const PEEK_FOR: f64 = 5.0;
const AGENTS_REFRESH: f64 = 30.0;
const AGENTS_MIN_GAP: f64 = 2.0;
const PR_STALE_AFTER: f64 = 300.0;
const TAIL_BYTES: u64 = 262_144;

/// Reads the branch of a cwd.
pub type BranchFn = Box<dyn FnMut(&str) -> Option<String>>;

pub struct Paths {
    pub sessions: PathBuf,
    pub projects: PathBuf,
    pub tasks: PathBuf,
}

/// What `Store::new` takes besides the paths; `Default` is the app's setup without monitors.
pub struct StoreOptions {
    pub start_hidden: bool,
    pub prs: Option<PRMonitor>,
    pub jira: Option<JiraMonitor>,
    pub feed: Option<FeedMonitor>,
    pub quota: Option<QuotaReader>,
    pub scanner: TranscriptScanner,
    /// Reads the branch of a cwd; `None` uses a `GitBranchReader` on `.git/HEAD`.
    pub branch: Option<BranchFn>,
    pub closed_store: Option<ClosedStore>,
    /// Whether a pid is a live process; `None` uses `kill(pid, 0)` (a zombie counts as alive: the app injects the finer check).
    pub is_running: Option<Box<dyn Fn(i32) -> bool>>,
}

impl Default for StoreOptions {
    fn default() -> Self {
        StoreOptions {
            start_hidden: false,
            prs: None,
            jira: None,
            feed: None,
            quota: None,
            scanner: TranscriptScanner::new(true),
            branch: None,
            closed_store: None,
            is_running: None,
        }
    }
}

/// What the app still has to do after `Store::apply`.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Nothing,
    /// A send to the same session is in flight: the caller beeps.
    Beep,
    /// The state is claimed; the app runs the action.
    Run(Action),
}

enum Branches {
    Git(GitBranchReader),
    Custom(BranchFn),
}

#[derive(Default)]
struct Cached {
    since: Option<SystemTime>,
    size: i64,
    reply: Option<String>,
    ai_title: Option<String>,
    pending: Option<PendingState>,
    prompt: bool,
}

#[derive(Clone, PartialEq)]
struct TaskKey {
    dir: Option<FileStamp>,
    stamps: Vec<Option<FileStamp>>,
}

struct TodoCache {
    key: TaskKey,
    files: Vec<PathBuf>,
    todo: Option<Todo>,
}

struct Head {
    prompt: Option<String>,
    tip: Option<String>,
    size: u64,
}

#[derive(Clone)]
struct Activity {
    offset: u64,
    text: Option<String>,
    turn: Option<MainTurn>,
    agents: Vec<(String, String)>,
}

struct ActivityRead {
    text: Option<String>,
    turn: Option<MainTurn>,
    agents: Vec<String>,
}

struct ParsedFile {
    stamp: FileStamp,
    base: Session,
    spare: bool,
}

#[derive(Clone, PartialEq)]
struct ButtonKey {
    version: u64,
    projects_generation: u64,
}

pub struct Store {
    pub sessions: Vec<Session>,
    /// Orphan background jobs, newest first.
    pub background: Vec<BackgroundRow>,
    /// Session id -> cmux surface UUID, filled by the app. Pruned to live ids and dropped when the session's pid changes.
    pub surfaces: HashMap<String, String>,
    /// Session id -> why it has a NEW mark (key present = marked). In memory only.
    pub unseen: HashMap<String, NewMark>,
    /// Session ids whose cmux surface lookup failed; dropped when the pid changes or the session dies.
    pub surface_misses: HashSet<String>,
    /// Session id -> PRs the user hid in that session. In memory only.
    hidden_prs: HashMap<String, HashSet<PRRef>>,
    /// Session id -> PRs shown as rows or tracked menu lines at the last refresh.
    tracked_prs: HashMap<String, HashSet<PRRef>>,
    /// Tool ids whose long command the user expanded with Xem đủ.
    pub shown_commands: HashSet<String>,
    /// Typed text per `draft_key`: a reply and a deny reason of one session are kept apart.
    pub drafts: HashMap<String, String>,
    /// The OMC usage cache's 5h and weekly quota.
    pub quota: Option<crate::quota::Quota>,
    /// Sessions whose process ended, newest first; saved to the closed store whenever a refresh changes it.
    pub(crate) closed: ClosedSessions,
    pub peek_until: Option<SystemTime>,
    pub muted: bool,
    pub bg_opacity: f64,
    /// The chime of the last refresh's session transitions, per session, and the PR events' chime.
    pub chime: Option<Chime>,
    pub transitions: HashMap<String, Chime>,
    pub pr_chime: Option<Chime>,
    pub pr_monitor: Option<PRMonitor>,
    pub feed_monitor: Option<FeedMonitor>,
    pub jira_monitor: Option<JiraMonitor>,
    /// Session id -> request id of the question the widget answered; dropped once the session stops waiting.
    pub sent: HashMap<String, String>,
    /// Session id -> request id whose send failed; the card falls back to `Trả lời trong cmux`. Dropped like `sent`.
    pub failed: HashMap<String, String>,
    /// Keychain account (email) per service, set by the app.
    pub accounts: HashMap<Service, String>,
    /// Jira project prefix -> host, learned from `/browse/` and `selectedIssue=` links.
    pub jira_projects: HashMap<String, String>,
    /// The Jira site the user typed in the Settings window; wins over the learned one.
    pub jira_site: Option<String>,
    pub pr_last_success: Option<SystemTime>,
    /// The `CLAUDE` group of the Settings window, read from files while the window is open.
    pub auto_approve: AutoApprove,
    /// The saved switch: press `Allow` on Chrome's remote debugging dialog for Claude.
    pub chrome_auto_allow: bool,
    pub chrome_last: Option<LastPress>,
    /// The last run found no Accessibility permission.
    pub chrome_no_permission: bool,
    /// The sessions connected to Chrome after the last run of the `chrome-allow` thread.
    chrome_connected: BTreeSet<String>,
    /// Sessions whose connection is not shown: they began with `/clear` and have not used Chrome, or are not scanned yet.
    chrome_uncounted: HashSet<String>,
    pub empty_since: Option<SystemTime>,
    /// File reads done for the running-tool line, for tests.
    pub activity_reads: usize,
    /// Transcript bytes read by the head, tail and activity reads, for tests.
    pub transcript_bytes_read: usize,
    /// Session `.json` files read and parsed, for tests.
    pub session_parses: usize,
    /// Task directory listings, for tests.
    pub task_listings: usize,

    /// The last scan result and the refresh time it first appeared at.
    procs: ProcTable,
    procs_at: SystemTime,
    /// Whether a scan result has arrived; until then the closed list is not pruned (a leftover's row must survive a restart).
    procs_seen: bool,
    now: SystemTime,
    sends: HashMap<SendKey, (SendState, SystemTime)>,
    issue_icons: HashMap<url::Url, Vec<u8>>,
    connections: HashMap<Service, ConnectionLine>,
    last_focused: Option<String>,
    pids: HashMap<String, i32>,
    /// Live claudes of the last refresh without a tab row (sessionId -> pid): unwatched background jobs and hidden viewers.
    /// Only for `live_pids` (the process table); Chrome ownership uses `claudes`.
    hidden_pids: HashMap<String, i32>,
    /// Every running, non-spare claude of the last refresh (pid -> sessionId), before rows are hidden or deduped.
    claudes: HashMap<i32, String>,
    /// `claude agents --json` as last fetched with the files it was sent for; a failed fetch keeps it.
    agents: Option<(Vec<AgentEntry>, AgentsSent)>,
    /// The parsed, non-spare session files the last refresh saw, and those at the last fetch attempt.
    agent_keys: BTreeSet<AgentKey>,
    agents_tried: Option<AgentsSent>,
    last_status: HashMap<String, String>,
    last_question: HashMap<String, FeedQuestion>,
    announced_question: HashMap<String, String>,
    departed: HashMap<String, (ClosedSession, i32, SystemTime)>,
    dir: PathBuf,
    projects: PathBuf,
    tasks: PathBuf,
    cache: HashMap<String, Cached>,
    button_cache: HashMap<String, (ButtonKey, Vec<ButtonEntry>)>,
    projects_generation: u64,
    urls: HashMap<String, PathBuf>,
    url_tried: HashMap<String, Option<SystemTime>>,
    heads: HashMap<String, Head>,
    todos: HashMap<String, TodoCache>,
    session_json: HashMap<PathBuf, ParsedFile>,
    activities: HashMap<String, Activity>,
    closed_store: Option<ClosedStore>,
    quota_reader: Option<QuotaReader>,
    scanner: TranscriptScanner,
    branches: Branches,
    is_running: Box<dyn Fn(i32) -> bool>,
}

fn default_is_running(pid: i32) -> bool {
    use rustix::io::Errno;
    use rustix::process::{Pid, test_kill_process};
    match Pid::from_raw(pid) {
        Some(p) => match test_kill_process(p) {
            Ok(()) => true,
            Err(e) => e == Errno::PERM,
        },
        None => false,
    }
}

fn is_busy_or_waiting(s: &Session) -> bool {
    s.status == "waiting" || s.status == "busy"
}

impl Store {
    pub fn new(paths: Paths, options: StoreOptions) -> Store {
        let now = SystemTime::now();
        let closed = options
            .closed_store
            .as_ref()
            .map(|c| c.load())
            .unwrap_or_default();
        let branches = match options.branch {
            Some(f) => Branches::Custom(f),
            None => Branches::Git(GitBranchReader::new()),
        };
        Store {
            sessions: Vec::new(),
            background: Vec::new(),
            surfaces: HashMap::new(),
            unseen: HashMap::new(),
            surface_misses: HashSet::new(),
            hidden_prs: HashMap::new(),
            tracked_prs: HashMap::new(),
            shown_commands: HashSet::new(),
            drafts: HashMap::new(),
            quota: None,
            closed,
            peek_until: None,
            muted: false,
            bg_opacity: 0.25,
            chime: None,
            transitions: HashMap::new(),
            pr_chime: None,
            pr_monitor: options.prs,
            feed_monitor: options.feed,
            jira_monitor: options.jira,
            sent: HashMap::new(),
            failed: HashMap::new(),
            accounts: HashMap::new(),
            jira_projects: HashMap::new(),
            jira_site: None,
            pr_last_success: None,
            auto_approve: AutoApprove::default(),
            chrome_auto_allow: false,
            chrome_last: None,
            chrome_no_permission: false,
            chrome_connected: BTreeSet::new(),
            chrome_uncounted: HashSet::new(),
            empty_since: options.start_hidden.then_some(UNIX_EPOCH),
            activity_reads: 0,
            transcript_bytes_read: 0,
            session_parses: 0,
            task_listings: 0,
            now,
            sends: HashMap::new(),
            issue_icons: HashMap::new(),
            connections: HashMap::new(),
            last_focused: None,
            pids: HashMap::new(),
            hidden_pids: HashMap::new(),
            claudes: HashMap::new(),
            agents: None,
            agent_keys: BTreeSet::new(),
            agents_tried: None,
            procs: ProcTable::default(),
            procs_at: UNIX_EPOCH,
            procs_seen: false,
            last_status: HashMap::new(),
            last_question: HashMap::new(),
            announced_question: HashMap::new(),
            departed: HashMap::new(),
            dir: paths.sessions,
            projects: paths.projects,
            tasks: paths.tasks,
            cache: HashMap::new(),
            button_cache: HashMap::new(),
            projects_generation: 0,
            urls: HashMap::new(),
            url_tried: HashMap::new(),
            heads: HashMap::new(),
            todos: HashMap::new(),
            session_json: HashMap::new(),
            activities: HashMap::new(),
            closed_store: options.closed_store,
            quota_reader: options.quota,
            scanner: options.scanner,
            branches,
            is_running: options
                .is_running
                .unwrap_or_else(|| Box::new(default_is_running)),
        }
    }

    pub fn draft_key(id: &str, kind: EditKind) -> String {
        if kind == EditKind::Reply {
            format!("{id}#reply")
        } else {
            id.to_string()
        }
    }

    /// The pid of the live session with this id as of the last refresh.
    pub fn pid_of(&self, id: &str) -> Option<i32> {
        self.pids.get(id).copied()
    }

    /// Sessions with a NEW mark that are still live.
    pub fn new_count(&self) -> usize {
        let live: HashSet<&str> = self.sessions.iter().map(|s| s.id.as_str()).collect();
        self.unseen
            .keys()
            .filter(|k| live.contains(k.as_str()))
            .count()
    }

    /// Hides `pr` in `session` until `show_hidden_prs`; the caller refreshes.
    pub fn hide_pr(&mut self, session: &str, pr: &PRRef) {
        self.hidden_prs
            .entry(session.to_string())
            .or_default()
            .insert(pr.clone());
    }

    /// Brings back every PR hidden in `session`; the caller refreshes.
    pub fn show_hidden_prs(&mut self, session: &str) {
        self.hidden_prs.remove(session);
    }

    pub fn hidden_pr_count(&self, session: &str) -> usize {
        self.hidden_prs.get(session).map_or(0, HashSet::len)
    }

    /// The finished PRs in the session's list, unseen ones included; empty for an unknown session.
    pub fn finished_prs(&self, session: &str) -> Vec<PRRef> {
        let Some(s) = self.sessions.iter().find(|s| s.id == session) else {
            return Vec::new();
        };
        s.prs
            .iter()
            .filter(|p| !p.is_open())
            .map(|p| p.ref_.clone())
            .collect()
    }

    /// True when the monitor tracks `pr` for `session`: it is in the PR list or on a tracked line of the menu.
    pub fn can_hide_pr(&self, session: &str, pr: &PRRef) -> bool {
        self.tracked_prs
            .get(session)
            .is_some_and(|s| s.contains(pr))
    }

    /// `HEAD` file reads of the store's own branch reader; 0 when a custom reader was injected.
    pub fn head_reads(&self) -> usize {
        match &self.branches {
            Branches::Git(g) => g.head_reads(),
            Branches::Custom(_) => 0,
        }
    }

    /// Lines the transcript scanner has parsed so far, for tests.
    pub fn parsed_lines(&self) -> usize {
        self.scanner.parsed_lines()
    }

    /// Entry count of every per-session cache, by name, for tests.
    pub fn cache_counts(&self) -> HashMap<&'static str, usize> {
        HashMap::from([
            ("cache", self.cache.len()),
            ("buttonCache", self.button_cache.len()),
            ("urls", self.urls.len()),
            ("urlTried", self.url_tried.len()),
            ("heads", self.heads.len()),
            ("todos", self.todos.len()),
            ("activities", self.activities.len()),
            ("pids", self.pids.len()),
            ("surfaces", self.surfaces.len()),
            ("sessionJSON", self.session_json.len()),
            (
                "branches",
                match &self.branches {
                    Branches::Git(g) => g.cached_cwds(),
                    Branches::Custom(_) => 0,
                },
            ),
        ])
    }

    /// The Jira site to check a token against: the typed one, else the guess.
    pub fn jira_host(&self) -> Option<String> {
        self.jira_site.clone().or_else(|| self.jira_guess())
    }

    /// The first learned `*.atlassian.net` host.
    pub fn jira_guess(&self) -> Option<String> {
        let mut hosts: Vec<&String> = self
            .jira_projects
            .values()
            .filter(|h| jira::is_atlassian_host(h))
            .collect();
        hosts.sort();
        hosts.first().map(|h| (*h).clone())
    }

    /// No successful open-list call for 300 s while the feature is live.
    pub fn pr_stale(&self) -> bool {
        self.pr_last_success
            .is_some_and(|s| secs_since(self.now, s) > PR_STALE_AFTER)
    }

    /// The last successful open-list call, only while `pr_stale`: a fresh success changes nothing a panel shows.
    fn pr_stale_since(&self) -> Option<SystemTime> {
        self.pr_last_success.filter(|_| self.pr_stale())
    }

    /// Takes the given ids out of the closed list (they run again) and saves the list.
    pub fn revive_closed(&mut self, ids: &HashSet<String>) {
        self.closed.revive(ids);
        if let Some(store) = &self.closed_store {
            store.save(&self.closed);
        }
    }

    /// Keeps `table` only when it differs from the held one, so an idle scan leaves the snapshot equal.
    pub fn set_procs(&mut self, table: ProcTable) {
        self.procs_seen = true;
        if !table.closed.is_empty() {
            // Leftovers keep the widget on screen even without a live session.
            self.empty_since = None;
        }
        if table != self.procs {
            self.procs = table;
            self.procs_at = self.now;
        }
    }

    /// Takes what a run of `chrome_allow::run_once` came to.
    pub fn set_chrome_outcome(&mut self, o: Outcome) {
        self.chrome_no_permission = o == Outcome::NoPermission;
        let (kind, at, text) = match o {
            Outcome::Allowed { sessions, at } => {
                let first = sessions.first().map_or_else(String::new, |id| {
                    self.sessions
                        .iter()
                        .find(|s| s.id == *id)
                        .map(|s| s.title().to_string())
                        .or_else(|| {
                            let job = self.background.iter().find(|b| b.id == *id);
                            job.map(|b| b.name.clone())
                        })
                        .unwrap_or_else(|| id.chars().take(8).collect())
                });
                let more = sessions.len().saturating_sub(1);
                let text = if more > 0 {
                    format!("{first} +{more}")
                } else {
                    first
                };
                (LastKind::Allowed, at, text)
            }
            Outcome::Foreign { name, at } => (LastKind::Foreign, at, name),
            Outcome::Failed { at } => (LastKind::Failed, at, String::new()),
            Outcome::NoPermission => return,
        };
        self.chrome_last = Some(LastPress { kind, at, text });
    }

    /// Replaces the sessions connected to Chrome; their cards say so.
    pub fn set_chrome_connected(&mut self, sessions: BTreeSet<String>) {
        self.chrome_connected = sessions;
    }

    fn listed_chrome_connected(&self) -> BTreeSet<String> {
        self.chrome_connected
            .iter()
            .filter(|id| !self.chrome_uncounted.contains(*id))
            .filter(|id| self.sessions.iter().any(|s| s.id == **id))
            .cloned()
            .collect()
    }

    /// What a fetch started at `at` is sent for: the session files of the last refresh.
    pub fn agents_sent(&self, at: SystemTime) -> AgentsSent {
        AgentsSent {
            at,
            keys: self.agent_keys.clone(),
        }
    }

    /// Stores the result of a `claude agents --json` fetch: `Some` replaces the list, `None` (a failed fetch) keeps the last good one.
    pub fn set_agents(&mut self, list: Option<Vec<AgentEntry>>, sent: AgentsSent) {
        if let Some(list) = list {
            self.agents = Some((list, sent.clone()));
        }
        self.agents_tried = Some(sent);
    }

    /// Forgets the list (the fetch thread is gone): the session files decide again.
    pub fn clear_agents(&mut self) {
        self.agents = None;
    }

    /// Whether to fetch the agents list: the set of session files (id, kind, parked job, unwatched) changed since the last
    /// attempt, or 30 s passed; never within 2 s of the last attempt or while there are no session files.
    pub fn agents_due(&self) -> bool {
        if self.agent_keys.is_empty() {
            return false;
        }
        let Some(tried) = &self.agents_tried else {
            return true;
        };
        let since = secs_since(self.now, tried.at);
        since < -AGENTS_MIN_GAP
            || since >= AGENTS_MIN_GAP && (self.agent_keys != tried.keys || since >= AGENTS_REFRESH)
    }

    /// Live session id -> claude pid, as of the last refresh, plus those without a row: unwatched background jobs and
    /// hidden viewers (their tool and MCP processes run on).
    pub fn live_pids(&self) -> HashMap<String, i32> {
        let mut pids = self.hidden_pids.clone();
        pids.extend(self.pids.iter().map(|(k, v)| (k.clone(), *v)));
        pids
    }

    /// Claude pid -> session id of every running, non-spare session file, as of the last refresh. A conversation
    /// open in several processes has one entry for each.
    pub fn claudes(&self) -> HashMap<i32, String> {
        self.claudes.clone()
    }

    /// Whether any of `targets` is still listed in the current table.
    pub(crate) fn procs_listed(&self, targets: &[(i32, u64)]) -> bool {
        let table = &self.procs;
        table
            .live
            .values()
            .chain(&table.closed)
            .flat_map(|s| s.targets())
            .chain(table.outside_cmux.values().copied())
            .any(|t| targets.contains(&t))
    }

    fn closed_rows(&self) -> Vec<ClosedRow> {
        let by_id: HashMap<&str, &SessionProcs> = self
            .procs
            .closed
            .iter()
            .map(|p| (p.session.as_str(), p))
            .collect();
        let row = |c: &ClosedSession| ClosedRow {
            id: c.id.clone(),
            title: c.title.clone(),
            folder: c.folder(),
            closed_at: Some(c.closed_at),
            session: c.clone(),
            procs: by_id.get(c.id.as_str()).map(|p| (*p).clone()),
        };
        // Before the first scan the list is not pruned (a leftover's row must survive a restart), but rows the prune
        // would drop stay hidden so they do not flash.
        let shown = if self.procs_seen {
            self.closed.items().to_vec()
        } else {
            let mut c = self.closed.clone();
            c.prune(self.now, &HashSet::new());
            c.items().to_vec()
        };
        // A job that still runs is in `Chạy nền` already.
        let running: HashSet<&str> = self.background.iter().map(|b| b.id.as_str()).collect();
        let (mut with, rest): (Vec<ClosedRow>, Vec<ClosedRow>) = shown
            .iter()
            .filter(|c| !running.contains(c.id.as_str()))
            .map(row)
            .partition(|r| r.procs.is_some());
        with.sort_by_key(|r| std::cmp::Reverse(r.closed_at));
        let known: HashSet<&str> = self.closed.items().iter().map(|c| c.id.as_str()).collect();
        let mut synthesized: Vec<&SessionProcs> = self
            .procs
            .closed
            .iter()
            .filter(|p| !known.contains(p.session.as_str()))
            .collect();
        synthesized.sort_by_key(|p| std::cmp::Reverse(p.started_us));
        let synthesized = synthesized.into_iter().map(|p| {
            let cwd = p.pwd.clone().unwrap_or_default();
            let folder = crate::closed_sessions::folder(&cwd);
            let title = if folder.is_empty() {
                p.session.chars().take(8).collect()
            } else {
                folder.clone()
            };
            ClosedRow {
                id: p.session.clone(),
                title: title.clone(),
                folder,
                closed_at: None,
                session: ClosedSession {
                    id: p.session.clone(),
                    title,
                    cwd,
                    branch: None,
                    repo: None,
                    closed_at: self.procs_at,
                },
                procs: Some(p.clone()),
            }
        });
        with.into_iter().chain(synthesized).chain(rest).collect()
    }

    /// The scan's sessions outside cmux that have a card: not a background job, no cmux surface found for them, and a process
    /// no younger than the session (a leftover session file whose pid was reused names an unrelated process).
    fn outside_cmux(&self) -> HashMap<String, (i32, u64)> {
        self.sessions
            .iter()
            .filter(|s| s.kind.as_deref() != Some("bg") && !self.surfaces.contains_key(&s.id))
            .filter_map(|s| {
                let claude = *self.procs.outside_cmux.get(&s.id)?;
                let started = s.started?.duration_since(SystemTime::UNIX_EPOCH).ok()?;
                (u128::from(claude.1) <= started.as_micros()).then(|| (s.id.clone(), claude))
            })
            .collect()
    }

    pub fn hidden(&self) -> bool {
        self.empty_since
            .is_some_and(|e| secs_since(self.now, e) >= HIDE_AFTER)
    }

    pub fn peeking(&self) -> bool {
        self.peek_until.is_some_and(|u| self.now < u)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            sessions: self.sessions.clone(),
            closed: self.closed.items().to_vec(),
            procs: self.procs.live.clone(),
            closed_rows: self.closed_rows(),
            background: self.background.clone(),
            outside_cmux: self.outside_cmux(),
            quota: self.quota.clone(),
            unseen: self.unseen.clone(),
            sends: self.sends.clone(),
            shown_commands: self.shown_commands.clone(),
            surface_misses: self.surface_misses.clone(),
            connections: self.connections.clone(),
            issue_icons: self.issue_icons.clone(),
            pr_stale_since: self.pr_stale_since(),
            pr_stale: self.pr_stale(),
            hidden: self.hidden(),
            peeking: self.peeking(),
            muted: self.muted,
            bg_opacity: self.bg_opacity,
            chrome_connected: self.listed_chrome_connected(),
        }
    }

    /// The chime and peek left after dropping the transitions of `excluding`. `NeedsYou` wins.
    pub fn alert(
        transitions: &HashMap<String, Chime>,
        pr_chime: Option<Chime>,
        excluding: &HashSet<String>,
    ) -> (Option<Chime>, bool) {
        let kept: Vec<Chime> = transitions
            .iter()
            .filter(|(k, _)| !excluding.contains(*k))
            .map(|(_, c)| *c)
            .collect();
        let peek = !kept.is_empty();
        let all: Vec<Chime> = kept.into_iter().chain(pr_chime).collect();
        let chime = if all.contains(&Chime::NeedsYou) {
            Some(Chime::NeedsYou)
        } else if all.is_empty() {
            None
        } else {
            Some(Chime::Done)
        };
        (chime, peek)
    }

    /// Applies `alert`: opens the peek when a transition remains and returns the chime to play.
    pub fn apply_alert(
        &mut self,
        transitions: &HashMap<String, Chime>,
        pr_chime: Option<Chime>,
        excluding: &HashSet<String>,
        at: SystemTime,
    ) -> Option<Chime> {
        let (chime, peek) = Store::alert(transitions, pr_chime, excluding);
        if peek {
            self.peek_until = Some(add_secs(at, PEEK_FOR));
        }
        chime
    }

    /// Whether the session `e.id` still exists and still allows what `e` is editing.
    pub fn allows(&self, e: &Editing) -> bool {
        self.sessions
            .iter()
            .find(|s| s.id == e.id)
            .is_some_and(|s| s.allows(e.kind, e.tool_id.as_deref()))
    }

    /// Session ids to cycle through: waiting ones (both kinds) by oldest `since`, then finished ones with a fresh Claude mark by oldest `since`.
    pub fn waiting_order(&self) -> Vec<String> {
        fn oldest(mut list: Vec<&Session>) -> Vec<String> {
            // `None` (no `since`) sorts last, like Swift's `.distantFuture`.
            list.sort_by(|a, b| {
                (a.since.is_none(), a.since, &a.id).cmp(&(b.since.is_none(), b.since, &b.id))
            });
            list.into_iter().map(|s| s.id.clone()).collect()
        }
        let waiting = self.sessions.iter().filter(|s| s.status == "waiting");
        let finished = self.sessions.iter().filter(|s| {
            s.status != "waiting"
                && s.shown_status() == "idle"
                && self.unseen.get(&s.id).is_some_and(|m| m.claude)
        });
        let mut out = oldest(waiting.collect());
        out.extend(oldest(finished.collect()));
        out
    }

    pub fn mark_seen(&mut self, id: &str) {
        self.unseen.remove(id);
    }

    /// Called with the focused cmux surface (`None` when unknown). Clears the marks of the session shown there once it is seen on two consecutive calls.
    pub fn note_focused(&mut self, surface: Option<&str>) {
        if let (Some(surface), Some(last)) = (surface, self.last_focused.as_deref())
            && last.to_lowercase() == surface.to_lowercase()
        {
            let matches: Vec<String> = self
                .unseen
                .keys()
                .filter(|k| {
                    self.surfaces
                        .get(*k)
                        .is_some_and(|s| s.to_lowercase() == surface.to_lowercase())
                })
                .cloned()
                .collect();
            for k in matches {
                self.unseen.remove(&k);
            }
        }
        self.last_focused = surface.map(String::from);
    }

    /// Whether the card shows the whole of `p`'s command; see `command_is_shown`.
    pub fn is_command_shown(&self, p: &transcript::Pending) -> bool {
        command_is_shown(&self.shown_commands, p)
    }

    /// The monitor's line of one service.
    pub fn connection(&self, s: Service) -> &ConnectionLine {
        self.connections.get(&s).unwrap_or(&ConnectionLine::Missing)
    }

    /// Sets the monitor's line of one service; the refresh does this itself, so it is for tests.
    pub fn set_connection(&mut self, s: Service, line: ConnectionLine) {
        self.connections.insert(s, line);
    }

    /// What the connection of one service is, without the service's name.
    pub fn connection_status(&self, s: Service) -> String {
        match self.connection(s) {
            ConnectionLine::Missing => "✗ chưa có token".to_string(),
            ConnectionLine::Checking(a) => format!("{a} (đang kiểm tra)"),
            ConnectionLine::Ok(a) => format!("✓ {a}"),
            ConnectionLine::Rejected => "✗ token bị từ chối (401)".to_string(),
            ConnectionLine::Unreachable => "✗ không kết nối được".to_string(),
            ConnectionLine::NoSite => "✗ chưa biết site Jira".to_string(),
        }
    }

    /// The context-menu line of one service.
    pub fn connection_text(&self, s: Service) -> String {
        format!("{}: {}", s.display_name(), self.connection_status(s))
    }

    /// The Feed question the session `id` is asking, as of the last refresh.
    pub fn question_of(&self, id: &str) -> Option<&FeedQuestion> {
        self.sessions
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.question.as_ref())
    }
}

/// What the card of `s` shows for its question; `None` without one.
fn block_of(
    s: &Session,
    sent: &HashMap<String, String>,
    failed: &HashMap<String, String>,
    now: SystemTime,
) -> Option<BlockState> {
    s.question.as_ref().map(|q| {
        feed::block_state(
            q,
            s.question_live,
            sent.get(&s.id) == Some(&q.request_id),
            failed.get(&s.id) == Some(&q.request_id),
            now,
        )
    })
}

fn connection_line(
    present: bool,
    account: Option<&String>,
    state: ConnectionState,
) -> ConnectionLine {
    let (true, Some(account)) = (present, account) else {
        return ConnectionLine::Missing;
    };
    match state {
        ConnectionState::Checking => ConnectionLine::Checking(account.clone()),
        ConnectionState::Ok => ConnectionLine::Ok(account.clone()),
        ConnectionState::Rejected => ConnectionLine::Rejected,
        ConnectionState::Unreachable => ConnectionLine::Unreachable,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandFit {
    Short,
    Long,
    TooLong,
}

/// How much of a command the card can show (Swift `Layout.commandFit`).
pub fn command_fit(s: &str) -> CommandFit {
    let lines = s.split('\n').take(13).count();
    if lines > 12 {
        return CommandFit::TooLong;
    }
    let chars = s.graphemes(true).take(1201).count();
    if chars > 1200 {
        CommandFit::TooLong
    } else if lines <= 4 && chars <= 240 {
        CommandFit::Short
    } else {
        CommandFit::Long
    }
}
