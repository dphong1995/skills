//! One session row of an inset grouped list: status glyph, title, the place line (state word, repo and branch, `wt` tag,
//! agents), reply / task / activity lines, the footer (the Chrome line and the process numbers) and the right column (the
//! time, replaced by `Trả lời` / `Dừng` while the row is hovered or selected; a session outside cmux has the end control
//! `✕` there instead). Rows of one section are drawn as one rounded group, each row knowing its place in it. Blocks
//! (approval, question, PR rows, chips) are drawn by their own modules at the rect `card_layout` placed them.

use super::{Canvas, Ctx, RowPos, approval, chips, pr_row, proc_row, question};
use crate::hits::{Target, is_armed};
use crate::theme;
use claude_sessions_core::git_branch::WorkPlace;
use claude_sessions_core::layout::{
    ACTIVITY_GAP, BLOCK_GAP, Block, CARD_INSET, CARD_PAD_RIGHT, CARD_PAD_Y, CARD_W, CLOSED_CHILD_H,
    CardLayout, FIELD_H, FOOTER_GAP, FOOTER_PAD, FOOTER_RULE_H, PANEL_PAD, PLACE_GAP, REPLY_GAP,
    SPARKLE_W, SUB_H, SUFFIX_GAP, TEXT_W, TODO_GAP, state_label,
};
use claude_sessions_core::procs::GroupKind;
use claude_sessions_core::scene::{Align, Node, Rect, ThemeColor, Weight};
use claude_sessions_core::store::{SendKey, SendKind, Session};
use claude_sessions_core::text;

/// In the footer while the session is connected to Chrome.
const CHROME_LINE: &str = "✓ Phiên này đang dùng Chrome";
/// Least space between the Chrome line and the process numbers.
const FOOTER_SPACE: f64 = 8.0;
/// The `wt` tag: the space before it, the space beside its letters and its height.
const TAG_GAP: f64 = 6.0;
const TAG_PAD: f64 = 5.0;
pub const TAG_H: f64 = 14.0;

pub fn key(id: &str) -> String {
    format!("card-{id}")
}

/// `repo · branch`, or the repo alone without a branch.
fn repo_branch(s: &Session) -> String {
    let mut t = s.folder();
    if let Some(b) = s.branch.as_deref().filter(|b| !b.is_empty()) {
        t.push_str(" · ");
        t.push_str(b);
    }
    t
}

/// `repo · branch (wt:worktree)`: where the session works.
fn work_place(s: &Session) -> String {
    let mut t = repo_branch(s);
    if let Some(w) = s.place.as_ref().and_then(|p| p.worktree.as_deref()) {
        t.push_str(&format!(" (wt:{w})"));
    }
    t
}

/// Whether the worktree is shown as the `wt` tag instead of by name.
fn tagged(s: &Session) -> bool {
    s.place
        .as_ref()
        .is_some_and(WorkPlace::worktree_repeats_branch)
}

/// The text of the place line that may be cut: `work_place` without a worktree the `wt` tag stands for.
pub fn place_text(s: &Session) -> String {
    if tagged(s) {
        repo_branch(s)
    } else {
        work_place(s)
    }
}

