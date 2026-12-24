//! The size model of the redesigned widget. Heights are decided here and nowhere else: the views place every node and block
//! with these helpers and `ExpandedLayout`, they never add heights up themselves. Measurements come from the glass prototype
//! (`plans/2026-11-12-claude-sessions-glass-redesign`): panel 560 pt wide, 8 pt padding, rows that touch inside one section.
//! Positions are in scene points (top-left origin), relative to the panel.

use super::{
    COLLAPSED, EXPANDED_WIDTH, HEADER_HEIGHT, MAX_EXPANDED_HEIGHT, PILL_HEIGHT, TextMeasure,
};
use crate::feed::{self, BlockState, FeedQuestion};
use crate::geometry::Size;
use crate::panel_state::{EditKind, PanelState};
use crate::procs::{HEAVY_BYTES, SessionProcs, format_bytes};
use crate::pull_requests::PRStatus;
use crate::scene::{FontSpec, ThemeColor, Weight};
use crate::store::{CommandFit, Section, Session, Snapshot, command_fit};
use crate::text;
use crate::transcript::PendingState;

pub const PANEL_PAD: f64 = 8.0;
/// Rows of one section touch: the group they sit in is drawn row by row.
pub const CARD_GAP: f64 = 0.0;
pub const CARD_W: f64 = EXPANDED_WIDTH - 2.0 * PANEL_PAD;
pub const CARD_PAD_Y: f64 = 10.0;
/// The 20 pt status icon sits at x 10 and 10 pt before the text: all card text starts here.
pub const CARD_INSET: f64 = 40.0;
pub const CARD_PAD_RIGHT: f64 = 12.0;
/// Time label, or the `Trả lời` / `Dừng` button in its place, on a card without the end control.
pub const RIGHT_COLUMN: f64 = 64.0;
/// The right column of a card outside cmux: wide enough for `Không tắt được`, the widest face of its end control.
pub const END_COLUMN: f64 = 96.0;

