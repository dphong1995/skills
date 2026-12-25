//! Whether to press `Allow` on Chrome's remote debugging dialog, and closing its automation infobar. Pure: every side
//! effect, the clock and the sleeps come from [`Env`].
//!
//! The rule fails closed: a press needs every connection Chrome accepted on its debugging port to belong to a
//! `chrome-devtools-mcp` that a live Claude session started.

use crate::procs::{RawProc, Scan, reaches};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::net::SocketAddr;
use std::time::{Duration, SystemTime};

const MCP_MARK: &str = "chrome-devtools-mcp";
const SHIM_COMM: &str = "app_mode_loader";
/// How long a dialog or the infobar is looked for after the connections changed.
const LOOK_FOR: Duration = Duration::from_secs(3);
/// How long one that was not found then stays pending, with one look per run. AX lists no window of a Chrome that is on
/// another Space, only its focused one, so another window's dialog and the infobar can show up this late.
const PENDING_FOR: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(200);
/// How often a pressed dialog is looked at again.
const AFTER_PRESS_POLL: Duration = Duration::from_millis(100);
/// Chrome ignores a press in the first 500 ms of a dialog. The first press is aimed this long after the dialog was first
/// seen: the wait before it leaves room for the second ownership check, taken to last as long as the first. Chrome 159
/// took the first press in 10 of 10 dialogs with this value; a press at once was ignored.
const BEFORE_PRESS: Duration = Duration::from_millis(550);
/// The first press never comes sooner than this after the dialog was first seen, however much faster the second check is.
const FIRST_PRESS_FLOOR: Duration = Duration::from_millis(520);
const BETWEEN_PRESSES: Duration = Duration::from_millis(700);
const PRESSES: usize = 3;
/// A bound on the dialogs handled in one run.
const MAX_DIALOGS: usize = 8;
const UNKNOWN_NAME: &str = "không rõ";

/// A `chrome-devtools-mcp` process of a Claude session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mcp {
    pub pid: i32,
    pub start_us: u64,
    pub session: String,
}

/// One TCP connection to a debugging port of Chrome, seen from the client side. `pid` 0 is a connection Chrome accepted
/// that no known MCP holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Client {
    pub pid: i32,
    pub start_us: u64,
    pub local: SocketAddr,
    pub remote: SocketAddr,
}

/// A connection Chrome accepted, seen from Chrome's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    pub local: SocketAddr,
    pub remote: SocketAddr,
}

impl Peer {
    /// Whether this is the other end of `client`: both addresses and both ports.
    fn is_end_of(&self, client: &Client) -> bool {
        (self.remote, self.local) == (client.local, client.remote)
    }
}

/// The accepted connections no client vouches for. A socket vouches for one of them, also when two processes hold it.
fn unmatched(clients: &[Client], peers: &[Peer]) -> Vec<Peer> {
    let mut seen = HashSet::new();
    let mut left: Vec<&Client> = clients
        .iter()
        .filter(|c| seen.insert((c.local, c.remote)))
        .collect();
    peers
        .iter()
        .filter(|peer| match left.iter().position(|c| peer.is_end_of(c)) {
            Some(i) => {
                left.swap_remove(i);
                false
            }
            None => true,
        })
        .copied()
        .collect()
}

/// One look at the sockets: every port Chrome listens on counts as a debugging port.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// The connections of the MCP processes to those ports.
    pub clients: Vec<Client>,
    /// The connections Chrome accepted on them; empty when they cannot be read.
    pub peers: Vec<Peer>,
}

/// When a pressed dialog that closed was first seen, first pressed and seen gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    pub found: SystemTime,
    pub pressed: SystemTime,
    pub closed: SystemTime,
    pub presses: usize,
}

/// What the runs remember.
#[derive(Debug, Default)]
pub struct State {
    /// The connections of the last run.
    pub known: HashSet<Client>,
    /// A run has happened: what connects from now on is new. The first run's connections are the baseline, pending
    /// but not new.
    pub started: bool,
    /// Claude connections that were let in: pressed, or seen while no dialog was open. Each stays until it closes.
    pub allowed: HashSet<Client>,
    /// Claude connections whose own dialog was not seen, and since when.
    pending: HashMap<Client, SystemTime>,
    /// Since when an infobar is still looked for.
    infobar_pending: Option<SystemTime>,
    /// The dialogs that may still be open and are never pressed again: judged foreign, or did not close after
    /// [`PRESSES`] presses.
    refused: Vec<u64>,
    /// The first dialog the last run pressed and saw close.
    pub timing: Option<Timing>,
}