pub fn node(ctx: &mut Ctx, s: &Session, y: f64, layout: &CardLayout, pos: RowPos) -> Node {
    let view = ctx.view;
    let (snap, panel) = (view.snap, view.panel);
    let mut c = Canvas::default();
    let fresh = snap.unseen.get(&s.id).is_some_and(|m| m.claude);
    let selected = panel.keyboard && panel.selected.as_deref() == Some(&s.id);
    let hovered = panel.hovered_row.as_deref() == Some(&s.id);
    c.row_shape(CARD_W, layout.height, pos, theme::solid(ThemeColor::Group));
    if hovered {
        c.row_shape(
            CARD_W,
            layout.height,
            pos,
            theme::solid(ThemeColor::RowHover),
        );
    }
    if fresh {
        c.row_shape(CARD_W, layout.height, pos, theme::card_fresh_fill());
    }
    if !pos.first {
        c.hairline(CARD_INSET, 0.0, CARD_W - CARD_INSET);
    }
    if selected {
        c.rrect(
            Rect::new(1.5, 1.5, CARD_W - 3.0, layout.height - 3.0),
            theme::GROUP_RADIUS - 2.0,
            None,
            Some(theme::selection_ring()),
        );
    }

    // Status glyph; a running row shows the spinner instead.
    let icon = Rect::new(10.0, CARD_PAD_Y, theme::ICON, theme::ICON);
    if s.color_status() == "busy" && !s.waits_in_background() {
        c.spinner = Some(icon);
    } else {
        // A solid circle with the plain glyph on it: the hierarchical `.circle.fill` symbols draw their glyph dim.
        let glyph = theme::status_symbol(s).trim_end_matches(".circle.fill");
        c.rrect(icon, theme::ICON / 2.0, Some(theme::status_color(s)), None);
        c.symbol(
            glyph,
            Rect::new(icon.x + 5.0, icon.y + 5.0, icon.w - 10.0, icon.h - 10.0),
            theme::solid(ThemeColor::White),
            Weight::Bold,
        );
    }

    // Title, new mark.
    let mut tx = CARD_INSET;
    if fresh {
        c.symbol(
            "sparkle",
            Rect::new(tx, CARD_PAD_Y + 4.0, 12.0, 12.0),
            theme::solid(ThemeColor::Yellow),
            Weight::Bold,
        );
        tx += SPARKLE_W;
    }
    let text_h = layout.title_text_h.min(layout.title_h);
    let title_top = CARD_PAD_Y + ((layout.title_h - text_h) / 2.0).floor();
    let title = Rect::new(tx, title_top, layout.title_w, text_h);
    c.text(
        title,
        s.title(),
        theme::TITLE_FONT,
        theme::solid(ThemeColor::Text),
        2,
        Align::Left,
    );
    // The original prompt, else the whole title when two lines cut it.
    if let Some(tip) = s.title_tip() {
        c.tip(title, tip);
    } else {
        // `title_text_h` is the height of at most two lines: taller unlimited means the title is cut.
        let full = view
            .measure
            .measure(s.title(), &theme::TITLE_FONT, layout.title_w, 0);
        if full.h > layout.title_text_h {
            c.tip(title, s.title());
        }
    }

    place_line(ctx, &mut c, s, CARD_PAD_Y + layout.title_h + PLACE_GAP);

    for p in &layout.blocks {
        let block = Rect::new(0.0, p.y, CARD_W, p.h);
        match p.block {
            Block::Head => {}
            Block::Approval => approval::draw(ctx, &mut c, s, block, layout.approval),
            Block::SentLine => {
                if let Some(state) = view.snap.approval_send(&s.id) {
                    c.sent_line(
                        Rect::new(CARD_INSET, p.y + 4.0, TEXT_W, 16.0),
                        state,
                        Align::Left,
                    );
                }
            }
            Block::Question => question::draw(ctx, &mut c, s, block),
            Block::Reply => {
                if let Some(reply) = s.last_reply.as_deref() {
                    c.rich(
                        Rect::new(CARD_INSET, p.y + REPLY_GAP, TEXT_W, p.h - REPLY_GAP),
                        text::markdown_runs(reply),
                        theme::REPLY_FONT,
                        theme::tint(ThemeColor::Text, 0.85),
                        2,
                        Align::Left,
                    );
                }
            }
            Block::Todo => {
                if let Some(todo) = &s.todo {
                    let line = Rect::new(CARD_INSET, p.y + TODO_GAP, TEXT_W, SUB_H);
                    let track = Rect::new(line.x, line.y + (SUB_H - 4.0) / 2.0, 56.0, 4.0);
                    c.rrect(track, 2.0, Some(theme::solid(ThemeColor::Fill)), None);
                    let done = if todo.total == 0 {
                        0.0
                    } else {
                        todo.done as f64 / todo.total as f64
                    };
                    if done > 0.0 {
                        c.rrect(
                            Rect::new(track.x, track.y, track.w * done.min(1.0), 4.0),
                            2.0,
                            Some(theme::solid(ThemeColor::Blue)),
                            None,
                        );
                    }
                    c.text(
                        Rect::new(line.x + 64.0, line.y, line.w - 64.0, SUB_H),
                        &todo.label(),
                        theme::META_FONT,
                        theme::solid(ThemeColor::TextSecondary),
                        1,
                        Align::Left,
                    );
                }
            }
            Block::Activity => {
                if let Some(a) = s.activity.as_deref() {
                    c.text(
                        Rect::new(CARD_INSET, p.y + ACTIVITY_GAP, TEXT_W, SUB_H),
                        a,
                        theme::META_MONO_FONT,
                        theme::solid(ThemeColor::TextSecondary),
                        1,
                        Align::Left,
                    );
                }
            }
            Block::Procs => {
                if let Some(procs) = view.snap.procs.get(&s.id) {
                    for (i, g) in procs.groups().enumerate() {
                        let live = g.kind == GroupKind::ClaudeAndMcp;
                        proc_row::draw(
                            ctx,
                            &mut c,
                            g,
                            p.y + i as f64 * CLOSED_CHILD_H,
                            CARD_INSET,
                            &s.id,
                            live,
                        );
                    }
                }
            }
            Block::Prs => pr_row::draw(ctx, &mut c, s, block),
            Block::Chips => chips::draw_chips(ctx, &mut c, s, block),
            Block::LinkList => chips::draw_link_list(ctx, &mut c, s, block),
            Block::Editor => reply_editor(&mut c, s, ctx, p.y),
            Block::Footer => footer(ctx, &mut c, s, layout, p.y),
        }
    }

    right_column(ctx, &mut c, s, hovered || selected, title_top);
    // The row body last: controls above come first in hit order.
    c.hit(
        Rect::new(0.0, 0.0, CARD_W, layout.height),
        Target::Jump(s.id.clone()),
    );
    ctx.node(
        &key(&s.id),
        Rect::new(PANEL_PAD, y, CARD_W, layout.height),
        c,
    )
}