pub const TEXT_W: f64 = CARD_W - CARD_INSET - CARD_PAD_RIGHT;
pub const SECTION_TITLE_H: f64 = 28.0;
/// The title line; a title of two lines is taller.
pub const TITLE_LINE_H: f64 = 20.0;
/// Space around the measured title, half above and half under it, so a title of one line and of two sit alike.
const TITLE_PAD: f64 = 4.0;
pub const SUB_H: f64 = 15.0;
/// Space between the title and the place line under it.
pub const PLACE_GAP: f64 = 2.0;
/// Space above the `Todo` line and above the activity line.
pub const TODO_GAP: f64 = 8.0;
pub const ACTIVITY_GAP: f64 = 4.0;
/// The footer of a card: space above its hairline, the hairline, space under it, then one line.
pub const FOOTER_GAP: f64 = 9.0;
pub const FOOTER_RULE_H: f64 = 1.0;
pub const FOOTER_PAD: f64 = 7.0;
pub const FOOTER_H: f64 = FOOTER_GAP + FOOTER_RULE_H + FOOTER_PAD + SUB_H;
/// Space between the place line and the first block under it.
pub const BODY_GAP: f64 = 9.0;
pub const REPLY_GAP: f64 = BODY_GAP;
pub const CMD_MARGIN: f64 = BODY_GAP;
pub const CMD_PAD: f64 = 8.0;
/// The line pitch of the 11.5 pt monospaced command text, so the box ends one `CMD_PAD` under its last line.
pub const CMD_LINE_H: f64 = 14.0;
/// Lines of a command the card shows before `Xem đủ` (Swift `lineLimit(4)`).
pub const CMD_COLLAPSED_LINES: usize = 4;
/// The command text sits 10 pt inside its box on both sides.
pub const CMD_TEXT_W: f64 = TEXT_W - 20.0;
pub const CMD_FONT: FontSpec = font(11.5, Weight::Regular, true);
pub const BUTTON_H: f64 = 24.0;
/// Space between the parts of one block (command box and buttons, options and footer).
pub const BLOCK_GAP: f64 = 8.0;
/// The round field of a reply, a denial reason or a typed answer.
pub const FIELD_H: f64 = 30.0;
/// The typed-answer field under its `Khác…` row, with a little air around it.
pub const OTHER_FIELD_H: f64 = FIELD_H + 4.0;
pub const QUESTION_PROMPT_H: f64 = 21.0;
/// Space above every question after the first.
pub const QUESTION_GAP: f64 = 6.0;
/// Every option is one line: number, label and its description cut with `…`.
pub const OPTION_ROW_H: f64 = 24.0;
pub const OTHER_ROW_H: f64 = 24.0;
pub const NOTE_H: f64 = 24.0;
/// The one-line approve/deny result that replaces the approval block.
pub const SENT_LINE_H: f64 = 24.0;
/// One PR of the inset list: badge, title line, meta line, buttons.
pub const PR_ITEM_H: f64 = 42.0;
/// The line the finished, already seen PRs of a session fold into.
pub const PR_DONE_H: f64 = 28.0;
/// Corner radius of the inset list the PRs of a session sit in.
pub const PR_LIST_RADIUS: f64 = 10.0;
/// The `Nhờ Claude` / `Nhắc duyệt` buttons inside a PR item.
pub const PR_BUTTON_H: f64 = 22.0;
pub const CHIP_H: f64 = 20.0;
pub const CHIPS_H: f64 = BLOCK_GAP + CHIP_H;
/// A link list section's header band: 8 pt gap, 14 pt text, 4 pt gap to its inset list.
pub const LINK_SECTION_H: f64 = 26.0;
/// One two-line item of a link list section.
pub const LINK_ITEM_H: f64 = 38.0;
/// The `Kết nối Jira…` row below the link list.
pub const LINK_ROW_H: f64 = 22.0;
/// The `Vừa đóng` disclosure row.
pub const CLOSED_ROW_H: f64 = 30.0;
pub const CLOSED_ITEM_H: f64 = 30.0;
/// One process row: a child row of an open `Vừa đóng` row, and a row of the open list of a live card.
pub const CLOSED_CHILD_H: f64 = 30.0;
pub const EMPTY_H: f64 = 40.0;
/// The key hint line at the bottom of the panel in keyboard mode.
pub const KEY_HINT_H: f64 = 26.0;
pub const SPARKLE_W: f64 = 16.0;

const fn font(size: f64, weight: Weight, mono: bool) -> FontSpec {
    FontSpec { size, weight, mono }
}

pub const TITLE_FONT: FontSpec = font(13.0, Weight::Semibold, false);
pub const SUB_FONT: FontSpec = font(11.5, Weight::Regular, false);
pub const REPLY_FONT: FontSpec = font(12.5, Weight::Regular, false);

/// `chờ duyệt · Bash`, `chờ trả lời · 2 câu hỏi`, else the plain state text. Empty when the text only repeats the
/// section (plain `xong` in Done, plain `đang chạy` in Running).
pub fn state_label(s: &Session) -> String {
    let base = text::status_text(s);
    if s.question.is_none() && (base == "xong" || base == "đang chạy") {
        return String::new();
    }
    if let Some(q) = &s.question {
        return format!("{base} · {} câu hỏi", q.questions.len());
    }
    match (&s.pending, s.is_permission_prompt()) {
        (Some(PendingState::One(p)), true) => format!("{base} · {}", p.tool),
        _ => base,
    }
}

/// What the question block of `s` shows: the stored state, else the form while the question is live and supported.
pub fn question_state(s: &Session, q: &FeedQuestion) -> BlockState {
    s.block.unwrap_or(if s.question_live && feed::supports(q) {
        BlockState::Form
    } else {
        BlockState::Fallback
    })
}