impl State {
    /// The sessions of the connections that were let in, by the MCP list of the current run.
    pub fn connected(&self, mcps: &[Mcp]) -> BTreeSet<String> {
        sessions_of(mcps, self.allowed.iter()).into_iter().collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every client belongs to Claude.
    Press { clients: Vec<Client> },
    /// At least one does not.
    Foreign { pid: i32, name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Allowed {
        sessions: Vec<String>,
        at: SystemTime,
    },
    Foreign {
        name: String,
        at: SystemTime,
    },
    /// The dialog stayed, or the connection dropped.
    Failed {
        at: SystemTime,
    },
    NoPermission,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastKind {
    Allowed,
    Foreign,
    Failed,
}

/// What the last press, or refusal, was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastPress {
    pub kind: LastKind,
    pub at: SystemTime,
    /// The session title (`<title> +N` for several) or the foreign process name.
    pub text: String,
}

/// The side effects of one run.
pub trait Env {
    /// The Accessibility permission.
    fn trusted(&mut self) -> bool;
    /// Chrome's sockets, read once, and the connections of these processes to the ports it listens on.
    fn look(&mut self, mcps: &[Mcp]) -> Look;
    /// A fresh process scan.
    fn rescan(&mut self) -> Vec<Mcp>;
    /// The process at the other end of `peer`.
    fn owner(&mut self, peer: Peer) -> Option<(i32, String)>;
    /// An open remote debugging dialog that is not in `skip`; the number stays the same while it is the same dialog.
    fn dialog(&mut self, skip: &[u64]) -> Option<u64>;
    /// False once Accessibility says the dialog's button no longer exists; one that is only out of sight exists.
    fn dialog_exists(&mut self, dialog: u64) -> bool;
    /// Presses `Allow` on the dialog `dialog` last returned.
    fn press(&mut self);
    fn infobar_open(&mut self) -> bool;
    /// Presses the close button of the infobar `infobar_open` last saw.
    fn close_infobar(&mut self);
    fn now(&mut self) -> SystemTime;
    fn wait(&mut self, time: Duration);
    /// Whether `pid` is this Chrome: its own process, or a shim showing one of its web app windows.
    fn is_chrome(&self, pid: i32) -> bool;
    /// The app in front before the dialog showed.
    fn front_before(&self) -> Option<i32>;
    fn front_app(&mut self) -> Option<i32>;
    fn restore_front(&mut self, pid: i32);
}

/// The MCP processes of the scan whose ppid chain reaches a claude in `claudes` (claude pid -> session id); with nested
/// claudes the nearest one (the latest started) owns it.
pub fn claude_mcps(scan: &Scan, claudes: &HashMap<i32, String>) -> Vec<Mcp> {
    let by_pid: HashMap<i32, &RawProc> = scan.procs.iter().map(|p| (p.pid, p)).collect();
    scan.procs
        .iter()
        .filter(|p| p.argv.iter().any(|a| a.contains(MCP_MARK)))
        .filter_map(|p| {
            let (_, session) = claudes
                .iter()
                .filter(|&(&pid, _)| reaches(p, pid, &by_pid, scan.procs.len()))
                .max_by_key(|&(pid, session)| (by_pid.get(pid).map(|c| c.start_us), session))?;
            Some(Mcp {
                pid: p.pid,
                start_us: p.start_us,
                session: session.clone(),
            })
        })
        .collect()
}

/// The processes that may be a Chrome web app's shim, which shows that app's windows; the bundle id tells which are.
pub fn shim_candidates(scan: &Scan) -> Vec<i32> {
    scan.procs
        .iter()
        .filter(|p| p.comm == SHIM_COMM)
        .map(|p| p.pid)
        .collect()
}

/// One look at Chrome's connections: presses the dialogs a new Claude connection raised, then closes the infobar if
/// the connections changed. What was not found yet is looked for once more on each later run.
pub fn run_once(env: &mut dyn Env, mcps: &[Mcp], state: &mut State) -> Option<Outcome> {
    state.timing = None;
    let mut mcps = mcps.to_vec();
    let mut current = observe(env, &mcps);
    // An MCP that just started is not in the list yet.
    if current
        .iter()
        .any(|c| c.pid == 0 && !state.known.contains(c))
    {
        mcps = env.rescan();
        current = observe(env, &mcps);
    }
    let changed = current != state.known;
    let before = std::mem::replace(&mut state.known, current);
    let first = !std::mem::replace(&mut state.started, true);
    if !state.refused.is_empty() && env.trusted() {
        state.refused.retain(|&dialog| env.dialog_exists(dialog));
    }
    let now = env.now();
    state
        .pending
        .retain(|c, &mut since| state.known.contains(c) && still_pending(now, since));
    let mut fresh: Vec<Client> = state
        .known
        .iter()
        .filter(|c| c.pid != 0 && !before.contains(c))
        .copied()
        .collect();
    // Connections there before the widget looked may have a dialog open, but none of them is known to be new.
    if first {
        state.pending.extend(fresh.drain(..).map(|c| (c, now)));
    }
    let outcome = if !fresh.is_empty() || !state.pending.is_empty() {
        // A dialog found long after it opened is only looked for once, and the front app is left alone.
        let late = !first && fresh.is_empty();
        let mut old = before;
        if first {
            old.extend(state.pending.keys());
        }
        handle_dialogs(env, &mut mcps, &old, &fresh, late, state)
    } else {
        None
    };
    if state.known.is_empty() {
        state.infobar_pending = None;
    } else if changed || matches!(outcome, Some(Outcome::Allowed { .. })) {
        let found = close_infobar(env, &mut mcps, LOOK_FOR);
        state.infobar_pending = (!found).then(|| env.now());
    } else if let Some(since) = state.infobar_pending
        && (!still_pending(env.now(), since) || close_infobar(env, &mut mcps, Duration::ZERO))
    {
        state.infobar_pending = None;
    }
    count_allowed(env, state);
    outcome
}

/// Drops the closed connections from the allowed ones, and takes in every Claude connection once no dialog is open: one
/// allowed by hand, or there before the widget looked.
fn count_allowed(env: &mut dyn Env, state: &mut State) {
    state.allowed.retain(|c| state.known.contains(c));
    let uncounted = state
        .known
        .iter()
        .any(|c| c.pid != 0 && !state.allowed.contains(c));
    // A refused dialog is still open. With none refused, an empty skip list hides none and forgets no dialog's number.
    if uncounted && env.trusted() && state.refused.is_empty() && env.dialog(&[]).is_none() {
        state
            .allowed
            .extend(state.known.iter().filter(|c| c.pid != 0));
    }
}

fn still_pending(now: SystemTime, since: SystemTime) -> bool {
    now.duration_since(since).is_ok_and(|age| age < PENDING_FOR)
}

/// The client set: the MCP connections, plus a `pid` 0 entry for every accepted connection none of them vouches for.
fn observe(env: &mut dyn Env, mcps: &[Mcp]) -> HashSet<Client> {
    let Look { clients, peers } = env.look(mcps);
    let strangers = unmatched(&clients, &peers);
    let mut set: HashSet<Client> = clients.into_iter().collect();
    set.extend(strangers.into_iter().map(|peer| Client {
        pid: 0,
        start_us: 0,
        local: peer.remote,
        remote: peer.local,
    }));
    set
}

fn session_of<'a>(mcps: &'a [Mcp], client: &Client) -> Option<&'a str> {
    mcps.iter()
        .find(|m| (m.pid, m.start_us) == (client.pid, client.start_us))
        .map(|m| m.session.as_str())
}