/// The state word in its colour, then `· repo · branch`, the `wt` tag or `(wt:name)`, and ` · N agent`, on the line at
/// `y`. Only the place is cut: the agent count and then the tag are each drawn whole, or not at all when the state word
/// leaves them no room.
fn place_line(ctx: &Ctx, c: &mut Canvas, s: &Session, y: f64) {
    let right = CARD_INSET + TEXT_W;
    let label = state_label(s);
    let mut word = Rect::new(CARD_INSET, y, 0.0, SUB_H);
    let mut x = CARD_INSET;
    if !label.is_empty() {
        let w = ctx.text_w(&label, &theme::SUB_EM_FONT).ceil();
        word.w = w.min(TEXT_W);
        c.text(
            word,
            &label,
            theme::SUB_EM_FONT,
            theme::status_color(s),
            1,
            Align::Left,
        );
        x += w + 4.0;
    }
    let rest = if label.is_empty() {
        place_text(s)
    } else {
        format!("· {}", place_text(s))
    };
    let room = right - x;
    let agents = (s.agent_count() > 0)
        .then(|| format!(" · {} agent", s.agent_count()))
        .map(|t| {
            let w = ctx.text_w(&t, &theme::SUB_FONT).ceil();
            (t, w)
        })
        .filter(|(_, w)| *w <= room);
    let mut kept = agents.as_ref().map_or(0.0, |(_, w)| *w);
    let tag_w = tagged(s).then(|| ctx.text_w("wt", &theme::TAG_FONT).ceil() + 2.0 * TAG_PAD);
    let tag_fit = tag_w.filter(|w| kept + TAG_GAP + w <= room);
    kept += tag_fit.map_or(0.0, |w| TAG_GAP + w);
    let full = ctx.text_w(&rest, &theme::SUB_FONT).ceil();
    let avail = room - kept;
    let rest_w = full.min(avail).max(0.0);
    // AppKit reads a zero width as no limit: `Canvas::text` drops it.
    c.text(
        Rect::new(x, y, rest_w, SUB_H),
        &rest,
        theme::SUB_FONT,
        theme::solid(ThemeColor::TextSecondary),
        1,
        Align::Left,
    );
    let mut end = x + rest_w;
    if let Some(w) = tag_fit {
        end = wt_tag(c, end + TAG_GAP, y, w);
    }
    if full > rest_w || tag_w.is_some() {
        // A state word that leaves no room for the place carries its tooltip.
        let over = if end > x {
            Rect::new(x, y, end - x, SUB_H)
        } else {
            word
        };
        c.tip(over, &work_place(s));
    }
    if let Some((agents, w)) = agents {
        let rect = Rect::new(end, y, w, SUB_H);
        c.text(
            rect,
            &agents,
            theme::SUB_FONT,
            theme::solid(ThemeColor::TextSecondary),
            1,
            Align::Left,
        );
        // The tail lists the running agents.
        c.tip(rect, &s.agents.join("\n"));
    }
}