/// The question of `s` whose `Khác…` field is open: the panel's `other_key` (`"<session id>#<index>"`) while `editing` is
/// the `Answer` of `s`.
pub fn other_open(s: &Session, panel: &PanelState) -> Option<usize> {
    let answering = panel
        .editing
        .as_ref()
        .is_some_and(|e| e.id == s.id && e.kind == EditKind::Answer);
    if !answering {
        return None;
    }
    panel
        .other_key
        .as_deref()
        .and_then(|k| k.strip_prefix(&format!("{}#", s.id)))
        .and_then(|i| i.parse().ok())
}

/// What the row under the command box is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalRow {
    /// `Cho phép` / `Từ chối…`: the whole command is shown.
    Buttons,
    /// `Xem đủ`: a long command is cut to `CMD_COLLAPSED_LINES` lines.
    ShowFull,
    /// `Lệnh dài, bấm để duyệt trong cmux`: too long for the widget to approve.
    JumpTooLong,
}

/// How the approval block of a card looks; the view draws exactly this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalLook {
    /// `Cần duyệt trong cmux`: no single command to show.
    Unclear,
    Command {
        /// The wrapped lines the command box shows.
        lines: usize,
        row: ApprovalRow,
    },
}

impl ApprovalLook {
    pub fn height(self, deny_editing: bool) -> f64 {
        match self {
            ApprovalLook::Unclear => BODY_GAP + NOTE_H,
            ApprovalLook::Command {
                lines,
                row: ApprovalRow::JumpTooLong,
            } => CMD_MARGIN + command_box_height(lines) + BLOCK_GAP + NOTE_H,
            ApprovalLook::Command { lines, .. } => approval_height(lines, deny_editing),
        }
    }
}

/// The look of the approval block for a pending state. The command is measured on the width the view draws it at: a
/// command not shown whole is cut to `CMD_COLLAPSED_LINES` lines, a shown one is not cut.
/// `pitch` is `mono_line_pitch(m)`: the card layout measures it once for all cards.
pub fn approval_look(
    pending: &PendingState,
    snap: &Snapshot,
    m: &dyn TextMeasure,
    pitch: f64,
) -> ApprovalLook {
    let PendingState::One(p) = pending else {
        return ApprovalLook::Unclear;
    };
    let row = match command_fit(&p.text) {
        CommandFit::TooLong => ApprovalRow::JumpTooLong,
        _ if snap.is_command_shown(p) => ApprovalRow::Buttons,
        _ => ApprovalRow::ShowFull,
    };
    let limit = if row == ApprovalRow::Buttons {
        0
    } else {
        CMD_COLLAPSED_LINES as u32
    };
    // A command not shown whole shows its first lines only: measure that prefix, not a command of up to megabytes.
    let prefix;
    let text = if row == ApprovalRow::Buttons {
        p.text.as_str()
    } else {
        // Each line is capped at a length that wraps past the limit on any glyph at least 1 pt wide.
        let cap = CMD_COLLAPSED_LINES * CMD_TEXT_W as usize;
        prefix = p
            .text
            .split('\n')
            .take(CMD_COLLAPSED_LINES)
            .map(|l| l.chars().take(cap).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        prefix.as_str()
    };
    let h = m.measure(text, &CMD_FONT, CMD_TEXT_W, limit).h;
    ApprovalLook::Command {
        lines: ((h / pitch).round() as usize).max(1),
        row,
    }
}

/// The pitch the measure gives one line of the command font: the lines of a command are counted in it, so the box grows by
/// `CMD_LINE_H` per line.
pub fn mono_line_pitch(m: &dyn TextMeasure) -> f64 {
    m.measure("x", &CMD_FONT, CMD_TEXT_W, 1).h.max(1.0)
}

pub fn header_height() -> f64 {
    HEADER_HEIGHT
}

pub fn section_title_height() -> f64 {
    SECTION_TITLE_H
}

/// The head of a card: title (at most 2 lines) and the place line. `title_h` is the title height, one line at least.
pub fn head_height(title_h: f64) -> f64 {
    CARD_PAD_Y + title_h + PLACE_GAP + SUB_H
}

pub fn command_box_height(lines: usize) -> f64 {
    2.0 * CMD_PAD + CMD_LINE_H * lines.max(1) as f64
}

/// Command box (`cmd_lines` lines) and the `Cho phép` / `Từ chối` row; a deny reason field adds its own row.
pub fn approval_height(cmd_lines: usize, deny_editing: bool) -> f64 {
    CMD_MARGIN
        + command_box_height(cmd_lines)
        + BLOCK_GAP
        + BUTTON_H
        + if deny_editing {
            BLOCK_GAP + FIELD_H
        } else {
            0.0
        }
}

/// A question block: per question the prompt, one row per option and the `Khác…` row (plus its field for the question
/// `other_open`), then the `Gửi` row; `Sent` and `Fallback` are one note line.
pub fn question_height(q: &FeedQuestion, state: BlockState, other_open: Option<usize>) -> f64 {
    if state != BlockState::Form {
        return BODY_GAP + NOTE_H;
    }
    let questions: f64 = q
        .questions
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let options = OPTION_ROW_H * item.options.len() as f64;
            let other = if other_open == Some(i) {
                OTHER_FIELD_H
            } else {
                0.0
            };
            QUESTION_PROMPT_H + options + OTHER_ROW_H + other
        })
        .sum();
    let gaps = QUESTION_GAP * q.questions.len().saturating_sub(1) as f64;
    BODY_GAP + questions + gaps + BLOCK_GAP + BUTTON_H
}