fn sessions_of<'a>(mcps: &[Mcp], clients: impl Iterator<Item = &'a Client>) -> Vec<String> {
    let mut sessions: Vec<String> = clients
        .filter_map(|c| session_of(mcps, c))
        .map(String::from)
        .collect();
    sessions.sort();
    sessions.dedup();
    sessions
}

/// Who holds the connections. `rescan` scans first; otherwise an unmatched connection scans once before deciding.
fn judge(env: &mut dyn Env, mcps: &mut Vec<Mcp>, rescan: bool) -> Verdict {
    if rescan {
        *mcps = env.rescan();
    }
    let mut found = owners(env, mcps);
    if found.is_err() && !rescan {
        *mcps = env.rescan();
        found = owners(env, mcps);
    }
    match found {
        Ok(clients) => Verdict::Press { clients },
        Err(peer) => {
            let (pid, name) = peer
                .and_then(|p| env.owner(p))
                .unwrap_or_else(|| (0, UNKNOWN_NAME.into()));
            Verdict::Foreign { pid, name }
        }
    }
}

/// The clients behind the accepted connections, or the first connection none vouches for (`None`: nothing could be
/// read).
fn owners(env: &mut dyn Env, mcps: &[Mcp]) -> Result<Vec<Client>, Option<Peer>> {
    let Look { mut clients, peers } = env.look(mcps);
    if peers.is_empty() {
        return Err(None);
    }
    if let Some(&peer) = unmatched(&clients, &peers).first() {
        return Err(Some(peer));
    }
    clients.retain(|c| peers.iter().any(|p| p.is_end_of(c)));
    Ok(clients)
}