/// The `wt` tag `w` wide at `x` on the place line at `y`. Returns its right edge.
fn wt_tag(c: &mut Canvas, x: f64, y: f64, w: f64) -> f64 {
    let tag = Rect::new(x, y + 1.0, w, TAG_H);
    c.rrect(
        tag,
        theme::TAG_RADIUS,
        Some(theme::solid(ThemeColor::Fill)),
        None,
    );
    // Half a point under the tag's top: the smaller font then sits on the line's baseline.
    c.text(
        Rect::new(tag.x, y + 1.5, tag.w, 12.0),
        "wt",
        theme::TAG_FONT,
        theme::solid(ThemeColor::TextSecondary),
        1,
        Align::Center,
    );
    tag.max_x()
}

/// The footer placed at `y`: a hairline, then the Chrome line at the left and the process numbers at the right, ending in
/// the chevron that opens the process list.
fn footer(ctx: &Ctx, c: &mut Canvas, s: &Session, layout: &CardLayout, y: f64) {
    let view = ctx.view;
    // A 1 pt line by design: `Canvas::hairline` is 0.5 pt.
    c.rrect(
        Rect::new(CARD_INSET, y + FOOTER_GAP, TEXT_W, FOOTER_RULE_H),
        0.0,
        Some(theme::solid(ThemeColor::Separator)),
        None,
    );
    let line = y + FOOTER_GAP + FOOTER_RULE_H + FOOTER_PAD;
    if view.snap.chrome_connected.contains(&s.id) {
        let numbers = if layout.tail.is_empty() {
            0.0
        } else {
            layout.tail_w + FOOTER_SPACE
        };
        c.text(
            Rect::new(CARD_INSET, line, TEXT_W - numbers, SUB_H),
            CHROME_LINE,
            theme::SUB_FONT,
            theme::solid(ThemeColor::Green),
            1,
            Align::Left,
        );
    }
    if layout.tail.is_empty() {
        return;
    }
    let start = CARD_INSET + TEXT_W - layout.tail_w;
    let mut x = start;
    for (text, color, w) in &layout.tail {
        c.text(
            Rect::new(x, line, *w, SUB_H),
            text,
            theme::SUB_FONT,
            theme::solid(*color),
            1,
            Align::Left,
        );
        x += w + SUFFIX_GAP;
    }
    let open = view.panel.open_procs.contains(&s.id);
    c.symbol(
        if open {
            "chevron.down"
        } else {
            "chevron.right"
        },
        Rect::new(x, line + 3.0, 8.0, 9.0),
        theme::solid(ThemeColor::TextSecondary),
        Weight::Bold,
    );
    c.hit(
        Rect::new(start - 2.0, line - 2.0, layout.tail_w + 2.0, SUB_H + 4.0),
        Target::ToggleProcs(s.id.clone()),
    );
}

/// The reply field with the round send button inside it, whose face shows the send state.
fn reply_editor(c: &mut Canvas, s: &Session, ctx: &Ctx, y: f64) {
    let state = ctx
        .view
        .snap
        .send_state(&SendKey::new(&s.id, SendKind::Reply), ctx.view.now);
    let capsule = Rect::new(CARD_INSET, y + BLOCK_GAP, TEXT_W, FIELD_H);
    c.field(
        format!("reply-{}", s.id),
        capsule,
        "Nhắn cho Claude…",
        String::new(),
        true,
    );
    if let Some(btn) = c.round_send(capsule, state) {
        c.hit(btn, Target::ReplySend(s.id.clone()));
    }
}