/// The reply, at most 2 lines, with the gap above it.
pub fn reply_height(reply_h: f64) -> f64 {
    REPLY_GAP + reply_h
}

/// The approve/deny result line shown where the approval block was.
pub fn sent_line_height() -> f64 {
    SENT_LINE_H
}

/// The PRs of a session as the list shows them.
pub struct PrGroups<'a> {
    /// Open PRs and finished ones with an unseen mark, each with its own item.
    pub rows: Vec<&'a PRStatus>,
    /// Finished and seen PRs, folded into one line.
    pub done: Vec<&'a PRStatus>,
}

pub fn pr_groups<'a>(s: &'a Session, snap: &Snapshot) -> PrGroups<'a> {
    let mark = snap.unseen.get(&s.id);
    let (rows, done) = s
        .prs
        .iter()
        .partition(|p| p.is_open() || mark.is_some_and(|m| m.prs.contains(&p.ref_)));
    PrGroups { rows, done }
}

/// The PR block: the gap above the inset list, one fixed item per row, then the fold line when `done` PRs fold into it,
/// followed by their items when it is `open`.
pub fn prs_height(rows: usize, done: usize, open: bool) -> f64 {
    let fold = match done {
        0 => 0.0,
        n if open => PR_DONE_H + n as f64 * PR_ITEM_H,
        _ => PR_DONE_H,
    };
    BLOCK_GAP + rows as f64 * PR_ITEM_H + fold
}

/// The inline ticket / PR list opened by the menu count.
pub fn link_list_height(s: &Session) -> f64 {
    s.menu
        .iter()
        .map(|sec| LINK_SECTION_H + LINK_ITEM_H * sec.items.len() as f64)
        .sum::<f64>()
        + if s.menu_needs_jira {
            BLOCK_GAP + LINK_ROW_H
        } else {
            0.0
        }
}

pub fn editor_height() -> f64 {
    BLOCK_GAP + FIELD_H
}

/// The open list of the processes of a live card: one fixed row per group.
pub fn procs_height(n_rows: usize) -> f64 {
    CLOSED_CHILD_H * n_rows as f64
}