/// Refuses `open`, every other dialog open now and every one that shows within [`LOOK_FOR`]: any of them may be the
/// foreign connection's, whose own dialog can lag behind it. The run stays here for that long, so no dialog of that
/// time is left for a later run to find. It stops early once Accessibility is off.
fn refuse(env: &mut dyn Env, state: &mut State, open: u64, name: String) -> Option<Outcome> {
    let at = env.now();
    let bound = state.refused.len() + MAX_DIALOGS;
    state.refused.push(open);
    while env.trusted() {
        while state.refused.len() < bound
            && let Some(dialog) = env.dialog(&state.refused)
        {
            state.refused.push(dialog);
        }
        if env.now() >= at + LOOK_FOR {
            break;
        }
        env.wait(POLL);
    }
    Some(Outcome::Foreign { name, at })
}

/// Leaves the new connections pending: their own dialog may still be to come, so later runs look for it.
fn keep_pending(state: &mut State, fresh: &[Client], now: SystemTime) {
    for &client in fresh {
        state.pending.entry(client).or_insert(now);
    }
}

/// The first press of a dialog, how many there were, and the clients the check right before the last one saw.
struct Pressed {
    at: SystemTime,
    presses: usize,
    vouched: Vec<Client>,
}

/// The work on one dialog ended because the look no longer finds it.
struct Left {
    /// What the look found instead.
    next: Option<u64>,
    /// `None` when it is not taken as closed by a press: there was none, or the dialog is still there out of sight.
    pressed: Option<Pressed>,
}

/// Why the work on one dialog ends the run.
enum Stop {
    /// It stayed open after [`PRESSES`] presses.
    StillOpen,
    Foreign(String),
    NoPermission,
}

/// Presses `open`, first seen at `found`, until the look no longer finds it. Each press comes right after an ownership
/// check.
fn press_dialog(
    env: &mut dyn Env,
    mcps: &mut Vec<Mcp>,
    skip: &[u64],
    open: u64,
    found: SystemTime,
) -> Result<Left, Stop> {
    if let Verdict::Foreign { name, .. } = judge(env, mcps, false) {
        return Err(Stop::Foreign(name));
    }
    // The wait also leaves room for the check right before the press, taken to last as long as this one.
    let checked = env.now().duration_since(found).unwrap_or_default();
    env.wait(BEFORE_PRESS.saturating_sub(checked * 2));
    let mut pressed: Option<Pressed> = None;
    let mut last_press: Option<SystemTime> = None;
    loop {
        let looked = env.dialog(skip);
        let recent = last_press
            .is_some_and(|at| env.now().duration_since(at).unwrap_or_default() < BETWEEN_PRESSES);
        if looked != Some(open) {
            // After a press, a look that finds nothing may only have failed: the dialog is closed once it is gone.
            if looked.is_some() || pressed.is_none() || !env.dialog_exists(open) {
                return Ok(Left {
                    next: looked,
                    pressed,
                });
            }
            if !recent {
                return Ok(Left {
                    next: None,
                    pressed: None,
                });
            }
        }
        // Looked at often, so a closed dialog is seen at once; one still open is pressed no sooner than before.
        if recent {
            env.wait(AFTER_PRESS_POLL);
            continue;
        }
        let presses = pressed.as_ref().map_or(0, |p| p.presses);
        if presses == PRESSES {
            return Err(Stop::StillOpen);
        }
        // Ownership again, right before the press.
        let vouched = match judge(env, mcps, true) {
            Verdict::Press { clients } => clients,
            Verdict::Foreign { name, .. } => return Err(Stop::Foreign(name)),
        };
        if !env.trusted() {
            return Err(Stop::NoPermission);
        }
        let at = env.now();
        if pressed.is_none() {
            let early =
                FIRST_PRESS_FLOOR.saturating_sub(at.duration_since(found).unwrap_or_default());
            if !early.is_zero() {
                // The verdict is old after this wait: round again.
                env.wait(early);
                continue;
            }
        }
        env.press();
        last_press = Some(at);
        pressed = Some(Pressed {
            at: pressed.map_or(at, |p| p.at),
            presses: presses + 1,
            vouched,
        });
        env.wait(AFTER_PRESS_POLL);
    }
}

