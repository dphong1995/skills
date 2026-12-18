//! The `Chạy nền N` group: background jobs whose viewer is gone, always open, one row per job (`layout::background_rows`).
//! A row shows the name, `folder · status` under it, and the buttons `Mở lại` (`Target::AttachJob`) and `Tắt`
//! (`Target::StopJob`) on the right; each wears its own send state (`SendKind::Attach` / `SendKind::StopJob` of the row id).

use super::{Canvas, Ctx, section};
use crate::hits::Target;
use crate::theme;
use claude_sessions_core::layout::{
    BACKGROUND_ITEM_H, CARD_PAD_RIGHT, CARD_W, CLOSED_ROW_H, PANEL_PAD, background_rows,
};
use claude_sessions_core::scene::{Align, Node, Rect, ThemeColor};
use claude_sessions_core::store::{BackgroundRow, SendKey, SendKind};

const TEXT_PAD: f64 = 12.0;
const BUTTON_GAP: f64 = 6.0;
const LINE_H: f64 = 16.0;

/// The status of the job in words (`busy`, `idle`, `shell`, `waiting`); anything else as the CLI wrote it.
fn status_word(status: &str) -> &str {
    match status {
        "busy" => "đang chạy",
        "idle" => "đang chờ",
        "shell" => "chạy lệnh nền",
        "waiting" => "chờ duyệt",
        other => other,
    }
}

fn row(ctx: &Ctx, c: &mut Canvas, r: &BackgroundRow, y: f64) {
    let snap = ctx.view.snap;
    let now = ctx.view.now;
    let attach = snap.send_state(&SendKey::new(&r.id, SendKind::Attach), now);
    let stop = snap.send_state(&SendKey::new(&r.id, SendKind::StopJob), now);
    let right = CARD_W - CARD_PAD_RIGHT;
    let btn_y = y + (BACKGROUND_ITEM_H - theme::ROW_BUTTON) / 2.0;
    let mut x = right;
    for (label, state, target) in [
        ("Tắt", stop, Target::StopJob(r.id.clone())),
        ("Mở lại", attach, Target::AttachJob(r.id.clone())),
    ] {
        let w = ctx.button_w(label);
        x -= w;
        let rect = Rect::new(x, btn_y, w, theme::ROW_BUTTON);
        let clickable = c.button(
            rect,
            label,
            theme::solid(ThemeColor::Fill),
            theme::solid(ThemeColor::Text),
            state,
        );
        if clickable {
            c.hit(rect, target);
        }
        x -= BUTTON_GAP;
    }
    let text_w = (x - TEXT_PAD - BUTTON_GAP).max(0.0);
    let top = y + (BACKGROUND_ITEM_H - 2.0 * LINE_H) / 2.0;
    let name = if r.name.is_empty() {
        &r.folder
    } else {
        &r.name
    };
    c.label(
        Rect::new(TEXT_PAD, top, text_w, LINE_H),
        name,
        theme::ROW_FONT,
        theme::solid(ThemeColor::Text),
        Align::Left,
    );
    c.label(
        Rect::new(TEXT_PAD, top + LINE_H, text_w, LINE_H),
        &format!("{} · {}", r.folder, status_word(&r.status)),
        theme::META_FONT,
        theme::solid(ThemeColor::TextFaint),
        Align::Left,
    );
}

pub fn node(ctx: &mut Ctx, y: f64, h: f64) -> Node {
    let snap = ctx.view.snap;
    let mut c = Canvas::default();
    section::draw_title(
        ctx,
        &mut c,
        section::LABEL_X,
        CLOSED_ROW_H,
        "Chạy nền",
        snap.background.len(),
    );
    c.group_box(h);
    for (i, (r, (ry, _))) in snap
        .background
        .iter()
        .zip(background_rows(snap.background.len()))
        .enumerate()
    {
        if i > 0 {
            c.group_separator(ry);
        }
        row(ctx, &mut c, r, ry);
    }
    ctx.node("background", Rect::new(PANEL_PAD, y, CARD_W, h), c)
}
