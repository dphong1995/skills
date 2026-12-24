//! One session row of an inset grouped list: status glyph, title (with the process tail at its right), the state word and
//! folder line, reply / task / activity lines and the right column (time, and `Trả lời` / `Dừng` while the row is hovered
//! or selected; a session outside cmux has the end control `✕` there instead). Rows of one section are drawn as one rounded
//! group, each row knowing its place in it. Blocks (approval, question, PR rows, chips) are drawn by their own modules at
//! the rect `card_layout` placed them.

use super::{Canvas, Ctx, RowPos, approval, chips, pr_row, proc_row, question};
use crate::hits::{Target, is_armed};
use crate::theme;
use claude_sessions_core::layout::{
    BLOCK_GAP, Block, CARD_INSET, CARD_PAD_RIGHT, CARD_PAD_Y, CARD_W, CLOSED_CHILD_H, CardLayout,
    FIELD_H, PANEL_PAD, REPLY_GAP, SPARKLE_W, SUB_H, SUFFIX_GAP, TEXT_W, TITLE_LINE_H,
    right_column_w, state_label,
};
use claude_sessions_core::procs::GroupKind;
use claude_sessions_core::scene::{Align, Node, Rect, ThemeColor, Weight};
use claude_sessions_core::store::{SendKey, SendKind, Session};
use claude_sessions_core::text;

/// Under the folder line while the session is connected to Chrome.
const CHROME_LINE: &str = "✓ Phiên này đang dùng Chrome";

pub fn key(id: &str) -> String {
    format!("card-{id}")
}

/// `folder · branch (wt:worktree)`: where the session works.
fn work_place(s: &Session) -> String {
    let mut t = s.folder();
    if let Some(b) = s.branch.as_deref().filter(|b| !b.is_empty()) {
        t.push_str(" · ");
        t.push_str(b);
    }
    if let Some(w) = s.place.as_ref().and_then(|p| p.worktree.as_deref()) {
        t.push_str(&format!(" (wt:{w})"));
    }
    t
}

/// `work_place`, plus the running agent count.
pub fn subtitle(s: &Session) -> String {
    let mut t = work_place(s);
    match s.agent_count() {
        0 => {}
        n => t.push_str(&format!(" · {n} agent")),
    }
    t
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
    c.text(
        Rect::new(
            tx,
            CARD_PAD_Y + ((layout.title_h - text_h) / 2.0).floor(),
            layout.title_w,
            text_h,
        ),
        s.title(),
        theme::TITLE_FONT,
        theme::solid(ThemeColor::Text),
        2,
        Align::Left,
    );

    process_tail(ctx, &mut c, s, layout);

    // The folder line: the state word in its colour, then `· folder · branch`. It takes the whole text column: the quick
    // button and its capsule end where the title line does.
    let sub = Rect::new(CARD_INSET, CARD_PAD_Y + layout.title_h, TEXT_W, SUB_H);
    let label = state_label(s);
    let mut word = sub;
    let (rest_x, rest) = if label.is_empty() {
        (sub.x, subtitle(s))
    } else {
        let w = ctx.text_w(&label, &theme::SUB_EM_FONT).ceil();
        word.w = w.min(sub.w);
        c.text(
            word,
            &label,
            theme::SUB_EM_FONT,
            theme::status_color(s),
            1,
            Align::Left,
        );
        (sub.x + w + 4.0, format!("· {}", subtitle(s)))
    };
    let rest_w = (sub.x + sub.w - rest_x).max(0.0);
    // AppKit reads a zero width as no limit.
    if rest_w > 0.0 {
        c.text(
            Rect::new(rest_x, sub.y, rest_w, SUB_H),
            &rest,
            theme::SUB_FONT,
            theme::solid(ThemeColor::TextSecondary),
            1,
            Align::Left,
        );
    }
    let full = ctx.text_w(&rest, &theme::SUB_FONT);
    // Where the folder tooltip ends: the agent count's own tooltip wins where it is visible.
    let mut place_end = rest_x + rest_w;
    if s.agent_count() > 0 {
        // The ` · N agent` tail lists the running agents.
        let tail = ctx.text_w(&format!(" · {} agent", s.agent_count()), &theme::SUB_FONT);
        let end = (rest_x + full).min(rest_x + rest_w);
        let from = (rest_x + full - tail).min(rest_x + rest_w);
        c.tip(
            Rect::new(from, sub.y, end - from, sub.h),
            &s.agents.join("\n"),
        );
        place_end = from;
    }
    if full > rest_w {
        // A state word that leaves no room for the folder carries its tooltip.
        let place = if rest_w > 0.0 {
            Rect::new(rest_x, sub.y, place_end - rest_x, sub.h)
        } else {
            word
        };
        c.tip(place, &work_place(s));
    }

    if snap.chrome_connected.contains(&s.id) {
        c.text(
            Rect::new(sub.x, sub.y + SUB_H, sub.w, SUB_H),
            CHROME_LINE,
            theme::SUB_EM_FONT,
            theme::solid(ThemeColor::Green),
            1,
            Align::Left,
        );
    }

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
                    // The line sits 7 pt under what is above it.
                    let line = Rect::new(CARD_INSET, p.y + 7.0, TEXT_W, SUB_H);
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
                    let line = Rect::new(CARD_INSET, p.y + 7.0, TEXT_W, SUB_H);
                    c.symbol(
                        "chevron.right",
                        Rect::new(line.x, line.y + 3.0, 8.0, 9.0),
                        theme::solid(ThemeColor::TextSecondary),
                        Weight::Bold,
                    );
                    c.text(
                        Rect::new(line.x + 14.0, line.y, line.w - 14.0, SUB_H),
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
        }
    }

    right_column(ctx, &mut c, s, hovered || selected);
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