/// The dialogs, one after another. `old` holds the connections that were there before this run, `fresh` the new ones.
/// Unless `late`, the first dialog is waited for.
fn handle_dialogs(
    env: &mut dyn Env,
    mcps: &mut Vec<Mcp>,
    old: &HashSet<Client>,
    fresh: &[Client],
    late: bool,
    state: &mut State,
) -> Option<Outcome> {
    if !env.trusted() {
        keep_pending(state, fresh, env.now());
        return Some(Outcome::NoPermission);
    }
    let deadline = env.now() + if late { Duration::ZERO } else { LOOK_FOR };
    let mut open = loop {
        if let Some(dialog) = env.dialog(&state.refused) {
            break dialog;
        }
        if env.now() >= deadline {
            keep_pending(state, fresh, env.now());
            return None;
        }
        env.wait(POLL);
    };
    let mut found = env.now();
    // The clients the ownership check saw right before the presses that closed a dialog, and how many closed.
    let mut seen: HashSet<Client> = HashSet::new();
    let mut closed = 0;
    let mut left_open = true;
    for _ in 0..MAX_DIALOGS {
        let left = match press_dialog(env, mcps, &state.refused, open, found) {
            Ok(left) => left,
            Err(stop) => {
                // Only this dialog is given up on: the clients stay pending, one of them may have another.
                if matches!(stop, Stop::StillOpen) {
                    state.refused.push(open);
                }
                keep_pending(state, fresh, env.now());
                return match stop {
                    Stop::StillOpen => Some(Outcome::Failed { at: env.now() }),
                    Stop::Foreign(name) => refuse(env, state, open, name),
                    Stop::NoPermission => Some(Outcome::NoPermission),
                };
            }
        };
        let now = env.now();
        if let Some(pressed) = left.pressed {
            closed += 1;
            seen.extend(pressed.vouched);
            state.timing.get_or_insert(Timing {
                found,
                pressed: pressed.at,
                closed: now,
                presses: pressed.presses,
            });
        }
        found = now;
        match left.next {
            Some(dialog) => open = dialog,
            None => {
                left_open = false;
                break;
            }
        }
    }
    if closed == 0 {
        // It went out of sight before a press, or stayed out of sight after one.
        keep_pending(state, fresh, env.now());
        return None;
    }
    let mut current = observe(env, mcps);
    let connected = |c: &&Client| current.contains(*c) && seen.contains(*c);
    // The new ones first; the pending ones only when there is no new one, or more dialogs than new ones.
    let mut credited: Vec<Client> = seen
        .iter()
        .filter(|c| !old.contains(c))
        .filter(connected)
        .copied()
        .collect();
    let spare = if credited.is_empty() {
        usize::MAX
    } else {
        closed - closed.min(credited.len())
    };
    let mut waiting: Vec<(&Client, &SystemTime)> = state
        .pending
        .iter()
        .filter(|(c, _)| connected(c) && !credited.contains(c))
        .collect();
    waiting.sort_by_key(|&(c, since)| (*since, c.local));
    credited.extend(waiting.into_iter().take(spare).map(|(&c, _)| c));
    let sessions = sessions_of(mcps, credited.iter());
    let at = env.now();
    if sessions.is_empty() {
        return Some(Outcome::Failed { at });
    }
    // With fewer dialogs than clients, which one still waits for its own is not known: all of them stay pending.
    if left_open || closed < credited.len() {
        for &client in &credited {
            state.pending.entry(client).or_insert(at);
        }
    } else {
        state.pending.retain(|c, _| !credited.contains(c));
        state.allowed.extend(&credited);
    }
    // A client that no ownership check saw stays unknown, so the next run takes it as new.
    current.retain(|c| state.known.contains(c) || seen.contains(c));
    state.known = current;
    if !late
        && let Some(previous) = env.front_before()
        && !env.is_chrome(previous)
        && env.front_app().is_some_and(|pid| env.is_chrome(pid))
    {
        env.restore_front(previous);
    }
    Some(Outcome::Allowed { sessions, at })
}

/// Closes the "controlled by automated test software" infobar, under the same ownership rule. Silent on failure. False
/// when none was seen within `look_for`.
fn close_infobar(env: &mut dyn Env, mcps: &mut Vec<Mcp>, look_for: Duration) -> bool {
    if !env.trusted() {
        return true;
    }
    let deadline = env.now() + look_for;
    let mut presses = 0;
    loop {
        if env.infobar_open() {
            if presses == PRESSES || matches!(judge(env, mcps, true), Verdict::Foreign { .. }) {
                return true;
            }
            env.close_infobar();
            presses += 1;
            env.wait(BETWEEN_PRESSES);
        } else {
            if presses > 0 {
                return true;
            }
            if env.now() >= deadline {
                return false;
            }
            env.wait(POLL);
        }
    }
}
