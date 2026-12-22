//! The right-click menu as a plain model (Swift `.contextMenu` in `WidgetView`): `build` is the two-line menu, `hotkey_menu`
//! the choices of one hotkey (popped up from the Settings window). `claude-sessions-macos::menu::popup` only shows the entries.

use claude_sessions_core::hotkeys::{HotKeyChoice, next_choices, open_choices};
use claude_sessions_core::pull_requests::PRRef;
use claude_sessions_core::store::Store;
use claude_sessions_macos::menu::Entry;

use crate::hits::Target;
use crate::hotkey::{Hotkeys, Which};

/// What a menu line does; the id of an `Entry::Item` is its index in `Menu::commands`.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    HidePrs { session: String, prs: Vec<PRRef> },
    ShowHiddenPrs(String),
    Settings,
    Hotkey(Which, HotKeyChoice),
    Quit,
}

#[derive(Debug, PartialEq)]
pub struct Menu {
    pub entries: Vec<Entry>,
    pub commands: Vec<Command>,
}

const CONFLICT: &str = " (đang bị app khác dùng)";

/// What the right-click hit offers: hiding the PR under the pointer, hiding the session's finished PRs and restoring
/// its hidden ones.
#[derive(Default)]
pub struct MenuContext {
    pub session: Option<String>,
    pub hide: Option<PRRef>,
    /// The finished PRs one item hides together; empty when the item is not offered.
    pub finished: Vec<PRRef>,
    pub hidden: usize,
}

impl MenuContext {
    /// The offers of a right-click on `target`: its PR when the store tracks it, the session's finished PRs (from the
    /// fold line, or from the row of one of them when there are at least two) and its hidden PR count.
    pub fn new(target: Option<&Target>, store: &Store) -> MenuContext {
        let session = target.and_then(Target::session);
        let pr = target.and_then(Target::pr);
        let finished = match (target, session, &pr) {
            (Some(Target::TogglePrs(_)), Some(sid), _) => store.finished_prs(sid),
            // On a row, one finished PR is already what `Ẩn PR #…` hides.
            (_, Some(sid), Some(pr)) => Some(store.finished_prs(sid))
                .filter(|f| f.len() > 1 && f.contains(pr))
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        MenuContext {
            session: session.map(String::from),
            finished,
            hide: pr.filter(|p| session.is_some_and(|sid| store.can_hide_pr(sid, p))),
            hidden: session.map_or(0, |sid| store.hidden_pr_count(sid)),
        }
    }
}

/// `Ẩn PR #<id> ở session này`, `Ẩn <N> PR đã xong ở session này` and `Hiện lại <N> PR đã ẩn` (each when `ctx` has it)
/// and a separator, then `Cài đặt…`, a separator, `Thoát`.
pub fn build(ctx: &MenuContext) -> Menu {
    let mut menu = Menu {
        entries: Vec::new(),
        commands: Vec::new(),
    };
    let add = |menu: &mut Menu, title: String, command: Command| {
        menu.entries.push(Entry::Item {
            title,
            id: menu.commands.len() as isize,
        });
        menu.commands.push(command);
    };
    if let (Some(session), Some(pr)) = (&ctx.session, &ctx.hide) {
        let title = format!("Ẩn PR #{} ở session này", pr.id);
        let command = Command::HidePrs {
            session: session.clone(),
            prs: vec![pr.clone()],
        };
        add(&mut menu, title, command);
    }
    if !ctx.finished.is_empty()
        && let Some(session) = &ctx.session
    {
        add(
            &mut menu,
            format!("Ẩn {} PR đã xong ở session này", ctx.finished.len()),
            Command::HidePrs {
                session: session.clone(),
                prs: ctx.finished.clone(),
            },
        );
    }
    if ctx.hidden > 0
        && let Some(session) = &ctx.session
    {
        add(
            &mut menu,
            format!("Hiện lại {} PR đã ẩn", ctx.hidden),
            Command::ShowHiddenPrs(session.clone()),
        );
    }
    if !menu.commands.is_empty() {
        menu.entries.push(Entry::Separator);
    }
    add(&mut menu, "Cài đặt…".into(), Command::Settings);
    menu.entries.push(Entry::Separator);
    add(&mut menu, "Thoát".into(), Command::Quit);
    menu
}

/// The combos of `which` and `Tắt`; the current one carries `✓ ` and, when its registration failed, the conflict note.
pub fn hotkey_menu(which: Which, hotkeys: &Hotkeys) -> Menu {
    let current = hotkeys.choice(which);
    let failed = hotkeys.failed.contains(which.name());
    let choices = match which {
        Which::Open => open_choices(),
        Which::Next => next_choices(),
    };
    let mut menu = Menu {
        entries: Vec::new(),
        commands: Vec::new(),
    };
    let mut add = |title: String, choice: HotKeyChoice| {
        menu.entries.push(Entry::Item {
            title,
            id: menu.commands.len() as isize,
        });
        menu.commands.push(Command::Hotkey(which, choice));
    };
    for combo in choices {
        let choice = HotKeyChoice::On(combo.clone());
        let on = *current == choice;
        let title = format!(
            "{}{}{}",
            if on { "✓ " } else { "" },
            combo.label,
            if on && failed { CONFLICT } else { "" }
        );
        add(title, choice);
    }
    let off = *current == HotKeyChoice::Off;
    add(
        format!("{}Tắt", if off { "✓ " } else { "" }),
        HotKeyChoice::Off,
    );
    menu
}