/// `(process list open, child rows)` of every row of `Vừa đóng`, in `snap.closed_rows` order.
pub fn closed_shape(snap: &Snapshot, panel: &PanelState) -> Vec<(bool, usize)> {
    snap.closed_rows
        .iter()
        .map(|r| match &r.procs {
            Some(p) => (panel.open_procs.contains(&r.id), p.row_count()),
            None => (false, 0),
        })
        .collect()
}

/// `(top, height)` of every row of the open `Vừa đóng` list, relative to its node: rows start under the title row.
fn row_geometry(rows: &[(bool, usize)]) -> Vec<(f64, f64)> {
    let mut y = CLOSED_ROW_H;
    rows.iter()
        .map(|(procs_open, n)| {
            let h = CLOSED_ITEM_H + if *procs_open { procs_height(*n) } else { 0.0 };
            y += h;
            (y - h, h)
        })
        .collect()
}

/// `(top, height)` of every row of `snap.closed_rows` while the list is open, relative to the node.
pub fn closed_rows(snap: &Snapshot, panel: &PanelState) -> Vec<(f64, f64)> {
    row_geometry(&closed_shape(snap, panel))
}

/// The `Vừa đóng · N` row, and one row per closed session (`rows` as `closed_shape`) while it is open, each with its
/// child rows when its process list is open.
pub fn closed_height(rows: &[(bool, usize)], open: bool) -> f64 {
    if rows.is_empty() {
        return 0.0;
    }
    if !open {
        return CLOSED_ROW_H;
    }
    row_geometry(rows)
        .last()
        .map_or(CLOSED_ROW_H, |(top, h)| top + h)
}

/// One row of `Chạy nền`: the name, and `folder · status` under it.
pub const BACKGROUND_ITEM_H: f64 = 44.0;

/// `(top, height)` of each of `n` `Chạy nền` rows, relative to the node: rows start under the title row.
pub fn background_rows(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            (
                CLOSED_ROW_H + i as f64 * BACKGROUND_ITEM_H,
                BACKGROUND_ITEM_H,
            )
        })
        .collect()
}