/// The process tail at the right end of the first title line, before the right column: its parts, then the chevron that
/// opens the process list.
fn process_tail(ctx: &Ctx, c: &mut Canvas, s: &Session, layout: &CardLayout) {
    let view = ctx.view;
    if layout.tail.is_empty() {
        return;
    }
    // On the baseline of the title's first line.
    let y = CARD_PAD_Y
        + ((layout.title_h - layout.title_text_h.min(layout.title_h)) / 2.0).floor()
        + 1.0;
    let start = CARD_INSET + TEXT_W - right_column_w(view.snap, &s.id) - layout.tail_w;
    let mut x = start;
    for (text, color, w) in &layout.tail {
        c.text(
            Rect::new(x, y, *w, SUB_H),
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
        Rect::new(x - 1.0, y + 3.0, 8.0, 9.0),
        theme::solid(ThemeColor::TextSecondary),
        Weight::Bold,
    );
    c.hit(
        Rect::new(start - 2.0, y - 2.0, layout.tail_w + 2.0, SUB_H + 4.0),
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

/// The time at the right end of the title line and, while the row is `active` (hovered or keyboard-selected), the quick
/// button before it: `Trả lời` on a finished row, `Dừng` on a running one. An armed `Dừng` is the red capsule `Dừng?`, in the
/// time's place, and stays until it lapses; a send in flight or done shows its face on the button whether or not the row is
/// active. A session outside cmux has the end control there instead, in every state.
fn right_column(ctx: &Ctx, c: &mut Canvas, s: &Session, active: bool) {
    let (snap, panel, now) = (ctx.view.snap, ctx.view.panel, ctx.view.now);
    let right = CARD_W - CARD_PAD_RIGHT;
    if snap.outside_cmux.contains_key(&s.id) {
        end_column(ctx, c, s, active);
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
    let (time, time_w) = time_text(ctx, s);
    time_label(c, &time, time_w);
    let Some((symbol, target)) = quick else {
        return;
    };
    if !(active || slot.is_some()) {
        return;
    }
    let rect = Rect::new(
        right - time_w - 6.0 - theme::ROW_BUTTON,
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

/// The time of the title line and its width.
fn time_text(ctx: &Ctx, s: &Session) -> (String, f64) {
    let time = text::elapsed(s.since, ctx.view.now);
    let w = ctx.text_w(&time, &theme::TIME_FONT).ceil();
    (time, w)
}

/// Draws `time`, `w` wide, at the right end of the title line.
fn time_label(c: &mut Canvas, time: &str, w: f64) {
    c.label(
        Rect::new(CARD_W - CARD_PAD_RIGHT - w, CARD_PAD_Y, w, TITLE_LINE_H),
        time,
        theme::TIME_FONT,
        theme::solid(ThemeColor::TextFaint),
        Align::Right,
    );
}

/// The right column of a session outside cmux: the time, with `✕` before it while the row is `active`; the other faces of the
/// kill control take the time's place.
fn end_column(ctx: &Ctx, c: &mut Canvas, s: &Session, active: bool) {
    let (time, time_w) = time_text(ctx, s);
    let place = proc_row::KillPlace {
        top: CARD_PAD_Y,
        idle_right: CARD_W - CARD_PAD_RIGHT - time_w - 6.0,
        word: "Tắt?",
        tip: "Tắt session (bấm hai lần)",
        active,
    };
    let key = format!("end:{}", s.id);
    if !proc_row::kill_faces(ctx, c, (&s.id, &key), place) {
        time_label(c, &time, time_w);
    }
}