/// The right end of the title line: the time, replaced while the row is `active` (hovered or keyboard-selected) by the
/// quick button, `Trả lời` on a finished row and `Dừng` on a running one. An armed `Dừng` is the red capsule `Dừng?` and
/// stays until it lapses; a send in flight or done shows its face there whether or not the row is active. A session outside
/// cmux has the end control there instead, in every state.
fn right_column(ctx: &Ctx, c: &mut Canvas, s: &Session, active: bool, title_top: f64) {
    let (snap, panel, now) = (ctx.view.snap, ctx.view.panel, ctx.view.now);
    let right = CARD_W - CARD_PAD_RIGHT;
    if snap.outside_cmux.contains_key(&s.id) {
        end_column(ctx, c, s, active, title_top);
        return;
    }
    let quick = if s.can_ask_claude() {
        Some(("arrowshape.turn.up.left", Target::Reply(s.id.clone())))
    } else if s.shown_status() == "busy" {
        Some(("stop.fill", Target::Stop(s.id.clone())))
    } else {
        None
    };
    let slot = quick.as_ref().and_then(|_| {
        snap.send_state(&SendKey::new(&s.id, SendKind::Reply), now)
            .or_else(|| snap.send_state(&SendKey::new(&s.id, SendKind::Stop), now))
    });
    let in_cmux = !snap.surface_misses.contains(&s.id);
    let tip = if !in_cmux {
        "Chỉ dùng được trong cmux"
    } else if s.can_ask_claude() {
        "Trả lời…"
    } else {
        "Dừng (bấm hai lần)"
    };
    let armed = s.shown_status() == "busy" && is_armed(&panel.stop_armed, &s.id, now);
    if let Some((_, target)) = &quick
        && armed
        && slot.is_none()
    {
        // The capsule takes the place of the time, inside the right column the title leaves free.
        let rect = proc_row::capsule(
            ctx,
            c,
            (right, CARD_PAD_Y),
            "Dừng?",
            ThemeColor::Red,
            ThemeColor::White,
        );
        c.tip(rect, tip);
        if in_cmux {
            c.hit(rect, target.clone());
        }
        return;
    }
    let Some((symbol, target)) = quick.filter(|_| active || slot.is_some()) else {
        time_label(ctx, c, s, title_top);
        return;
    };
    let rect = Rect::new(
        right - theme::ROW_BUTTON,
        CARD_PAD_Y,
        theme::ROW_BUTTON,
        theme::ROW_BUTTON,
    );
    if slot.is_none() {
        c.capsule(rect, Some(theme::solid(ThemeColor::Fill)));
    }
    let mut color = theme::solid(ThemeColor::TextSecondary);
    if !in_cmux {
        color = theme::tint(ThemeColor::TextSecondary, 0.4);
    }
    c.tip(rect, tip);
    let clickable = c.send_glyph(rect, slot, symbol, color);
    if clickable && in_cmux {
        c.hit(rect, target);
    }
}

/// The time, at the right end of the title and on the baseline of its first line, whose top is `title_top`.
fn time_label(ctx: &Ctx, c: &mut Canvas, s: &Session, title_top: f64) {
    let time = text::elapsed(s.since, ctx.view.now);
    let w = ctx.text_w(&time, &theme::TIME_FONT).ceil();
    c.text(
        Rect::new(CARD_W - CARD_PAD_RIGHT - w, title_top + 2.0, w, 13.0),
        &time,
        theme::TIME_FONT,
        theme::solid(ThemeColor::TextFaint),
        1,
        Align::Right,
    );
}

/// The right column of a session outside cmux: the time, replaced by `✕` while the row is `active` and by the other faces
/// of the kill control in every state.
fn end_column(ctx: &Ctx, c: &mut Canvas, s: &Session, active: bool, title_top: f64) {
    let place = proc_row::KillPlace {
        top: CARD_PAD_Y,
        word: "Tắt?",
        tip: "Tắt session (bấm hai lần)",
        active,
    };
    let key = format!("end:{}", s.id);
    if !proc_row::kill_faces(ctx, c, (&s.id, &key), place) && !active {
        time_label(ctx, c, s, title_top);
    }
}