/// The `Chạy nền N` group: its title row and one row per background job; always open, absent with no job.
pub fn background_height(n_rows: usize) -> f64 {
    background_rows(n_rows)
        .last()
        .map_or(0.0, |(top, h)| top + h)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Head,
    Approval,
    /// The result of an approve/deny while the pending command is already gone.
    SentLine,
    Question,
    Reply,
    Todo,
    Activity,
    /// The inset list of every PR of `Session::prs`.
    Prs,
    /// The ticket buttons and the menu count.
    Chips,
    LinkList,
    Editor,
    /// The hairline, then the Chrome line and the process numbers; only with one of them.
    Footer,
    /// The open process list of a live card, under the footer: a row per command group, then `Claude và MCP`.
    Procs,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub block: Block,
    /// Relative to the card's top.
    pub y: f64,
    pub h: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardLayout {
    pub height: f64,
    /// The title height (one line at least), for the head block.
    pub title_h: f64,
    /// The height the title measures at `title_w`, before the one-line minimum.
    pub title_text_h: f64,
    /// Where the title may wrap: the text column less the right column and the new-mark sparkle.
    pub title_w: f64,
    /// The width of the process numbers at the right end of the footer; 0 without any.
    pub tail_w: f64,
    /// The parts of those numbers as `(text, colour, width)`; `SUFFIX_GAP` follows each.
    pub tail: Vec<(String, ThemeColor, f64)>,
    /// What `Block::Approval` shows, when the card has one.
    pub approval: Option<ApprovalLook>,
    pub blocks: Vec<Placed>,
}

impl CardLayout {
    pub fn find(&self, block: Block) -> Option<Placed> {
        self.blocks.iter().copied().find(|p| p.block == block)
    }
}

/// Space after each part of the process numbers, and the chevron at their end.
pub const SUFFIX_GAP: f64 = 6.0;
const SUFFIX_CHEVRON_W: f64 = 8.0;

/// The quiet process numbers of a live card's footer, as `(text, colour)` parts: `:5173 :8080` (`:5173 +2` from three
/// ports on, `2 lệnh nền` without ports), `2,6 GB` from `HEAVY_BYTES`, `CPU cao`. Empty when the session has nothing
/// worth showing.
pub fn procs_suffix(p: &SessionProcs) -> Vec<(String, ThemeColor)> {
    if !p.has_suffix() {
        return Vec::new();
    }
    let mut parts = Vec::new();
    let mut ports: Vec<u16> = p.commands.iter().flat_map(|g| g.ports.clone()).collect();
    ports.sort_unstable();
    ports.dedup();
    let first = match (ports.len(), p.commands.len()) {
        (0, 0) => None,
        (0, n) => Some(format!("{n} lệnh nền")),
        (1 | 2, _) => Some(
            ports
                .iter()
                .map(|port| format!(":{port}"))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        (n, _) => Some(format!(":{} +{}", ports[0], n - 1)),
    };
    if let Some(t) = first {
        parts.push((t, ThemeColor::TextSecondary));
    }
    if p.rss() >= HEAVY_BYTES {
        parts.push((format_bytes(p.rss()), ThemeColor::Orange));
    }
    if p.cpu_high() {
        parts.push(("CPU cao".to_string(), ThemeColor::Red));
    }
    parts
}

/// The parts of the process numbers with their widths, and the width of them all, chevron included; 0 without one.
fn measured_tail(
    p: Option<&SessionProcs>,
    m: &dyn TextMeasure,
) -> (Vec<(String, ThemeColor, f64)>, f64) {
    let parts: Vec<_> = p
        .map(procs_suffix)
        .unwrap_or_default()
        .into_iter()
        .map(|(t, color)| {
            let w = m.measure(&t, &SUB_FONT, f64::MAX / 4.0, 1).w.ceil();
            (t, color, w)
        })
        .collect();
    let width = if parts.is_empty() {
        0.0
    } else {
        parts.iter().map(|(_, _, w)| w + SUFFIX_GAP).sum::<f64>() + SUFFIX_CHEVRON_W
    };
    (parts, width)
}

/// The width the right column of session `id`'s card takes from its title line.
pub fn right_column_w(snap: &Snapshot, id: &str) -> f64 {
    if snap.outside_cmux.contains_key(id) {
        END_COLUMN
    } else {
        RIGHT_COLUMN
    }
}

pub fn card_layout(
    s: &Session,
    snap: &Snapshot,
    panel: &PanelState,
    m: &dyn TextMeasure,
) -> CardLayout {
    card_layout_with(s, snap, panel, m, mono_line_pitch(m))
}

/// `card_layout` with the `mono_line_pitch` already measured.
fn card_layout_with(
    s: &Session,
    snap: &Snapshot,
    panel: &PanelState,
    m: &dyn TextMeasure,
    pitch: f64,
) -> CardLayout {
    let new = snap.unseen.get(&s.id).is_some_and(|n| n.claude);
    let (tail, tail_w) = measured_tail(snap.procs.get(&s.id), m);
    let title_w = TEXT_W - right_column_w(snap, &s.id) - if new { SPARKLE_W } else { 0.0 };
    let title_text_h = m.measure(s.title(), &TITLE_FONT, title_w.max(40.0), 2).h;
    let title_h = (title_text_h + TITLE_PAD).max(TITLE_LINE_H);

    let mut blocks = Vec::new();
    let mut approval = None;
    let mut y = 0.0;
    let mut place = |block: Block, h: f64| {
        blocks.push(Placed { block, y, h });
        y += h;
    };
    place(Block::Head, head_height(title_h));
    let editing = panel.editing.as_ref().filter(|e| e.id == s.id);
    if let Some(q) = &s.question {
        place(
            Block::Question,
            question_height(q, question_state(s, q), other_open(s, panel)),
        );
    } else if let Some(look) = s
        .pending
        .as_ref()
        .filter(|_| s.is_permission_prompt())
        .map(|p| approval_look(p, snap, m, pitch))
    {
        let deny = editing.is_some_and(|e| e.kind == EditKind::Deny)
            && matches!(
                look,
                ApprovalLook::Command {
                    row: ApprovalRow::Buttons,
                    ..
                }
            );
        place(Block::Approval, look.height(deny));
        approval = Some(look);
    } else if s.pending.is_none() && snap.approval_send(&s.id).is_some() {
        place(Block::SentLine, sent_line_height());
    } else if let Some(reply) = s.last_reply.as_deref().filter(|_| s.is_finished()) {
        // Measured on what the view draws: markdown markers are gone.
        let shown: String = text::markdown_runs(reply)
            .into_iter()
            .map(|r| r.text)
            .collect();
        place(
            Block::Reply,
            reply_height(m.measure(&shown, &REPLY_FONT, TEXT_W, 2).h),
        );
    }
    if s.todo.is_some() {
        place(Block::Todo, TODO_GAP + SUB_H);
    }
    if s.activity.is_some() {
        place(Block::Activity, ACTIVITY_GAP + SUB_H);
    }
    if !s.prs.is_empty() {
        let g = pr_groups(s, snap);
        let open = panel.open_prs.contains(&s.id);
        place(Block::Prs, prs_height(g.rows.len(), g.done.len(), open));
    }
    if !s.menu.is_empty() {
        place(Block::Chips, CHIPS_H);
        if panel.open_menus.contains(&s.id) {
            place(Block::LinkList, link_list_height(s));
        }
    }
    if editing.is_some_and(|e| e.kind == EditKind::Reply) {
        place(Block::Editor, editor_height());
    }
    if snap.chrome_connected.contains(&s.id) || !tail.is_empty() {
        place(Block::Footer, FOOTER_H);
    }
    if let Some(p) = snap
        .procs
        .get(&s.id)
        .filter(|p| p.has_suffix() && panel.open_procs.contains(&s.id))
    {
        place(Block::Procs, procs_height(p.row_count()));
    }
    CardLayout {
        height: y + CARD_PAD_Y,
        title_h,
        title_text_h,
        title_w,
        tail_w,
        tail,
        approval,
        blocks,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Header {
        y: f64,
    },
    Section {
        section: Section,
        count: usize,
        y: f64,
    },
    Card {
        id: String,
        y: f64,
        layout: CardLayout,
    },
    Empty {
        y: f64,
    },
    /// The `Chạy nền` group.
    Background {
        y: f64,
        h: f64,
    },
    Closed {
        y: f64,
        h: f64,
    },
    /// Keyboard mode only.
    KeyHint {
        y: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExpandedLayout {
    /// Capped at `MAX_EXPANDED_HEIGHT`.
    pub size: Size,
    /// Everything laid out, uncapped.
    pub content_h: f64,
    pub items: Vec<Item>,
}

/// Every item of the expanded card with its position: header, per non-empty section its title and cards (touching),
/// the empty note when there is no session, the `Chạy nền` group, the `Vừa đóng` row.
pub fn expanded_layout(snap: &Snapshot, panel: &PanelState, m: &dyn TextMeasure) -> ExpandedLayout {
    let pitch = mono_line_pitch(m);
    let mut items = vec![Item::Header { y: PANEL_PAD }];
    let mut y = PANEL_PAD + header_height();
    if snap.sessions.is_empty() {
        items.push(Item::Empty { y });
        y += EMPTY_H;
    }
    for (section, ids) in snap.sections() {
        if ids.is_empty() {
            continue;
        }
        items.push(Item::Section {
            section,
            count: ids.len(),
            y,
        });
        y += section_title_height();
        for id in ids {
            let Some(s) = snap.sessions.iter().find(|s| s.id == id) else {
                continue;
            };
            let layout = card_layout_with(s, snap, panel, m, pitch);
            let h = layout.height;
            items.push(Item::Card { id, y, layout });
            y += h + CARD_GAP;
        }
    }
    let background = background_height(snap.background.len());
    if background > 0.0 {
        items.push(Item::Background { y, h: background });
        y += background;
    }
    let closed = closed_height(&closed_shape(snap, panel), panel.closed_open);
    if closed > 0.0 {
        items.push(Item::Closed { y, h: closed });
        y += closed;
    }
    if panel.keyboard {
        items.push(Item::KeyHint { y });
        y += KEY_HINT_H;
    }
    let content_h = y + PANEL_PAD;
    ExpandedLayout {
        size: Size::new(EXPANDED_WIDTH, content_h.min(MAX_EXPANDED_HEIGHT)),
        content_h,
        items,
    }
}

pub fn expanded_size(snap: &Snapshot, panel: &PanelState, m: &dyn TextMeasure) -> Size {
    expanded_layout(snap, panel, m).size
}

/// One group of the pill: the sparkle count, the red `Cần bạn` badge, the orange `Xong` and blue `Đang chạy` counts, and the
/// grey count of processes left over by closed sessions.
pub fn pill_groups(snap: &Snapshot) -> [usize; 5] {
    let sections = snap.sections();
    let n = |i: usize| sections[i].1.len();
    let new = snap
        .sessions
        .iter()
        .filter(|s| {
            snap.unseen
                .get(&s.id)
                .is_some_and(|m| m.claude || !m.prs.is_empty())
        })
        .count();
    [new, n(0), n(1), n(2), snap.leftover_count()]
}

pub const PILL_PAD: f64 = 14.0;
pub const PILL_GAP: f64 = 10.0;

/// Width of one digit of a pill count.
pub const PILL_DIGIT_W: f64 = 7.5;

/// Width of the pill group `index` (see `pill_groups`) as drawn: the sparkle, the `Cần bạn` badge or the dot, then the
/// digits of its count. It is the group's visible width, so the gap between groups is `PILL_GAP` everywhere.
pub fn pill_group_width(index: usize, count: usize) -> f64 {
    let digits = count.to_string().len() as f64;
    match index {
        0 => 18.0 + PILL_DIGIT_W * digits,
        1 if count < 10 => 18.0,
        1 => 18.0 + PILL_DIGIT_W * digits,
        _ => 7.0 + 5.0 + PILL_DIGIT_W * digits,
    }
}

/// Total width of the count groups of `snap` with `PILL_GAP` between them (0 without any).
pub fn groups_width(snap: &Snapshot) -> f64 {
    let widths: Vec<f64> = pill_groups(snap)
        .into_iter()
        .enumerate()
        .filter(|(_, n)| *n > 0)
        .map(|(i, n)| pill_group_width(i, n))
        .collect();
    match widths.len() {
        0 => 0.0,
        n => widths.iter().sum::<f64>() + PILL_GAP * (n - 1) as f64,
    }
}

/// The collapsed pill: padding and one group per non-zero count. Without any session the pill keeps `COLLAPSED.w` for its
/// idle text.
pub fn collapsed_width(snap: &Snapshot) -> f64 {
    let groups = groups_width(snap);
    if groups > 0.0 {
        2.0 * PILL_PAD + groups
    } else {
        COLLAPSED.w
    }
}

/// The size the panel shows: the pill, or the expanded card while `panel.expanded`.
pub fn panel_size(snap: &Snapshot, panel: &PanelState, m: &dyn TextMeasure) -> Size {
    if panel.expanded(snap.peeking) {
        expanded_size(snap, panel, m)
    } else {
        Size::new(collapsed_width(snap), PILL_HEIGHT)
    }
}
