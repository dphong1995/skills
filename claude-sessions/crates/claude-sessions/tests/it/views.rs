use crate::support::{FakeMeasure, snapshot};
use claude_sessions::hits::{Click, ClickEnv, PanelChange, Target};
use claude_sessions::theme;
use claude_sessions::views::{Built, Canvas, View, build, card};
use claude_sessions_core::feed::{BlockState, FeedItem, FeedOption, FeedQuestion};
use claude_sessions_core::git_branch::WorkPlace;
use claude_sessions_core::layout::{self, expanded_layout, expanded_size};
use claude_sessions_core::panel_state::PanelState;
use claude_sessions_core::procs::{GroupKind, ProcGroup, SessionProcs};
use claude_sessions_core::scene::{Align, DrawCmd, Material, Node, Scene, ThemeColor};
use claude_sessions_core::store::{
    Action, BackgroundRow, ClosedRow, SendKey, SendKind, SendState, Session, Snapshot,
};
use claude_sessions_core::transcript::{Pending, PendingState};
use std::time::{Duration, SystemTime};

fn approval(id: &str) -> Session {
    let mut s = Session::new(id, id, "/work/repo", "waiting");
    s.waiting_for = Some("permission prompt".into());
    s.pending = Some(PendingState::One(Pending {
        tool_id: "t1".into(),
        tool: "Bash".into(),
        text: "git status".into(),
    }));
    s
}

fn question(id: &str) -> Session {
    let mut s = Session::new(id, id, "/work/ocr", "waiting");
    s.question = Some(FeedQuestion {
        request_id: "R1".into(),
        created_at: SystemTime::now(),
        session_id: Some(id.into()),
        questions: vec![FeedItem {
            prompt: "Cache?".into(),
            header: None,
            multi_select: false,
            options: vec![FeedOption {
                id: "o1".into(),
                label: "Redis".into(),
                description: None,
            }],
        }],
    });
    s.question_live = true;
    s.block = Some(BlockState::Form);
    s
}

fn finished(id: &str) -> Session {
    let mut s = Session::new(id, id, "/work/front", "idle");
    s.last_reply = Some("Đã sửa xong".into());
    s.branch = Some("main".into());
    s
}

fn busy(id: &str) -> Session {
    let mut s = Session::new(id, id, "/work/v2", "busy");
    s.activity = Some("Bash npm test".into());
    s.todo = Some(claude_sessions_core::tasks::Todo {
        done: 3,
        total: 5,
        current: Some("auth".into()),
    });
    s
}

fn background(id: &str) -> Session {
    let mut s = Session::new(id, id, "/work/skills", "busy");
    s.background_agents = Some(2);
    s
}

/// One of each: needs-you (approval, question), done, running (busy, waiting on background agents).
fn mixed() -> (Snapshot, PanelState) {
    let snap = snapshot(vec![
        busy("run"),
        finished("done"),
        approval("appr"),
        background("bg"),
        question("ask"),
    ]);
    let mut panel = PanelState::new();
    panel.hovering = true;
    (snap, panel)
}

fn render(snap: &Snapshot, panel: &PanelState) -> Built {
    let clock = |_: SystemTime| "14:30".to_string();
    build(&View {
        snap,
        panel,
        measure: &FakeMeasure,
        now: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000),
        clock: &clock,
    })
}

fn card_keys(scene: &Scene) -> Vec<&str> {
    scene
        .nodes
        .iter()
        .filter(|n| n.key.0.starts_with("card-"))
        .map(|n| n.key.0.as_str())
        .collect()
}

fn texts(node: &Node) -> Vec<&str> {
    node.cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .chain(node.cmds.iter().filter_map(|c| match c {
            DrawCmd::Rich { runs, .. } => Some(runs[0].text.as_str()),
            _ => None,
        }))
        .collect()
}

fn symbols(node: &Node) -> Vec<&str> {
    node.cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Symbol { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

fn card<'a>(scene: &'a Scene, id: &str) -> &'a Node {
    scene
        .nodes
        .iter()
        .find(|n| n.key.0 == format!("card-{id}"))
        .unwrap()
}

/// The hits of a card, with their targets.
fn hits_of<'a>(b: &'a Built, node: &'a Node) -> Vec<(GRect, &'a Target)> {
    node.hits
        .iter()
        .map(|h| (h.rect, b.targets.get(h.id).unwrap()))
        .collect()
}

fn targets(b: &Built, node: &Node) -> Vec<Target> {
    hits_of(b, node)
        .into_iter()
        .map(|(_, t)| t.clone())
        .collect()
}

#[test]
fn one_node_per_card_in_sections_order_with_stable_keys() {
    let (snap, panel) = mixed();
    let built = render(&snap, &panel);
    let want: Vec<String> = snap
        .sections()
        .into_iter()
        .flat_map(|(_, ids)| ids)
        .map(|id| format!("card-{id}"))
        .collect();
    assert_eq!(card_keys(&built.scene), want);
    assert_eq!(
        want,
        ["card-appr", "card-ask", "card-done", "card-run", "card-bg"]
    );
    let mut keys: Vec<_> = built.scene.nodes.iter().map(|n| &n.key).collect();
    keys.sort_by(|a, b| a.0.cmp(&b.0));
    keys.dedup();
    assert_eq!(keys.len(), built.scene.nodes.len(), "keys are unique");
    // Equal input, equal scene: nothing redraws on an idle tick.
    assert_eq!(render(&snap, &panel).scene, built.scene);
}

#[test]
fn nodes_use_the_size_model() {
    let (snap, panel) = mixed();
    let built = render(&snap, &panel);
    assert_eq!(built.scene.size, expanded_size(&snap, &panel, &FakeMeasure));
    let l = expanded_layout(&snap, &panel, &FakeMeasure);
    for item in &l.items {
        if let layout::Item::Card { id, y, layout } = item {
            let f = card(&built.scene, id).frame;
            assert_eq!((f.y, f.h), (*y, layout.height), "{id}");
        }
    }
}

#[test]
fn sections_have_titles_with_counts() {
    let (snap, panel) = mixed();
    let scene = render(&snap, &panel).scene;
    let title = |key: &str| {
        let t = texts(scene.nodes.iter().find(|n| n.key.0 == key).unwrap());
        (t[0].to_string(), t[1].to_string())
    };
    assert_eq!(title("section-needs"), ("Cần bạn".into(), "2".into()));
    assert_eq!(title("section-done"), ("Xong".into(), "1".into()));
    assert_eq!(title("section-running"), ("Đang chạy".into(), "2".into()));
}

#[test]
fn state_text_sits_beside_the_title_and_every_line_is_kept() {
    let (snap, panel) = mixed();
    let scene = render(&snap, &panel).scene;
    assert!(texts(card(&scene, "appr")).contains(&"chờ duyệt · Bash"));
    assert!(texts(card(&scene, "ask")).contains(&"chờ trả lời · 1 câu hỏi"));
    assert!(texts(card(&scene, "bg")).contains(&"chờ 2 agent nền"));
    let run = card(&scene, "run");
    // The section already says so: the generic labels are not repeated on the card.
    assert!(!texts(run).contains(&"đang chạy"));
    assert!(texts(run).contains(&"Bash npm test"));
    assert!(texts(run).contains(&"3/5 · auth"));
    assert!(run.spinner.is_some(), "a running card spins");
    let done = card(&scene, "done");
    assert!(!texts(done).contains(&"xong"));
    assert!(texts(done).contains(&"Đã sửa xong"));
    assert!(texts(done).contains(&"front · main"));
    assert!(card(&scene, "bg").spinner.is_none());
}

#[test]
fn cards_jump_and_quick_buttons_come_first_in_hit_order() {
    let (snap, mut panel) = mixed();
    // The quick buttons are drawn only on the hovered row.
    panel.hovered_row = Some("done".into());
    let built = render(&snap, &panel);
    assert_eq!(
        targets(&built, card(&built.scene, "done")),
        [Target::Reply("done".into()), Target::Jump("done".into())]
    );
    panel.hovered_row = Some("run".into());
    let built = render(&snap, &panel);
    assert_eq!(
        targets(&built, card(&built.scene, "run")),
        [Target::Stop("run".into()), Target::Jump("run".into())]
    );
    assert_eq!(
        targets(&built, card(&built.scene, "appr")),
        [
            Target::Approve {
                session: "appr".into(),
                tool_id: "t1".into()
            },
            Target::Deny {
                session: "appr".into(),
                tool_id: "t1".into()
            },
            Target::Jump("appr".into())
        ]
    );
}

#[test]
fn a_card_in_flight_shows_it_and_has_no_active_button() {
    let (mut snap, panel) = mixed();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    snap.sends.insert(
        SendKey::new("done", SendKind::Reply),
        (SendState::Sending, now),
    );
    let built = render(&snap, &panel);
    let done = card(&built.scene, "done");
    assert!(done.spinner.is_some());
    assert_eq!(targets(&built, done), [Target::Jump("done".into())]);

    // A busy card already spins at its icon: the button falls back to a static glyph.
    snap.sends.insert(
        SendKey::new("run", SendKind::Stop),
        (SendState::Sending, now),
    );
    let run = render(&snap, &panel);
    assert!(symbols(card(&run.scene, "run")).contains(&"ellipsis"));

    snap.sends.insert(
        SendKey::new("done", SendKind::Reply),
        (SendState::Sent, now),
    );
    snap.sends.insert(
        SendKey::new("run", SendKind::Stop),
        (SendState::Failed, now),
    );
    let after = render(&snap, &panel);
    assert!(symbols(card(&after.scene, "done")).contains(&"checkmark"));
    assert!(symbols(card(&after.scene, "run")).contains(&"exclamationmark.triangle.fill"));
}

#[test]
fn collapsed_pill_is_one_node_sized_by_the_model() {
    let (snap, _) = mixed();
    let built = render(&snap, &PanelState::default());
    assert_eq!(built.scene.nodes.len(), 1);
    assert_eq!(built.scene.nodes[0].key.0, "pill");
    assert_eq!(built.scene.size.w, layout::collapsed_width(&snap));
    let counts = texts(&built.scene.nodes[0]);
    assert_eq!(counts, ["2", "1", "2"]);
    let empty = render(&snapshot(vec![]), &PanelState::default());
    assert_eq!(empty.scene.nodes.len(), 1);
}

#[test]
fn pill_draws_no_quota_ring() {
    let (mut snap, _) = mixed();
    snap.quota = Some(claude_sessions_core::quota::Quota {
        five_hour: 97,
        five_hour_reset: SystemTime::now(),
        weekly: 10,
        weekly_reset: SystemTime::now(),
        forecast: None,
    });
    let built = render(&snap, &PanelState::default());
    let node = &built.scene.nodes[0];
    assert!(!node.cmds.iter().any(|c| matches!(c, DrawCmd::Arc { .. })));
    assert!(texts(node).iter().all(|t| !t.ends_with('%')));
    assert_eq!(built.scene.size.w, layout::collapsed_width(&snap));
    let mut empty = snapshot(vec![]);
    empty.quota = snap.quota.clone();
    let built = render(&empty, &PanelState::default());
    let node = &built.scene.nodes[0];
    assert!(!node.cmds.iter().any(|c| matches!(c, DrawCmd::Arc { .. })));
    assert_eq!(texts(node), ["–"]);
    assert_eq!(built.scene.size.w, layout::COLLAPSED.w);
}

#[test]
fn the_quota_ring_is_an_arc_swept_by_the_percent() {
    for (percent, sweep) in [(85, 306.0), (100, 360.0), (130, 360.0)] {
        let built = fixture_built_with("quota-1-normal", |snap| {
            snap.quota
                .get_or_insert(claude_sessions_core::quota::Quota {
                    five_hour: 0,
                    five_hour_reset: now(),
                    weekly: 40,
                    weekly_reset: now(),
                    forecast: None,
                })
                .five_hour = percent;
        });
        let header = built
            .scene
            .nodes
            .iter()
            .find(|n| n.key.0 == "header")
            .unwrap();
        let arcs: Vec<(f64, f64)> = header
            .cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Arc { start, end, .. } => Some((*start, *end)),
                _ => None,
            })
            .collect();
        assert!(arcs.contains(&(0.0, 360.0)), "{percent}: track in {arcs:?}");
        assert!(arcs.contains(&(0.0, sweep)), "{percent}: sweep in {arcs:?}");
    }
}

#[test]
fn hit_ids_are_stable_and_resolve_to_actions_and_panel_changes() {
    let (snap, panel) = mixed();
    let a = render(&snap, &panel);
    let b = render(&snap, &panel);
    let ids = |x: &Built| -> Vec<_> { card(&x.scene, "done").hits.iter().map(|h| h.id).collect() };
    assert_eq!(ids(&a), ids(&b));
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let env = |panel: &'_ PanelState| -> Click {
        Target::Stop("run".into()).click(&ClickEnv {
            snap: &snap,
            panel,
            now,
            text: "",
            pr_prompt: "",
        })
    };
    assert_eq!(
        env(&panel),
        Click::Panel(PanelChange::ArmStop("run".into()))
    );
    let mut armed = panel.clone();
    PanelChange::ArmStop("run".into()).apply(&mut armed, &snap, now);
    assert_eq!(env(&armed), Click::Action(Action::Stop("run".into())));
    assert_eq!(
        Target::Jump("x".into()).click(&ClickEnv {
            snap: &snap,
            panel: &panel,
            now,
            text: "",
            pr_prompt: ""
        }),
        Click::Action(Action::Jump("x".into()))
    );
}

#[test]
fn reply_editor_adds_a_field_and_a_send_button() {
    let (snap, mut panel) = mixed();
    panel.editing = Some(claude_sessions_core::panel_state::Editing {
        id: "done".into(),
        kind: claude_sessions_core::panel_state::EditKind::Reply,
        tool_id: None,
    });
    let built = render(&snap, &panel);
    let done = card(&built.scene, "done");
    assert_eq!(done.fields.len(), 1);
    assert!(targets(&built, done).contains(&Target::ReplySend("done".into())));
    assert_eq!(built.scene.size, expanded_size(&snap, &panel, &FakeMeasure));
}

// ---- 6b: the blocks ----

use claude_sessions_core::closed_sessions::ClosedSession;
use claude_sessions_core::code_rabbit::Rabbit;
use claude_sessions_core::layout::{Block, TextMeasure, card_layout};
use claude_sessions_core::panel_state::{EditKind, Editing};
use claude_sessions_core::pull_requests::{PRRef, PRStatus};
use claude_sessions_core::scene::Rect as GRect;
use claude_sessions_core::scene::Run;
use claude_sessions_core::store::{ItemTone, LinkItem, LinkKind, LinkSection, SessionLink};
use url::Url;

const NOW: Duration = Duration::from_secs(1_000_000);

fn open() -> PanelState {
    let mut p = PanelState::new();
    p.hovering = true;
    p
}

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + NOW
}

fn bottom(cmd: &DrawCmd) -> f64 {
    match cmd {
        DrawCmd::RoundedRect { rect, .. }
        | DrawCmd::Text { rect, .. }
        | DrawCmd::Rich { rect, .. }
        | DrawCmd::Symbol { rect, .. }
        | DrawCmd::Image { rect, .. } => rect.y + rect.h,
        DrawCmd::Line { from, to, .. } => from.y.max(to.y),
        DrawCmd::Arc { center, radius, .. } => center.y + radius,
    }
}

/// The only card of `snap`: its node and the layout the size model gave it.
fn only_card(snap: &Snapshot, panel: &PanelState) -> (Built, layout::CardLayout) {
    let built = render(snap, panel);
    let l = card_layout(&snap.sessions[0], snap, panel, &FakeMeasure);
    (built, l)
}

fn url(s: &str) -> Url {
    Url::parse(s).unwrap()
}

fn pr(id: i64, state: &str) -> PRStatus {
    PRStatus {
        ref_: PRRef {
            workspace: "w".into(),
            repo: "r".into(),
            id,
        },
        url: url(&format!("https://bitbucket.org/w/r/pull-requests/{id}")),
        state: state.into(),
        reviewers: 5,
        approved: 0,
        changes_requested: 1,
        comments: 23,
        commit: None,
        source_repo: None,
        branch: None,
        title: None,
        last_other: None,
        approvers: Default::default(),
        author: None,
        rabbit: None,
        rabbit_status: None,
        rabbit_since: None,
        rabbit_threads: None,
        rabbit_others_pending: false,
        pipeline_failed: false,
    }
}

fn two_questions() -> Session {
    let mut s = question("ask");
    let q = s.question.as_mut().unwrap();
    let opt = |l: &str, d: Option<&str>| FeedOption {
        id: l.into(),
        label: l.into(),
        description: d.map(Into::into),
    };
    q.questions = vec![
        FeedItem {
            prompt: "Cache?".into(),
            header: Some("Cache".into()),
            multi_select: false,
            options: vec![opt("Redis", Some("nhanh")), opt("Memory", None)],
        },
        FeedItem {
            prompt: "TTL?".into(),
            header: None,
            multi_select: true,
            options: vec![opt("1h", None), opt("1d", None), opt("never", None)],
        },
    ];
    s
}

#[test]
fn approval_buttons_resolve_to_approve_and_deny() {
    let snap = snapshot(vec![approval("appr")]);
    let panel = open();
    let built = render(&snap, &panel);
    let t = targets(&built, card(&built.scene, "appr"));
    let approve = Target::Approve {
        session: "appr".into(),
        tool_id: "t1".into(),
    };
    let deny = Target::Deny {
        session: "appr".into(),
        tool_id: "t1".into(),
    };
    assert_eq!(
        t,
        [approve.clone(), deny.clone(), Target::Jump("appr".into())]
    );
    let env = |text| ClickEnv {
        snap: &snap,
        panel: &panel,
        now: now(),
        text,
        pr_prompt: "",
    };
    assert_eq!(
        approve.click(&env("")),
        Click::Action(Action::Approve {
            session: "appr".into(),
            tool_id: "t1".into()
        })
    );
    assert!(matches!(
        deny.click(&env("")),
        Click::Panel(PanelChange::OpenEditor(_))
    ));
    let texts = texts(card(&built.scene, "appr"));
    assert!(texts.contains(&"git status"));
    assert!(texts.contains(&"Cho phép") && texts.contains(&"Từ chối…"));
}

fn approval_with(command: &str) -> Session {
    let mut s = approval("appr");
    if let Some(PendingState::One(p)) = &mut s.pending {
        p.text = command.into();
    }
    s
}

fn has_approve_or_deny(t: &[Target]) -> bool {
    t.iter()
        .any(|t| matches!(t, Target::Approve { .. } | Target::Deny { .. }))
}

#[test]
fn a_long_command_has_no_buttons_until_xem_du_is_clicked() {
    let long = "x".repeat(400);
    let mut snap = snapshot(vec![approval_with(&long)]);
    let panel = open();
    let built = render(&snap, &panel);
    let node = card(&built.scene, "appr");
    let t = targets(&built, node);
    assert!(texts(node).contains(&"Xem đủ"));
    assert!(!texts(node).contains(&"Cho phép"));
    assert!(!has_approve_or_deny(&t));
    let show = Target::ShowCommand {
        session: "appr".into(),
        tool_id: "t1".into(),
    };
    assert!(t.contains(&show));
    let env = ClickEnv {
        snap: &snap,
        panel: &panel,
        now: now(),
        text: "",
        pr_prompt: "",
    };
    assert_eq!(
        show.click(&env),
        Click::Action(Action::ShowCommand {
            session: "appr".into(),
            tool_id: "t1".into()
        })
    );

    snap.shown_commands.insert("t1".into());
    let built = render(&snap, &panel);
    let node = card(&built.scene, "appr");
    let t = targets(&built, node);
    assert!(texts(node).contains(&"Cho phép") && !texts(node).contains(&"Xem đủ"));
    assert!(has_approve_or_deny(&t) && !t.contains(&show));
}

#[test]
fn a_too_long_command_and_an_unclear_pending_only_jump_to_cmux() {
    let snap = snapshot(vec![approval_with(&"x".repeat(1300))]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "appr");
    assert!(texts(node).contains(&"Lệnh dài, bấm để duyệt trong cmux"));
    let t = targets(&built, node);
    assert!(!has_approve_or_deny(&t));
    assert!(t.contains(&Target::Jump("appr".into())));

    let mut unclear = approval("appr");
    unclear.pending = Some(PendingState::Unclear { count: 2 });
    let snap = snapshot(vec![unclear]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "appr");
    assert!(texts(node).contains(&"Cần duyệt trong cmux"));
    assert!(!has_approve_or_deny(&targets(&built, node)));
    // The card body and the line both jump.
    assert!(targets(&built, node).contains(&Target::Jump("appr".into())));
    let l = card_layout(&snap.sessions[0], &snap, &open(), &FakeMeasure);
    assert!(l.find(Block::Approval).is_some() && l.find(Block::Reply).is_none());
}

#[test]
fn the_jump_line_shows_its_send_state_and_takes_no_click_while_sending() {
    let mut unclear = approval("appr");
    unclear.pending = Some(PendingState::Unclear { count: 2 });
    let mut snap = snapshot(vec![unclear]);
    let key = SendKey::new("appr", SendKind::Jump);
    snap.sends.insert(key.clone(), (SendState::Sending, now()));
    let built = render(&snap, &open());
    let node = card(&built.scene, "appr");
    assert!(texts(node).contains(&"Đang gửi…") && !texts(node).contains(&"Cần duyệt trong cmux"));
    // Only the card body jumps; the line does not take a second click.
    let jumps = |t: Vec<Target>| t.iter().filter(|t| matches!(t, Target::Jump(_))).count();
    assert_eq!(jumps(targets(&built, node)), 1);

    snap.sends.insert(key, (SendState::Failed, now()));
    let built = render(&snap, &open());
    let node = card(&built.scene, "appr");
    assert!(texts(node).contains(&"Lỗi — bấm thử lại"));
    assert_eq!(jumps(targets(&built, node)), 2);
}

#[test]
fn denying_adds_the_reason_field_and_a_send_that_resolves_to_deny() {
    let snap = snapshot(vec![approval("appr")]);
    let mut panel = open();
    panel.editing = Some(Editing {
        id: "appr".into(),
        kind: EditKind::Deny,
        tool_id: Some("t1".into()),
    });
    let (built, l) = only_card(&snap, &panel);
    let node = card(&built.scene, "appr");
    assert_eq!(node.fields.len(), 1);
    let send = Target::DenySend {
        session: "appr".into(),
        tool_id: "t1".into(),
    };
    assert!(targets(&built, node).contains(&send));
    let field = node.fields[0].rect;
    assert!(field.y + field.h <= l.height, "the field fits the card");
    let click = send.click(&ClickEnv {
        snap: &snap,
        panel: &panel,
        now: now(),
        text: "no",
        pr_prompt: "",
    });
    assert_eq!(
        click,
        Click::Action(Action::Deny {
            session: "appr".into(),
            tool_id: "t1".into(),
            reason: "no".into()
        })
    );
}

#[test]
fn an_approval_in_flight_shows_it_and_has_no_active_button() {
    let mut snap = snapshot(vec![approval("appr")]);
    let mut key = SendKey::new("appr", SendKind::Approve);
    key.detail = Some("t1".into());
    snap.sends.insert(key.clone(), (SendState::Sending, now()));
    let built = render(&snap, &open());
    let node = card(&built.scene, "appr");
    assert!(texts(node).contains(&"Đang gửi…"));
    assert!(node.spinner.is_some());
    let t = targets(&built, node);
    assert!(!t.iter().any(|t| matches!(t, Target::Approve { .. })));
    assert!(t.iter().any(|t| matches!(t, Target::Deny { .. })));

    snap.sends.insert(key.clone(), (SendState::Failed, now()));
    let failed = render(&snap, &open());
    assert!(texts(card(&failed.scene, "appr")).contains(&"Lỗi — bấm thử lại"));
    assert!(
        targets(&failed, card(&failed.scene, "appr"))
            .iter()
            .any(|t| matches!(t, Target::Approve { .. })),
        "a failed send can be retried"
    );
}

#[test]
fn two_questions_have_one_option_hit_per_option() {
    let snap = snapshot(vec![two_questions()]);
    let (built, l) = only_card(&snap, &open());
    let t = targets(&built, card(&built.scene, "ask"));
    let picks: Vec<_> = t
        .iter()
        .filter_map(|t| match t {
            Target::PickOption {
                question, label, ..
            } => Some((*question, label.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        picks,
        [
            (0, "Redis"),
            (0, "Memory"),
            (1, "1h"),
            (1, "1d"),
            (1, "never")
        ]
    );
    let others = t
        .iter()
        .filter(|t| matches!(t, Target::OpenOther { .. }))
        .count();
    assert_eq!(others, 2, "one `Khác…` row per question");
    let node = card(&built.scene, "ask");
    assert!(texts(node).contains(&"còn 1:59") || texts(node).iter().any(|t| t.starts_with("còn ")));
    assert!(node.cmds.iter().all(|c| bottom(c) <= l.height));
    // `Gửi` stays inactive until every question has an answer.
    assert!(!t.contains(&Target::Answer("ask".into())));
}

/// Option rows drawn as picked: the radio is an `Accent` disc.
fn picked_rows(node: &Node) -> usize {
    node.cmds
        .iter()
        .filter(|c| {
            matches!(c, DrawCmd::RoundedRect { rect, fill: Some(f), .. }
                if f.token == ThemeColor::Accent && rect.w == 14.0)
        })
        .count()
}

#[test]
fn options_are_numbered_badge_rows_and_a_multi_select_marks_several() {
    let snap = snapshot(vec![two_questions()]);
    let mut panel = open();
    let q = snap.sessions[0].question.clone().unwrap();
    let node = |panel: &PanelState| card(&render(&snap, panel).scene, "ask").clone();
    assert_eq!(picked_rows(&node(&panel)), 0);
    assert!(!symbols(&node(&panel)).contains(&"circle"));
    assert!(texts(&node(&panel)).contains(&"1") && texts(&node(&panel)).contains(&"5"));
    panel.pick(&q, 1, "1h");
    panel.pick(&q, 1, "1d");
    assert_eq!(picked_rows(&node(&panel)), 2, "a multi-select keeps both");
    panel.pick(&q, 0, "Redis");
    panel.pick(&q, 0, "Memory");
    assert_eq!(picked_rows(&node(&panel)), 3, "a single-select keeps one");
    // The header chip stays.
    assert!(texts(&node(&panel)).contains(&"Cache"));
}

#[test]
fn picking_marks_the_option_and_activates_send() {
    let snap = snapshot(vec![question("ask")]);
    let mut panel = open();
    let q = snap.sessions[0].question.clone().unwrap();
    panel.pick(&q, 0, "Redis");
    let built = render(&snap, &panel);
    let node = card(&built.scene, "ask");
    assert_eq!(
        picked_rows(node),
        1,
        "the picked option has an Accent radio"
    );
    assert!(targets(&built, node).contains(&Target::Answer("ask".into())));
    let sending = {
        let mut snap = snap.clone();
        snap.sends.insert(
            SendKey::new("ask", SendKind::Answer),
            (SendState::Sending, now()),
        );
        render(&snap, &panel)
    };
    assert!(
        !targets(&sending, card(&sending.scene, "ask")).contains(&Target::Answer("ask".into()))
    );
}

#[test]
fn the_other_field_opens_under_its_question() {
    let snap = snapshot(vec![two_questions()]);
    let mut panel = open();
    panel.other_key = Some("ask#1".into());
    panel.editing = Some(Editing {
        id: "ask".into(),
        kind: EditKind::Answer,
        tool_id: None,
    });
    let (built, l) = only_card(&snap, &panel);
    let node = card(&built.scene, "ask");
    assert_eq!(node.fields.len(), 1);
    assert_eq!(node.fields[0].key, "other-ask#1");
    assert!(node.fields[0].rect.y + node.fields[0].rect.h <= l.height);
}

#[test]
fn the_other_field_needs_an_answer_edit() {
    let snap = snapshot(vec![two_questions()]);
    let reply = Editing {
        id: "ask".into(),
        kind: EditKind::Reply,
        tool_id: None,
    };
    for editing in [None, Some(reply)] {
        // The same panel without `other_key`: a reply edit has its own field, so the baseline is per case.
        let mut plain = open();
        plain.editing = editing.clone();
        let (_, base) = only_card(&snap, &plain);
        let mut panel = open();
        panel.other_key = Some("ask#1".into());
        panel.editing = editing;
        let (built, l) = only_card(&snap, &panel);
        assert!(
            card(&built.scene, "ask")
                .fields
                .iter()
                .all(|f| f.key != "other-ask#1"),
            "no `Khác…` field without an answer edit"
        );
        assert_eq!(l.height, base.height, "no FIELD_H in the height");
    }
}

#[test]
fn sent_and_fallback_questions_are_one_note() {
    let mut s = question("ask");
    s.block = Some(BlockState::Sent);
    let sent = render(&snapshot(vec![s.clone()]), &open());
    assert!(texts(card(&sent.scene, "ask")).contains(&"Đã gửi"));
    assert!(
        !targets(&sent, card(&sent.scene, "ask"))
            .iter()
            .any(|t| matches!(t, Target::PickOption { .. }))
    );
    s.block = Some(BlockState::Fallback);
    let fb = render(&snapshot(vec![s]), &open());
    assert!(texts(card(&fb.scene, "ask")).contains(&"Trả lời trong cmux"));
}

fn pr_session() -> Session {
    let mut s = finished("done");
    let mut open = pr(7571, "OPEN");
    open.rabbit = Some(Rabbit::Reviewed(Some(2)));
    let mut waiting = pr(7580, "OPEN");
    waiting.rabbit = Some(Rabbit::AwaitingApproval);
    waiting.changes_requested = 0;
    s.prs = vec![open, waiting, pr(7567, "MERGED")];
    s
}

#[test]
fn pr_rows_show_counts_the_rabbit_chip_and_their_buttons() {
    let mut snap = snapshot(vec![pr_session()]);
    snap.pr_stale = true;
    snap.pr_stale_since = Some(now() - Duration::from_secs(7 * 60));
    mark(&mut snap, &[7567]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "done");
    let t = texts(node);
    for want in [
        "#7571",
        "#7580",
        "#7567",
        "0/5",
        "23",
        "cũ 7m",
        "Nhờ Claude",
        "Nhắc duyệt",
    ] {
        assert!(t.contains(&want), "{want} in {t:?}");
    }
    assert!(symbols(node).contains(&"hare"));
    let hits = targets(&built, node);
    let ref_ = |id| PRRef {
        workspace: "w".into(),
        repo: "r".into(),
        id,
    };
    assert!(hits.contains(&Target::AskClaude {
        session: "done".into(),
        pr: ref_(7571)
    }));
    assert!(hits.contains(&Target::Nudge {
        session: "done".into(),
        pr: ref_(7580)
    }));
    // The merged PR has neither button; the awaiting one hides `Nhờ Claude` only once its threads are answered.
    assert!(!hits.contains(&Target::Nudge {
        session: "done".into(),
        pr: ref_(7571)
    }));
}

#[test]
fn a_pr_button_in_flight_shows_it_and_has_no_hit() {
    let mut snap = snapshot(vec![pr_session()]);
    let mut key = SendKey::new("done", SendKind::AskClaude);
    key.pr = Some(PRRef {
        workspace: "w".into(),
        repo: "r".into(),
        id: 7571,
    });
    snap.sends.insert(key, (SendState::Sending, now()));
    let built = render(&snap, &open());
    let node = card(&built.scene, "done");
    assert!(texts(node).contains(&"Đang gửi…"));
    assert!(node.spinner.is_some());
    assert!(!targets(&built, node).iter().any(|t| matches!(
        t,
        Target::AskClaude { pr, .. } if pr.id == 7571
    )));
}

fn tickets() -> Session {
    let mut s = finished("done");
    let item = |code: &str, icon: bool| LinkItem {
        text: code.into(),
        url: url(&format!("https://x.atlassian.net/browse/{code}")),
        kind: LinkKind::Ticket,
        code: code.into(),
        title: Some("Fix parser".into()),
        status: Some("In Progress".into()),
        tone: Some(ItemTone::Doing),
        icon_url: icon.then(|| url("https://x.atlassian.net/icon.png")),
        help: None,
    };
    s.links = vec![SessionLink {
        label: "ABC-12 In Progress".into(),
        url: url("https://x.atlassian.net/browse/ABC-12"),
        help: None,
        icon_url: Some(url("https://x.atlassian.net/icon.png")),
        tone: Some(ItemTone::Doing),
    }];
    s.menu = vec![LinkSection {
        title: "Ticket".into(),
        items: vec![item("ABC-12", true), item("ABC-9", false)],
    }];
    s.menu_needs_jira = true;
    s
}

#[test]
fn ticket_chips_and_the_menu_count_have_hits_and_an_icon_placeholder() {
    let snap = snapshot(vec![tickets()]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "done");
    let t = texts(node);
    assert!(t.contains(&"ABC-12 In Progress") && t.contains(&"2"));
    let hits = targets(&built, node);
    assert!(hits.contains(&Target::Menu("done".into())));
    assert!(
        hits.iter()
            .any(|t| matches!(t, Target::Link { url, .. } if url.path() == "/browse/ABC-12"))
    );
    // The icon is a tinted square until `DrawCmd::Image` exists.
    let squares = node
        .cmds
        .iter()
        .filter(
            |c| matches!(c, DrawCmd::RoundedRect { rect, .. } if rect.w == 12.0 && rect.h == 12.0),
        )
        .count();
    assert_eq!(squares, 1);
}

#[test]
fn the_open_menu_lists_links_and_the_jira_connection() {
    let snap = snapshot(vec![tickets()]);
    let mut panel = open();
    panel.open_menus.insert("done".into());
    let (built, l) = only_card(&snap, &panel);
    let node = card(&built.scene, "done");
    let t = targets(&built, node);
    let links = t
        .iter()
        .filter(|t| matches!(t, Target::Link { url, .. } if url.path().starts_with("/browse/") ))
        .count();
    assert_eq!(links, 2, "the two items; the chips are hidden while open");
    assert!(t.contains(&Target::Connect(
        claude_sessions_core::credentials::Service::Jira
    )));
    assert!(texts(node).contains(&"Kết nối Jira…"));
    assert!(node.cmds.iter().all(|c| bottom(c) <= l.height));
    // The capsule's row ends the list block, BLOCK_GAP below the last inset list.
    let list = l.find(Block::LinkList).expect("the link list");
    let hits = hits_of(&built, node);
    let connect = hits
        .iter()
        .find(|(_, t)| matches!(t, Target::Connect(_)))
        .unwrap()
        .0;
    let last_item_bottom = hits
        .iter()
        .filter(|(_, t)| matches!(t, Target::Link { .. }))
        .map(|(r, _)| r.y + r.h)
        .fold(0.0, f64::max);
    assert_eq!(connect.y + connect.h, list.y + list.h);
    assert_eq!(connect.y, last_item_bottom + layout::BLOCK_GAP);
}

#[test]
fn a_hidden_pr_with_an_unseen_mark_tints_the_menu_chip_indigo() {
    use claude_sessions_core::store::NewMark;
    let prs = (1..=3).map(|i| bare_pr(i, "OPEN", Some("A"))).collect();
    let mut s = session_with(prs);
    s.menu = vec![section(
        "PR",
        vec![link_item("#4", LinkKind::Pr, None, None)],
    )];
    let mut snap = snapshot(vec![s]);
    let mut mark = NewMark::default();
    mark.prs.insert(bare_pr(4, "OPEN", None).ref_);
    snap.unseen.insert("done".into(), mark);
    let built = render(&snap, &open());
    let node = card(&built.scene, "done");
    assert!(node.cmds.iter().any(|c| matches!(c,
        DrawCmd::RoundedRect { fill: Some(f), .. } if f.token == ThemeColor::Indigo && f.alpha == 0.35)));
}

/// The item hits of an open list (the chips are hidden while it is open).
fn item_hits(b: &Built, node: &Node) -> Vec<GRect> {
    hits_of(b, node)
        .into_iter()
        .filter(|(_, t)| matches!(t, Target::Link { .. }))
        .map(|(r, _)| r)
        .collect()
}

fn link_item(code: &str, kind: LinkKind, title: Option<&str>, status: Option<&str>) -> LinkItem {
    LinkItem {
        text: code.into(),
        url: url(&format!("https://x.atlassian.net/browse/{code}")),
        kind,
        code: code.into(),
        title: title.map(Into::into),
        status: status.map(Into::into),
        tone: None,
        icon_url: None,
        help: None,
    }
}

/// A PR item of the given tone and status.
fn pr_link(code: &str, tone: ItemTone, status: &str) -> LinkItem {
    let mut i = link_item(code, LinkKind::Pr, Some("T"), Some(status));
    i.tone = Some(tone);
    i
}

/// An open session whose menu is `sections`, drawn.
fn open_list(sections: Vec<LinkSection>) -> Built {
    let mut s = finished("done");
    s.menu = sections;
    let snap = snapshot(vec![s]);
    let mut panel = open();
    panel.open_menus.insert("done".into());
    render(&snap, &panel)
}

fn section(title: &str, items: Vec<LinkItem>) -> LinkSection {
    LinkSection {
        title: title.into(),
        items,
    }
}

/// The rect of the text `want` drawn by the card.
fn text_rect(node: &Node, want: &str) -> GRect {
    node.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { rect, text, .. } if text == want => Some(*rect),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{want:?} is not drawn"))
}

fn mid_y(r: GRect) -> f64 {
    r.y + r.h / 2.0
}

#[test]
fn open_list_hides_the_ticket_chips() {
    let snap = snapshot(vec![tickets()]);
    let mut panel = open();
    // Closed: the chips as before.
    let built = render(&snap, &panel);
    let node = card(&built.scene, "done");
    assert!(texts(node).contains(&"ABC-12 In Progress"));
    assert!(!texts(node).iter().any(|t| t.starts_with("Ẩn danh sách")));
    // Open: only the toggle, and no item is in the chip row.
    panel.open_menus.insert("done".into());
    let (built, l) = only_card(&snap, &panel);
    let node = card(&built.scene, "done");
    let chips = l.find(Block::Chips).expect("the chip row");
    let row: Vec<_> = hits_of(&built, node)
        .into_iter()
        .filter(|(r, _)| r.y >= chips.y && r.y < chips.y + chips.h)
        .collect();
    assert_eq!(row.len(), 1, "{row:?}");
    assert_eq!(row[0].1, &Target::Menu("done".into()));
    assert!(texts(node).contains(&"Ẩn danh sách · 2"));
    assert!(!texts(node).contains(&"ABC-12 In Progress"));
    let toggle = row[0].0;
    let label = text_rect(node, "Ẩn danh sách · 2");
    assert!(label.x >= toggle.x && label.x + label.w <= toggle.x + toggle.w);
    assert!(
        node.cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Symbol { name, .. } if name == "list.bullet"))
    );
}

#[test]
fn link_items_are_two_line_items_in_inset_lists() {
    let mut a = link_item("ABC-1", LinkKind::Ticket, Some("First"), Some("Confirming"));
    a.tone = Some(ItemTone::Doing);
    let b = link_item("ABC-2", LinkKind::Ticket, Some("Second"), Some("Done"));
    let c = link_item("#41", LinkKind::Pr, Some("A pull request"), Some("mở"));
    let built = open_list(vec![
        section("Bạn nhắc", vec![a, b]),
        section("PR", vec![c]),
    ]);
    let node = card(&built.scene, "done");
    let lists: Vec<GRect> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                radius,
                fill: Some(f),
                ..
            } if f.token == ThemeColor::Inset && *radius == layout::PR_LIST_RADIUS => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(lists.len(), 2, "one inset list per section");
    assert_eq!(lists[0].h, 2.0 * layout::LINK_ITEM_H);
    assert_eq!(lists[1].h, layout::LINK_ITEM_H);
    assert_eq!(
        lists[1].y - (lists[0].y + lists[0].h),
        layout::LINK_SECTION_H
    );
    let items = item_hits(&built, node);
    assert_eq!(items.len(), 3);
    for r in &items {
        assert_eq!(r.h, layout::LINK_ITEM_H);
        assert!(
            lists.iter().any(|l| r.x >= l.x
                && r.x + r.w <= l.x + l.w
                && r.y >= l.y
                && r.y + r.h <= l.y + l.h),
            "{r:?} sits in a list"
        );
    }
    // Line 1: the title; line 2: the code and the status.
    let first = items[0];
    let title = text_rect(node, "First");
    assert!(title.y >= first.y + 4.0 && title.y + title.h <= first.y + 22.0);
    for word in ["ABC-1", "Confirming"] {
        let r = text_rect(node, word);
        assert!(
            mid_y(r) > first.y + 20.0 && mid_y(r) < first.y + 36.0,
            "{word}"
        );
    }
    assert!(text_rect(node, "Confirming").x > text_rect(node, "ABC-1").x + 20.0);
    // No status pill, no monospace.
    assert!(node.cmds.iter().all(|c| match c {
        DrawCmd::RoundedRect { fill: Some(f), .. } => f.alpha != theme::tag_fill(f.token).alpha,
        DrawCmd::Text { font, .. } => !font.mono,
        _ => true,
    }));
    // A hairline between the two items of the first list, none above a first item.
    let hairlines = node
        .cmds
        .iter()
        .filter(|c| {
            matches!(c, DrawCmd::RoundedRect { rect, .. }
                if rect.h == 0.5 && rect.x == layout::CARD_INSET + 38.0)
        })
        .count();
    assert_eq!(hairlines, 1);
}

#[test]
fn pr_item_dot_uses_the_badge_colour() {
    let mut ticket = link_item("K-1", LinkKind::Ticket, Some("T"), Some("Doing"));
    ticket.tone = Some(ItemTone::Doing);
    let plain = link_item("K-2", LinkKind::Ticket, Some("T"), Some("Unknown"));
    let built = open_list(vec![section(
        "X",
        vec![
            pr_link("#1", ItemTone::Open, "mở"),
            pr_link("#2", ItemTone::Merged, "đã merge"),
            pr_link("#3", ItemTone::Closed, "đã đóng"),
            ticket,
            plain,
        ],
    )]);
    let node = card(&built.scene, "done");
    let dots: Vec<ThemeColor> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                radius,
                fill: Some(f),
                ..
            } if rect.w == 6.0 && rect.h == 6.0 && *radius == 3.0 => Some(f.token),
            _ => None,
        })
        .collect();
    assert_eq!(
        dots,
        vec![
            ThemeColor::Green,
            ThemeColor::Indigo,
            ThemeColor::Red,
            ThemeColor::Blue,
            ThemeColor::TextFaint
        ]
    );
}

#[test]
fn link_item_draws_one_centred_line_with_the_link_badge() {
    // An untracked PR link: no title, no status, so only the label, centred, beside a `link` badge.
    let item = link_item("PR #12", LinkKind::Link, None, None);
    let built = open_list(vec![section("PR", vec![item])]);
    let node = card(&built.scene, "done");
    let it = item_hits(&built, node)[0];
    assert!((mid_y(text_rect(node, "PR #12")) - mid_y(it)).abs() < 0.5);
    let badge = node
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                radius,
                fill: Some(f),
                ..
            } if rect.w == 20.0 && rect.h == 20.0 && *radius == 6.0 => Some((*rect, f.token)),
            _ => None,
        })
        .expect("a 20 pt badge");
    assert_eq!(badge.1, ThemeColor::Fill);
    assert_eq!(badge.0.x, it.x + 10.0);
    assert!((mid_y(badge.0) - mid_y(it)).abs() < 0.5);
    let symbols: Vec<(&str, f64)> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Symbol { name, rect, .. } if name == "link" => Some((name.as_str(), rect.w)),
            _ => None,
        })
        .collect();
    assert_eq!(symbols, vec![("link", 12.0)]);
    // No status dot on a one-line item.
    assert!(
        !node.cmds.iter().any(
            |c| matches!(c, DrawCmd::RoundedRect { rect, .. } if rect.w == 6.0 && rect.h == 6.0)
        )
    );
}

#[test]
fn pr_items_use_the_state_badge_symbols_of_the_pr_list() {
    let built = open_list(vec![section(
        "PR",
        vec![
            pr_link("#1", ItemTone::Open, "x"),
            pr_link("#2", ItemTone::Merged, "x"),
            pr_link("#3", ItemTone::Closed, "x"),
        ],
    )]);
    let node = card(&built.scene, "done");
    let symbols: Vec<&str> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Symbol { name, rect, .. } if rect.w == 12.0 && name != "list.bullet" => {
                Some(name.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        symbols,
        vec!["arrow.triangle.branch", "arrow.triangle.merge", "xmark"]
    );
}

#[test]
fn untitled_ticket_shows_code_then_status() {
    let both = link_item("K-1", LinkKind::Ticket, None, Some("Confirming"));
    let bare = link_item("K-2", LinkKind::Ticket, None, None);
    let built = open_list(vec![section("X", vec![both, bare])]);
    let node = card(&built.scene, "done");
    let items = item_hits(&built, node);
    let (one, two) = (items[0], items[1]);
    // The code on line 1, the dot and the status on line 2.
    let code = text_rect(node, "K-1");
    assert!(code.y >= one.y + 4.0 && mid_y(code) < one.y + 22.0);
    let status = text_rect(node, "Confirming");
    assert!(mid_y(status) > one.y + 20.0);
    assert_eq!(status.x, code.x + 11.0, "the dot (6 pt) and a 5 pt gap");
    // Neither title nor status: the code alone, centred on the item.
    let alone = text_rect(node, "K-2");
    assert!((mid_y(alone) - mid_y(two)).abs() < 0.5);
}

// A status too long for the item is cut with an ellipsis inside it instead of running out of the card.
#[test]
fn a_long_status_stays_inside_the_item() {
    let status = "x".repeat(120);
    let item = link_item(
        "ABC-12",
        LinkKind::Ticket,
        Some("Fix parser"),
        Some(&status),
    );
    let built = open_list(vec![section("X", vec![item])]);
    let node = card(&built.scene, "done");
    let tag = text_rect(node, &status);
    let code = text_rect(node, "ABC-12");
    assert!(tag.x >= code.x + code.w, "{tag:?} starts right of {code:?}");
    assert!(
        tag.x + tag.w <= layout::CARD_INSET + layout::TEXT_W,
        "{tag:?} ends inside the item"
    );
}

#[test]
fn collapsing_drops_the_open_link_list() {
    // Re-homes the phase 5 `on_collapse` assertion: the view after the collapse has no list.
    let snap = snapshot(vec![tickets()]);
    let mut panel = open();
    panel.hovering = true;
    panel.open_menus.insert("done".into());
    let list_rows = |b: &Built| {
        targets(b, card(&b.scene, "done"))
            .iter()
            .filter(|t| matches!(t, Target::Link { .. }))
            .count()
    };
    assert_eq!(list_rows(&render(&snap, &panel)), 2);
    panel.hovering = false;
    panel.on_collapse();
    assert_eq!(render(&snap, &panel).scene.nodes.len(), 1, "just the pill");
    panel.hovering = true;
    assert_eq!(
        list_rows(&render(&snap, &panel)),
        1,
        "only the chip is left"
    );
}

fn closed(id: &str) -> ClosedSession {
    ClosedSession {
        id: id.into(),
        title: format!("title {id}"),
        cwd: "/work/repo".into(),
        branch: Some("main".into()),
        repo: None,
        closed_at: now() - Duration::from_secs(720),
    }
}

fn plain_row(c: &ClosedSession) -> ClosedRow {
    ClosedRow {
        id: c.id.clone(),
        title: c.title.clone(),
        folder: c.folder(),
        closed_at: Some(c.closed_at),
        session: c.clone(),
        procs: None,
    }
}

fn pgroup(key: &str, name: &str, kind: GroupKind, ports: &[u16], mb: u64) -> ProcGroup {
    ProcGroup {
        key: key.into(),
        kind,
        name: name.into(),
        command: name.into(),
        ports: ports.to_vec(),
        rss: mb * 1_048_576,
        cpu_percent: None,
        started_us: 0,
        members: vec![(10, 1)],
    }
}

fn command(key: &str, name: &str, ports: &[u16], mb: u64) -> ProcGroup {
    pgroup(key, name, GroupKind::Command, ports, mb)
}

fn session_procs(id: &str, commands: Vec<ProcGroup>, own_mb: u64) -> SessionProcs {
    SessionProcs {
        session: id.into(),
        commands,
        claude_and_mcp: Some(pgroup(
            &format!("{id}:claude"),
            "Claude và MCP",
            GroupKind::ClaudeAndMcp,
            &[],
            own_mb,
        )),
        pwd: None,
        started_us: 0,
    }
}

fn hovered(id: &str) -> PanelState {
    let mut panel = open();
    panel.hovering = true;
    panel.hovered_row = Some(id.into());
    panel
}

fn kill_key(session: &str, key: &str) -> SendKey {
    SendKey {
        detail: Some(key.into()),
        ..SendKey::new(session, SendKind::Kill)
    }
}

#[test]
fn live_suffix_text() {
    let suffix = |p: &SessionProcs| {
        layout::procs_suffix(p)
            .into_iter()
            .map(|(t, _)| t)
            .collect::<Vec<_>>()
    };
    let three = session_procs(
        "a",
        vec![
            command("a:1", "vite", &[5173], 100),
            command("a:2", "api", &[8080, 9000], 100),
        ],
        100,
    );
    assert_eq!(suffix(&three), [":5173 +2"]);
    let two = session_procs(
        "a",
        vec![
            command("a:1", "vite", &[5173], 100),
            command("a:2", "api", &[8080], 100),
        ],
        100,
    );
    assert_eq!(suffix(&two), [":5173 :8080"]);
    let bare = session_procs(
        "a",
        vec![
            command("a:1", "tsc", &[], 100),
            command("a:2", "x", &[], 100),
        ],
        100,
    );
    assert_eq!(suffix(&bare), ["2 lệnh nền"]);
    let heavy = session_procs("a", vec![command("a:1", "tsc", &[], 100)], 2600);
    assert_eq!(suffix(&heavy), ["1 lệnh nền", "2,6 GB"]);
    let only_heavy = session_procs("a", vec![], 2600);
    assert_eq!(suffix(&only_heavy), ["2,5 GB"]);
    assert!(suffix(&session_procs("a", vec![], 400)).is_empty());
    let mut hot = bare.clone();
    hot.commands[0].cpu_percent = Some(590.0);
    assert_eq!(
        layout::procs_suffix(&hot)
            .last()
            .map(|(t, c)| (t.as_str(), *c)),
        Some(("CPU cao", ThemeColor::Red))
    );

    // Drawn: the parts, a chevron, and one hit that opens the list.
    let mut snap = snapshot(vec![finished("a")]);
    snap.procs.insert("a".into(), heavy);
    let mut panel = open();
    let shut = render(&snap, &panel);
    let node = card(&shut.scene, "a").clone();
    assert!(texts(&node).contains(&"1 lệnh nền") && texts(&node).contains(&"2,6 GB"));
    assert!(symbols(&node).contains(&"chevron.right"));
    assert!(targets(&shut, &node).contains(&Target::ToggleProcs("a".into())));
    let (_, color) = text_cmd(&node, "2,6 GB").unwrap();
    assert_eq!(color.token, ThemeColor::Orange);
    panel.open_procs.insert("a".into());
    let opened = render(&snap, &panel);
    assert!(symbols(card(&opened.scene, "a")).contains(&"chevron.down"));
}

#[test]
fn closed_row_shows_count_and_bytes() {
    let mut snap = snapshot(vec![finished("a")]);
    let cs = closed("x");
    let procs = session_procs(
        "x",
        vec![
            command("x:1", "vite", &[3000], 412),
            command("x:2", "mock-auth-server.js", &[4010], 64),
        ],
        410,
    );
    snap.closed = vec![cs.clone()];
    snap.closed_rows = vec![ClosedRow {
        procs: Some(procs),
        ..plain_row(&cs)
    }];
    let mut panel = open();
    panel.closed_open = true;
    let built = render(&snap, &panel);
    let node = built
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "closed")
        .unwrap()
        .clone();
    assert!(texts(&node).contains(&"3 đang chạy · ") && texts(&node).contains(&"886 MB"));
    assert!(!texts(&node).contains(&"· 3 đang chạy"));
    assert!(targets(&built, &node).contains(&Target::ToggleProcs("x".into())));
    assert!(targets(&built, &node).contains(&Target::Resume("x".into())));
    assert_eq!(
        node.frame.h,
        layout::closed_height(&[(false, 3)], true),
        "the child rows stay closed until opened"
    );
    panel.open_procs.insert("x".into());
    let opened = render(&snap, &panel);
    let n = opened
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "closed")
        .unwrap();
    assert_eq!(n.frame.h, layout::closed_height(&[(true, 3)], true));
    let t = texts(n);
    assert!(t.contains(&"vite") && t.contains(&":3000") && t.contains(&"412 MB"));
    assert!(t.contains(&"Claude và MCP") && t.contains(&"410 MB"));

    // Collapsed list: the orange count joins the title.
    panel.closed_open = false;
    let shut = render(&snap, &panel);
    let n = shut
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "closed")
        .unwrap();
    let (_, color) = text_cmd(n, "· 3 đang chạy").unwrap();
    assert_eq!(color.token, ThemeColor::Orange);
}

fn closed_node(snap: &Snapshot) -> Node {
    let mut panel = open();
    panel.closed_open = true;
    render(snap, &panel)
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "closed")
        .unwrap()
        .clone()
}

#[test]
fn closed_row_with_a_long_title_draws_no_zero_width_text() {
    let mut cs = closed("x");
    cs.title = "/brainstorm-pro chỗ vì sao cần chốt nếu dài ko theo format thì hiển thị sao cho đẹp và dễ đọc".repeat(3);
    let procs = session_procs("x", vec![command("x:1", "vite", &[3000], 82)], 0);
    let mut snap = snapshot(vec![finished("a")]);
    snap.closed = vec![cs.clone()];
    snap.closed_rows = vec![ClosedRow {
        procs: Some(procs),
        ..plain_row(&cs)
    }];
    for cmd in &closed_node(&snap).cmds {
        // AppKit reads a zero width as no limit.
        match cmd {
            DrawCmd::Text { rect, text, .. } => {
                assert!(rect.w > 0.0, "{text:?} drawn at width {}", rect.w)
            }
            DrawCmd::Rich { rect, .. } => {
                assert!(rect.w > 0.0, "rich text drawn at width {}", rect.w)
            }
            _ => {}
        }
    }
}

#[test]
fn closed_row_with_a_busy_loop_shows_cpu_in_red_instead_of_bytes() {
    let cs = closed("x");
    let mut procs = session_procs("x", vec![command("x:1", "ugrep", &[], 40)], 10);
    procs.commands[0].cpu_percent = Some(590.0);
    let mut snap = snapshot(vec![finished("a")]);
    snap.closed = vec![cs.clone()];
    snap.closed_rows = vec![ClosedRow {
        procs: Some(procs),
        ..plain_row(&cs)
    }];
    let node = closed_node(&snap);
    let (_, color) = text_cmd(&node, "CPU cao").unwrap();
    assert_eq!(color.token, ThemeColor::Red);
    assert!(!texts(&node).contains(&"50 MB"));
}

#[test]
fn synthesized_closed_row_says_how_long_it_has_been_running() {
    let cs = closed("x");
    let mut procs = session_procs("x", vec![command("x:1", "vite", &[3000], 100)], 10);
    // Started 26 hours before `now()`.
    procs.started_us = (NOW - Duration::from_secs(26 * 3600)).as_micros() as u64;
    let mut snap = snapshot(vec![finished("a")]);
    snap.closed_rows = vec![ClosedRow {
        closed_at: None,
        procs: Some(procs),
        ..plain_row(&cs)
    }];
    let node = closed_node(&snap);
    assert!(
        texts(&node).iter().any(|t| t.starts_with("chạy từ 26")),
        "{:?}",
        texts(&node)
    );
    assert!(!texts(&node).iter().any(|t| t.starts_with("đóng")));
}

#[test]
fn kill_button_states() {
    let mut snap = snapshot(vec![finished("a")]);
    let procs = session_procs("a", vec![command("a:1", "vite", &[5173], 412)], 750);
    snap.procs.insert("a".into(), procs);
    let mut panel = hovered("a");
    panel.open_procs.insert("a".into());
    let key = "a:1";
    let kill = Target::Kill {
        session: "a".into(),
        key: key.into(),
    };
    let face = |snap: &Snapshot, panel: &PanelState| {
        let b = render(snap, panel);
        let node = card(&b.scene, "a").clone();
        (
            symbols(&node).contains(&"xmark"),
            texts(&node)
                .iter()
                .map(|t| t.to_string())
                .collect::<Vec<_>>(),
            targets(&b, &node),
        )
    };

    // Idle and hovered: the grey `✕` with the memory beside it.
    let (x, t, hits) = face(&snap, &panel);
    assert!(x && t.contains(&"412 MB".to_string()));
    assert!(hits.contains(&kill));
    // Not hovered: nothing to click.
    let (x, _, hits) = face(&snap, &{
        let mut p = panel.clone();
        p.hovered_row = None;
        p
    });
    assert!(!x && !hits.contains(&kill));
    // Armed: the red `Tắt` replaces the value and the next click kills.
    panel.kill_armed.insert(key.into(), now());
    let (x, t, hits) = face(&snap, &panel);
    assert!(!x && t.contains(&"Tắt".to_string()) && !t.contains(&"412 MB".to_string()));
    assert!(hits.contains(&kill));
    // Sending, then done but still listed: `Đang tắt…`, no hit.
    for state in [SendState::Sending, SendState::Sent] {
        snap.sends.insert(kill_key("a", key), (state, now()));
        let (_, t, hits) = face(&snap, &panel);
        assert!(t.contains(&"Đang tắt…".to_string()), "{state:?}");
        assert!(!hits.contains(&kill), "{state:?}");
    }
    // Failed: red text, and a click arms again.
    snap.sends
        .insert(kill_key("a", key), (SendState::Failed, now()));
    let (_, t, hits) = face(&snap, &panel);
    assert!(t.contains(&"Không tắt được".to_string()));
    assert!(hits.contains(&kill));
}

#[test]
fn a_click_on_the_failed_word_arms_a_process_row_at_once() {
    let mut snap = snapshot(vec![finished("a")]);
    let procs = session_procs("a", vec![command("a:1", "vite", &[5173], 412)], 750);
    snap.procs.insert("a".into(), procs);
    snap.sends
        .insert(kill_key("a", "a:1"), (SendState::Failed, now()));
    let mut panel = hovered("a");
    panel.open_procs.insert("a".into());
    panel
        .kill_armed
        .insert("a:1".into(), now() + Duration::from_millis(500));
    let b = render(&snap, &panel);
    let t = texts(card(&b.scene, "a"));
    assert!(
        t.contains(&"Tắt") && !t.contains(&"Không tắt được"),
        "{t:?}"
    );
}

#[test]
fn claude_and_mcp_row_of_live_session_has_no_kill_target() {
    let mut snap = snapshot(vec![finished("a")]);
    let procs = session_procs("a", vec![command("a:1", "vite", &[5173], 412)], 750);
    snap.procs.insert("a".into(), procs);
    let mut panel = hovered("a");
    panel.open_procs.insert("a".into());
    panel.kill_armed.insert("a:claude".into(), now());
    let b = render(&snap, &panel);
    let node = card(&b.scene, "a").clone();
    assert!(texts(&node).contains(&"Claude và MCP") && texts(&node).contains(&"750 MB"));
    for t in targets(&b, &node) {
        assert!(
            !matches!(&t, Target::Kill { key, .. } if key == "a:claude"),
            "{t:?}"
        );
    }
    // Only the command row has the `✕`.
    assert_eq!(symbols(&node).iter().filter(|s| **s == "xmark").count(), 1);
}

#[test]
fn the_closed_list_opens_rows_that_resume_and_show_their_send_state() {
    let mut snap = snapshot(vec![finished("done")]);
    snap.closed = vec![closed("c1"), closed("c2")];
    snap.closed_rows = snap.closed.iter().map(plain_row).collect();
    let mut panel = open();
    panel.hovering = true;
    let shut = render(&snap, &panel);
    let node = |b: &Built| {
        b.scene
            .nodes
            .iter()
            .find(|n| n.key.0 == "closed")
            .unwrap()
            .clone()
    };
    assert_eq!(
        node(&shut).frame.h,
        layout::closed_height(&[(false, 0); 2], false)
    );
    panel.closed_open = true;
    let open = render(&snap, &panel);
    let n = node(&open);
    assert_eq!(n.frame.h, layout::closed_height(&[(false, 0); 2], true));
    assert_eq!(
        targets(&open, &n),
        [
            Target::ToggleClosed,
            Target::Resume("c1".into()),
            Target::Resume("c2".into())
        ]
    );
    assert!(texts(&n).contains(&"đóng 12p"));
    assert_eq!(open.scene.size, expanded_size(&snap, &panel, &FakeMeasure));

    snap.sends.insert(
        SendKey::new("c1", SendKind::Resume),
        (SendState::Sending, now()),
    );
    snap.sends.insert(
        SendKey::new("c2", SendKind::Resume),
        (SendState::Failed, now()),
    );
    let busy = render(&snap, &panel);
    let n = node(&busy);
    assert!(texts(&n).contains(&"Đang mở…") && texts(&n).contains(&"Lỗi — đã copy lệnh"));
    assert_eq!(
        targets(&busy, &n),
        [Target::ToggleClosed, Target::Resume("c2".into())],
        "a row being opened has no hit"
    );
}

fn job(id: &str) -> BackgroundRow {
    BackgroundRow {
        id: id.into(),
        job_id: "a1b2c3d4".into(),
        name: "role_home".into(),
        cwd: "/Users/x/talo6-dct-frontend".into(),
        folder: "talo6-dct-frontend".into(),
        status: "idle".into(),
        since: None,
        started: None,
        pid: 1,
    }
}

#[test]
fn background_rows_say_the_status_in_words() {
    let mut snap = snapshot(vec![finished("a")]);
    snap.background = ["busy", "idle", "shell", "waiting"]
        .iter()
        .map(|st| {
            let mut j = job(st);
            j.status = (*st).into();
            j
        })
        .collect();
    let built = render(&snap, &open());
    let node = built
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "background")
        .unwrap()
        .clone();
    let t = texts(&node);
    for word in ["đang chạy", "đang chờ", "chạy lệnh nền", "chờ duyệt"] {
        let line = format!("talo6-dct-frontend · {word}");
        assert!(t.contains(&line.as_str()), "{word}");
    }
}

#[test]
fn the_background_group_has_a_title_and_per_row_buttons_with_send_state() {
    let mut snap = snapshot(vec![finished("a")]);
    snap.background = vec![job("j1"), job("j2")];
    let panel = open();
    let built = render(&snap, &panel);
    let node = built
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "background")
        .unwrap()
        .clone();
    assert_eq!(node.frame.h, layout::background_height(2));
    let t = texts(&node);
    assert!(t.contains(&"Chạy nền") && t.contains(&"2"));
    assert!(t.contains(&"role_home") && t.contains(&"talo6-dct-frontend · đang chờ"));
    assert_eq!(
        targets(&built, &node),
        [
            Target::StopJob("j1".into()),
            Target::AttachJob("j1".into()),
            Target::StopJob("j2".into()),
            Target::AttachJob("j2".into()),
        ]
    );
    assert_eq!(built.scene.size, expanded_size(&snap, &panel, &FakeMeasure));
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let click = |t: Target| {
        t.click(&ClickEnv {
            snap: &snap,
            panel: &panel,
            now,
            text: "",
            pr_prompt: "",
        })
    };
    assert_eq!(
        click(Target::AttachJob("j1".into())),
        Click::Action(Action::AttachJob(job("j1")))
    );
    assert_eq!(
        click(Target::StopJob("j1".into())),
        Click::Action(Action::StopJob(job("j1")))
    );
    assert_eq!(click(Target::StopJob("gone".into())), Click::Stale);

    snap.sends.insert(
        SendKey::new("j1", SendKind::Attach),
        (SendState::Sending, now),
    );
    snap.sends.insert(
        SendKey::new("j2", SendKind::StopJob),
        (SendState::Failed, now),
    );
    let busy = render(&snap, &panel);
    let n = busy
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "background")
        .unwrap()
        .clone();
    assert_eq!(
        targets(&busy, &n),
        [
            Target::StopJob("j1".into()),
            Target::StopJob("j2".into()),
            Target::AttachJob("j2".into())
        ],
        "a button being sent has no hit; a failed one can be retried"
    );
}

fn reply_runs(reply: &str) -> Vec<Run> {
    let mut s = finished("done");
    s.last_reply = Some(reply.into());
    let built = render(&snapshot(vec![s]), &open());
    card(&built.scene, "done")
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Rich { runs, .. } => Some(runs.clone()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn markdown_styles_without_links() {
    // Swift `TranscriptTests.markdownStylesWithoutLinks`.
    let runs = reply_runs("a **b** `c` [d](https://x.y)");
    let all: String = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(all, "a b c d");
    assert!(!all.contains("x.y"), "the link is dropped, its text kept");
    let d = runs.last().unwrap();
    assert_eq!(
        (d.bold, d.italic, d.mono),
        (false, false, false),
        "{runs:?}"
    );
    let open: String = reply_runs("**open")
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(open, "**open");
}

#[test]
fn markdown_code_runs_get_a_monospaced_font() {
    // Swift `TranscriptTests.markdownCodeRunsGetMonospacedFont`.
    let runs = reply_runs("plain **bold** `code`");
    let styled: Vec<_> = runs
        .iter()
        .filter(|r| r.mono)
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(styled, ["code"]);
    assert!(runs.iter().any(|r| r.bold && r.text == "bold" && !r.mono));
    let italic = reply_runs("an *emphasis* here");
    assert!(italic.iter().any(|r| r.italic && r.text == "emphasis"));
}

#[test]
fn a_shell_waiting_on_a_background_command_shows_the_hourglass() {
    // Re-homes the phase 5 `Theme.Symbols.status(s) == "hourglass"` assertion.
    let s = Session::new("sh", "sh", "/work/skills", "shell");
    assert_eq!(
        claude_sessions::theme::status_symbol(&s),
        "hourglass.circle.fill"
    );
    let built = render(&snapshot(vec![s]), &open());
    let _ = built;
    let mut panel = open();
    panel.hovering = true;
    let built = render(
        &snapshot(vec![Session::new("sh", "sh", "/w", "shell")]),
        &panel,
    );
    assert!(symbols(card(&built.scene, "sh")).contains(&"hourglass"));
}

#[test]
fn every_block_takes_the_height_the_size_model_gives_it() {
    use layout::{editor_height, link_list_height, question_height, reply_height};
    let mut panel = open();
    panel.hovering = true;
    panel.open_menus.insert("done".into());
    let mut multi = approval("appr");
    if let Some(PendingState::One(p)) = &mut multi.pending {
        p.text = "a\nb\nc".into();
    }
    let mut sessions = vec![multi, two_questions(), pr_session(), tickets(), busy("run")];
    sessions[3].id = "done".into();
    sessions[2].id = "pr".into();
    let snap = snapshot(sessions);
    let built = render(&snap, &panel);
    for s in &snap.sessions {
        let l = card_layout(s, &snap, &panel, &FakeMeasure);
        let node = card(&built.scene, &s.id);
        assert_eq!(node.frame.h, l.height, "{}", s.id);
        for p in &l.blocks {
            let want = match p.block {
                Block::Approval => l.approval.unwrap().height(false),
                Block::Question => {
                    let q = s.question.as_ref().unwrap();
                    question_height(q, layout::question_state(s, q), None)
                }
                Block::Reply => reply_height(
                    FakeMeasure
                        .measure(
                            s.last_reply.as_deref().unwrap(),
                            &layout::REPLY_FONT,
                            layout::TEXT_W,
                            2,
                        )
                        .h,
                ),
                Block::Prs => {
                    let g = layout::pr_groups(s, &snap);
                    let open = panel.open_prs.contains(&s.id);
                    layout::prs_height(g.rows.len(), g.done.len(), open)
                }
                Block::Chips => layout::CHIPS_H,
                Block::LinkList => link_list_height(s),
                Block::Editor => editor_height(),
                Block::SentLine => layout::sent_line_height(),
                Block::Procs => layout::procs_height(snap.procs[&s.id].row_count()),
                Block::Footer => layout::FOOTER_H,
                Block::Head | Block::Todo | Block::Activity => p.h,
            };
            assert_eq!(p.h, want, "{} {:?}", s.id, p.block);
        }
        let last = l.blocks.last().unwrap();
        assert!(last.y + last.h <= l.height);
        // Nothing the blocks draw reaches past the card.
        assert!(
            node.cmds.iter().all(|c| {
                // The row shape of a group's first / last row is pushed past the frame on purpose (the node clips it).
                let row_shape = matches!(c, DrawCmd::RoundedRect { rect, .. }
                    if rect.x == 0.0 && rect.w == layout::CARD_W);
                row_shape || bottom(c) <= l.height + 0.001
            }),
            "{} draws past its card",
            s.id
        );
        for f in &node.fields {
            assert!(f.rect.y + f.rect.h <= l.height);
        }
    }
}

fn approval_send(session: &str, state: SendState) -> (SendKey, (SendState, SystemTime)) {
    let mut key = SendKey::new(session, SendKind::Approve);
    key.detail = Some("t1".into());
    (key, (state, now()))
}

#[test]
fn the_approval_result_stays_as_a_sent_line_after_the_command_is_gone() {
    // Swift state `53-approval-sent-line`: a busy session, no pending command, an approve that was just sent.
    let plain = snapshot(vec![busy("run")]);
    let base = card_layout(&plain.sessions[0], &plain, &open(), &FakeMeasure).height;
    for (state, text) in [
        (SendState::Sending, "Đang gửi…"),
        (SendState::Sent, "Đã gửi ✓"),
        (SendState::Failed, "Lỗi — bấm thử lại"),
    ] {
        let mut snap = snapshot(vec![busy("run")]);
        let (k, v) = approval_send("run", state);
        snap.sends.insert(k, v);
        let (built, l) = only_card(&snap, &open());
        assert!(l.find(Block::SentLine).is_some());
        assert_eq!(l.height - base, layout::SENT_LINE_H);
        assert!(texts(card(&built.scene, "run")).contains(&text), "{text}");
    }
    // While the command is still pending, the approval block shows and no line.
    let mut snap = snapshot(vec![approval("appr")]);
    let (k, v) = approval_send("appr", SendState::Sent);
    snap.sends.insert(k, v);
    let (_, l) = only_card(&snap, &open());
    assert!(l.find(Block::SentLine).is_none() && l.find(Block::Approval).is_some());
}

fn long_list(n: usize) -> Snapshot {
    snapshot((0..n).map(|i| finished(&format!("s{i}"))).collect())
}

#[test]
fn a_long_list_scrolls_under_the_header_with_the_content_height_of_all_cards() {
    let snap = long_list(30);
    let panel = open();
    let built = render(&snap, &panel);
    let l = expanded_layout(&snap, &panel, &FakeMeasure);
    assert_eq!(built.scene.size.h, layout::MAX_EXPANDED_HEIGHT);
    let scrolls: Vec<_> = built
        .scene
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.scroll.is_some())
        .collect();
    assert_eq!(scrolls.len(), 1);
    let (at, node) = scrolls[0];
    let top = layout::PANEL_PAD + layout::header_height();
    assert_eq!(node.frame.y, top);
    assert_eq!(node.frame.h, built.scene.size.h - top);
    let cards_h: f64 = l
        .items
        .iter()
        .filter_map(|i| match i {
            layout::Item::Card { layout, .. } => Some(layout.height + layout::CARD_GAP),
            _ => None,
        })
        .sum();
    let content = node.scroll.unwrap();
    assert_eq!(
        content.h,
        layout::section_title_height() + cards_h + layout::PANEL_PAD
    );
    // The panel and header stay outside; every card and section is inside.
    let keys = |r: std::ops::Range<usize>| -> Vec<&str> {
        built.scene.nodes[r]
            .iter()
            .map(|n| n.key.0.as_str())
            .collect()
    };
    assert_eq!(keys(0..at), ["panel", "header"]);
    assert_eq!(card_keys(&built.scene).len(), 30);
    assert!(
        built.scene.nodes[at + 1..]
            .iter()
            .all(|n| n.scroll.is_none())
    );

    let short = render(&long_list(2), &panel);
    assert!(short.scene.nodes.iter().all(|n| n.scroll.is_none()));
}

#[test]
fn tooltips_list_the_agents_and_describe_the_ticket_chips() {
    let mut run = busy("run");
    run.agents = vec!["explore src".into(), "review diff".into()];
    let mut panel = open();
    panel.hovered_row = Some("run".into());
    let built = render(&snapshot(vec![run]), &panel);
    let node = card(&built.scene, "run");
    let tip = node
        .tips
        .iter()
        .find(|t| t.text.contains("explore src"))
        .expect("agent tip");
    assert_eq!(tip.text, "explore src\nreview diff");
    assert!(
        node.tips.iter().any(|t| t.text == "Dừng (bấm hai lần)"),
        "the stop button explains itself"
    );

    let mut s = tickets();
    s.links[0].help = Some("ABC-12 · Fix parser · In Progress".into());
    // The open list shows the items, not the chips: the item's tip is its help text, else its own text.
    s.menu[0].items[0].help = s.links[0].help.clone();
    let mut panel = open();
    panel.open_menus.insert("done".into());
    let built = render(&snapshot(vec![s]), &panel);
    let tips: Vec<&str> = card(&built.scene, "done")
        .tips
        .iter()
        .map(|t| t.text.as_str())
        .collect();
    assert!(
        tips.contains(&"ABC-12 · Fix parser · In Progress"),
        "{tips:?}"
    );
    // A menu row without help text shows its own text.
    assert!(tips.contains(&"ABC-9"), "{tips:?}");
}

#[test]
fn pr_tags_carry_their_help_and_the_disabled_ask_button_says_why() {
    let mut s = pr_session();
    s.prs[0].title = Some("Fix the parser".into());
    s.status = "busy".into();
    let built = render(&snapshot(vec![s]), &open());
    let tips: Vec<&str> = card(&built.scene, "done")
        .tips
        .iter()
        .map(|t| t.text.as_str())
        .collect();
    assert!(tips.contains(&"Fix the parser"), "{tips:?}");
    assert!(
        tips.contains(&"Chỉ gửi được khi Claude đã xong lượt"),
        "{tips:?}"
    );
}

#[test]
fn the_pr_number_opens_its_pull_request() {
    let mut s = pr_session();
    for (i, p) in s.prs.iter_mut().enumerate() {
        p.title = Some(format!("Title {i}"));
    }
    let prs = s.prs.clone();
    // The merged PR's item is in the fold.
    let built = render(&snapshot(vec![s]), &unfolded());
    let node = card(&built.scene, "done");
    for (i, p) in prs.iter().enumerate() {
        let tip = node
            .tips
            .iter()
            .find(|t| t.text == format!("Title {i}"))
            .expect("the PR number has its title tip");
        let at = claude_sessions_core::scene::Point {
            x: tip.rect.x + tip.rect.w / 2.0,
            y: tip.rect.y + tip.rect.h / 2.0,
        };
        let hit = node.hits.iter().find(|h| h.rect.contains(at)).unwrap();
        assert_eq!(
            built.targets.get(hit.id).unwrap(),
            &Target::Link {
                session: "done".into(),
                url: p.url.clone()
            }
        );
    }
}

#[test]
fn a_ticket_icon_is_an_image_once_its_bytes_are_in_the_snapshot() {
    let mut snap = snapshot(vec![tickets()]);
    let icon = url("https://x.atlassian.net/icon.png");
    let built = render(&snap, &open());
    assert!(built.scene.images.is_empty());
    assert!(
        !card(&built.scene, "done")
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Image { .. }))
    );
    snap.issue_icons.insert(icon.clone(), vec![1, 2, 3]);
    let built = render(&snap, &open());
    let images: Vec<_> = card(&built.scene, "done")
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Image { key, rect } => Some((key.clone(), *rect)),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].0, icon.as_str());
    assert_eq!(
        built.scene.images.get(icon.as_str()).map(|b| b.as_slice()),
        Some(&[1u8, 2, 3][..])
    );
    // The placeholder square is gone.
    assert!(!card(&built.scene, "done").cmds.iter().any(
        |c| matches!(c, DrawCmd::RoundedRect { rect, .. } if rect.w == 12.0 && rect.h == 12.0)
    ));
}

#[test]
fn keyboard_mode_rings_the_selected_card_and_shows_the_key_hint() {
    let snap = snapshot(vec![question("ask"), finished("done")]);
    let mut panel = open();
    let none = render(&snap, &panel);
    assert!(
        none.scene.nodes.iter().all(|n| n.key.0 != "key-hint"),
        "no hint outside keyboard mode"
    );
    panel.keyboard = true;
    panel.selected = Some("ask".into());
    let built = render(&snap, &panel);
    let ring = |id: &str| {
        card(&built.scene, id).cmds.iter().any(|c| {
            matches!(c, DrawCmd::RoundedRect { stroke: Some(s), .. } if s.token == ThemeColor::Accent)
        })
    };
    assert!(ring("ask"), "the selected card has the Accent border");
    assert!(!ring("done"));
    let hint = built
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "key-hint")
        .expect("keyboard mode shows the hint line");
    assert_eq!(
        texts(hint),
        ["↑↓ chọn thẻ · ↩ nhảy tới pane · R trả lời · Esc đóng"]
    );
    assert_eq!(
        built.scene.size.h - none.scene.size.h,
        layout::KEY_HINT_H,
        "the hint line is part of the size model"
    );
}

#[test]
fn ticket_chips_that_do_not_fit_collapse_into_a_plus_chip_inside_the_card() {
    let mut s = tickets();
    s.links = (101..=112)
        .map(|n| SessionLink {
            label: format!("T6IR-{n} In Progress"),
            url: url(&format!("https://x.atlassian.net/browse/T6IR-{n}")),
            help: None,
            icon_url: None,
            tone: None,
        })
        .collect();
    let snap = snapshot(vec![s]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "done");
    let more = texts(node)
        .into_iter()
        .find(|t| t.starts_with('+'))
        .expect("a +N chip");
    let shown = texts(node)
        .iter()
        .filter(|t| t.starts_with("T6IR-"))
        .count();
    assert_eq!(more, format!("+{}", 12 - shown));
    assert!(shown > 0 && shown < 12);
    let edge = layout::CARD_W - layout::CARD_PAD_RIGHT;
    for c in &node.cmds {
        if let DrawCmd::RoundedRect { rect, .. } = c
            && rect.x > 0.0
        {
            assert!(
                rect.x + rect.w <= edge + 0.01,
                "{rect:?} runs past the card"
            );
        }
    }
    // Every chip is still reachable: the `+N` chip opens the list.
    let t = targets(&built, node);
    assert!(t.iter().filter(|t| matches!(t, Target::Menu(_))).count() >= 2);
}

#[test]
fn the_waiting_badge_is_a_circle_for_one_digit_and_a_capsule_for_two() {
    let badge = |n: usize| {
        let snap = snapshot((0..n).map(|i| approval(&format!("a{i}"))).collect());
        let built = render(&snap, &PanelState::new());
        let pill = &built.scene.nodes[0];
        pill.cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::RoundedRect {
                    rect,
                    fill: Some(f),
                    ..
                } if f.token == ThemeColor::Red => Some(*rect),
                _ => None,
            })
            .unwrap()
    };
    let one = badge(1);
    assert_eq!(one.w, one.h);
    let many = badge(12);
    assert!(many.w > many.h);
}

#[test]
fn a_status_icon_is_a_solid_circle_with_a_plain_glyph() {
    let snap = snapshot(vec![finished("done")]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "done");
    assert!(symbols(node).contains(&"checkmark"));
    assert!(node.cmds.iter().any(|c| matches!(c,
        DrawCmd::RoundedRect { rect, fill: Some(f), .. }
            if rect.w == rect.h && f.token == ThemeColor::Orange && f.alpha == 1.0)));
}

#[test]
fn panel_node_has_shadow() {
    let (snap, _) = mixed();
    let built = render(&snap, &open());
    let panel = built.scene.nodes.iter().find(|n| n.key.0 == "panel");
    assert_eq!(panel.and_then(|n| n.shadow), Some(theme::PANEL_SHADOW));
}

#[test]
fn pill_node_has_shadow() {
    let (mut snap, _) = mixed();
    snap.bg_opacity = *claude_sessions::settings::BG_OPACITIES.last().unwrap();
    let built = render(&snap, &PanelState::default());
    assert_eq!(built.scene.nodes[0].shadow, Some(theme::PILL_SHADOW));
}

#[test]
fn pill_follows_background_opacity() {
    let full = claude_sessions::theme::CARD_OPACITY;
    assert_eq!(
        *claude_sessions::settings::BG_OPACITIES.last().unwrap(),
        full
    );
    let mut hit_rects = Vec::new();
    for o in [0.0, 0.25, full] {
        let (mut snap, _) = mixed();
        snap.bg_opacity = o;
        let built = render(&snap, &PanelState::default());
        let node = &built.scene.nodes[0];
        let Some(DrawCmd::RoundedRect { fill, stroke, .. }) = node.cmds.first() else {
            panic!("the pill starts with its background");
        };
        let fill = fill.unwrap();
        let stroke = stroke.unwrap();
        assert_eq!(
            (fill.token, stroke.token),
            (ThemeColor::Glass, ThemeColor::GlassEdge)
        );
        // `Glass` carries the alpha of the designed look: at `full` the fill is exactly `Glass`.
        assert!((fill.alpha - o / full).abs() < 1e-9, "fill {o}");
        assert!((stroke.alpha - o / full).abs() < 1e-9, "stroke {o}");
        let shadow = node.shadow.expect("the pill keeps its shadow");
        assert!(
            (shadow.color.alpha - theme::PILL_SHADOW.color.alpha * o / full).abs() < 1e-9,
            "shadow {o}"
        );
        hit_rects.push((node.frame, node.hits.clone()));
    }
    assert!(hit_rects.windows(2).all(|w| w[0] == w[1]));
}

#[test]
fn background_opacity_change_rebuilds_the_collapsed_pill() {
    let (mut snap, _) = mixed();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let mut gate = claude_sessions::rebuild::RebuildGate::default();
    gate.built(&snap, &PanelState::default(), false, now);
    assert!(!gate.needs_rebuild(&snap, false, now));
    snap.bg_opacity = 0.0;
    assert!(gate.needs_rebuild(&snap, false, now));
}

#[test]
fn shadows_fit_the_margin() {
    for s in [theme::PANEL_SHADOW, theme::PILL_SHADOW] {
        assert!(s.radius + s.offset.y.abs() <= layout::MARGIN, "{s:?}");
    }
}

#[test]
fn other_nodes_have_no_shadow() {
    let (snap, _) = mixed();
    let built = render(&snap, &open());
    for node in built.scene.nodes.iter().filter(|n| n.key.0 != "panel") {
        assert!(node.shadow.is_none(), "{}", node.key.0);
    }
}

fn fixture_built(name: &str) -> Built {
    fixture_built_with(name, |_| {})
}

fn fixture_built_with(name: &str, tweak: impl Fn(&mut Snapshot)) -> Built {
    let (mut snap, panel) = fixture_state(name);
    tweak(&mut snap);
    let clock = |_: SystemTime| "14:30".to_string();
    build(&View {
        snap: &snap,
        panel: &panel,
        measure: &FakeMeasure,
        now: claude_sessions_core::fixtures::view_now(
            name,
            claude_sessions_core::fixtures::fixed_now(),
        ),
        clock: &clock,
    })
}

fn option_hit_rects(b: &Built, node: &Node) -> Vec<claude_sessions_core::scene::Rect> {
    node.hits
        .iter()
        .filter(|h| matches!(b.targets.get(h.id), Some(Target::PickOption { .. })))
        .map(|h| h.rect)
        .collect()
}

#[test]
fn question_rows_are_one_line() {
    let built = fixture_built("question-4-two-questions");
    let node = built
        .scene
        .nodes
        .iter()
        .find(|n| {
            n.hits
                .iter()
                .any(|h| matches!(built.targets.get(h.id), Some(Target::PickOption { .. })))
        })
        .unwrap();
    let rows = option_hit_rects(&built, node);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.h == layout::OPTION_ROW_H), "{rows:?}");
    let numbers: Vec<&str> = texts(node)
        .into_iter()
        .filter(|t| t.len() == 1 && t.chars().all(|c| c.is_ascii_digit()))
        .collect();
    let want: Vec<String> = (1..=rows.len()).map(|n| n.to_string()).collect();
    assert_eq!(numbers, want, "option numbers 1..n in order");
    // Only a picked row has an `Accent` radio disc; no option row has a row-wide fill.
    let fills = |node: &Node| {
        node.cmds
            .iter()
            .filter(|c| {
                matches!(c, DrawCmd::RoundedRect { rect, fill: Some(f), .. }
                    if f.token == ThemeColor::Accent && rect.w == 14.0 && rect.h == 14.0)
            })
            .count()
    };
    let (_, panel) = fixture_state("question-4-two-questions");
    let picked: usize = panel.answers.values().flatten().map(Vec::len).sum();
    assert_eq!(fills(node), picked, "only picked rows have a fill");
    // No row-wide filled rect of any colour sits at an unpicked row.
    let filled_at_unpicked = node
        .cmds
        .iter()
        .filter(|c| {
            matches!(c, DrawCmd::RoundedRect { rect, fill: Some(f), .. }
                if rect.w == rows[0].w && f.alpha > 0.0
                    && rows.iter().any(|r| r.y == rect.y))
        })
        .count();
    assert_eq!(filled_at_unpicked, 0, "unpicked rows have no fill");
}

fn fixture_state(name: &str) -> (Snapshot, PanelState) {
    let (_, f) = claude_sessions_core::fixtures::STATES
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    f(dir.path(), claude_sessions_core::fixtures::fixed_now())
}

#[test]
fn long_option_description_stays_one_line() {
    let mut s = two_questions();
    let long = "x".repeat(300);
    s.question.as_mut().unwrap().questions[0].options[0].description = Some(long.clone());
    let snap = snapshot(vec![s]);
    let (built, _) = only_card(&snap, &open());
    let node = card(&built.scene, "ask");
    let rows = option_hit_rects(&built, node);
    assert!(rows.iter().all(|r| r.h == layout::OPTION_ROW_H));
    let desc = node
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text {
                text, max_lines, ..
            } if *text == long => Some(*max_lines),
            _ => None,
        })
        .expect("the description is drawn");
    assert_eq!(desc, 1);
    assert!(
        node.tips
            .iter()
            .any(|t| t.text == long && t.rect.h == layout::OPTION_ROW_H)
    );
}

#[test]
fn countdown_is_not_mono() {
    let (built, _) = only_card(&snapshot(vec![two_questions()]), &open());
    let node = card(&built.scene, "ask");
    let font = node
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { text, font, .. } if text.starts_with("còn ") => Some(*font),
            _ => None,
        })
        .unwrap();
    assert!(!font.mono);
}

#[test]
fn the_expanded_header_has_no_claude_title() {
    let built = fixture_built("07-mixed-hover");
    let header = built
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "header")
        .unwrap();
    assert!(!texts(header).contains(&"Claude"));
}

#[test]
fn pill_group_gaps_are_equal() {
    let built = fixture_built("06-mixed-collapsed");
    let node = &built.scene.nodes[0];
    // Group content in draw order: [x0, x1] per group; a group starts at the first cmd after a text cmd that is a count.
    let mut spans: Vec<(f64, f64)> = Vec::new();
    let mut start: Option<f64> = None;
    for c in &node.cmds {
        match c {
            DrawCmd::Symbol { rect, .. } => start = Some(rect.x),
            DrawCmd::RoundedRect {
                rect,
                fill: Some(f),
                ..
            } if f.token != ThemeColor::Glass && rect.h <= 18.0 => start = Some(rect.x),
            DrawCmd::Text {
                rect, text, align, ..
            } if text.chars().all(|c| c.is_ascii_digit()) => {
                let s = start.take().unwrap_or(rect.x);
                // The badge is a capsule that holds its digit: it ends where its own rect ends. Left-aligned digits end
                // after their ink (`PILL_DIGIT_W` per digit), not at the end of their rect.
                let end = if *align == Align::Left {
                    rect.x + layout::PILL_DIGIT_W * text.len() as f64
                } else {
                    rect.x + rect.w
                };
                spans.push((s, end));
            }
            _ => {}
        }
    }
    assert!(spans.len() >= 3, "{spans:?}");
    let gaps: Vec<f64> = spans.windows(2).map(|w| w[1].0 - w[0].1).collect();
    assert!(
        gaps.iter().all(|g| (g - gaps[0]).abs() <= 0.5),
        "{gaps:?} {spans:?}"
    );
}

/// `FakeMeasure` with a narrow `1`, like a proportional font.
struct NarrowOne;

impl TextMeasure for NarrowOne {
    fn measure(
        &self,
        text: &str,
        font: &claude_sessions_core::scene::FontSpec,
        max_width: f64,
        max_lines: u32,
    ) -> claude_sessions_core::geometry::Size {
        let mut size = FakeMeasure.measure(text, font, max_width, max_lines);
        size.w -= 3.0 * text.matches('1').count() as f64;
        size
    }
}

#[test]
fn shortcut_label_stays_put_while_the_countdown_ticks() {
    let shortcut_x = |elapsed: u64| {
        let mut s = two_questions();
        let created = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 - elapsed);
        s.question.as_mut().unwrap().created_at = created;
        let snap = snapshot(vec![s]);
        let clock = |_: SystemTime| "14:30".to_string();
        let built = build(&View {
            snap: &snap,
            panel: &open(),
            measure: &NarrowOne,
            now: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000),
            clock: &clock,
        });
        let node = card(&built.scene, "ask");
        let countdown = texts(node)
            .into_iter()
            .find(|t| t.starts_with("còn "))
            .map(str::to_string)
            .unwrap();
        let x = node
            .cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::Text { rect, text, .. } if text == "⌘↩" => Some(rect.x),
                _ => None,
            })
            .unwrap();
        (countdown, x)
    };
    let (a, ax) = shortcut_x(9);
    let (b, bx) = shortcut_x(112);
    assert_eq!((a.as_str(), b.as_str()), ("còn 1:51", "còn 0:08"));
    assert_eq!(ax, bx);
}

#[test]
fn panel_node_is_glass() {
    let built = fixture_built("07-mixed-hover");
    let panel = built
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "panel")
        .unwrap();
    assert_eq!(
        panel.material,
        Some(Material::Glass {
            corner: 20.0,
            alpha: 1.0
        })
    );
    let Some(DrawCmd::RoundedRect {
        fill: Some(fill),
        stroke: Some(stroke),
        radius,
        ..
    }) = panel.cmds.first()
    else {
        panic!("the panel starts with its background");
    };
    assert_eq!(fill.token, ThemeColor::Glass);
    assert_eq!(stroke.token, ThemeColor::GlassEdge);
    // The edge is inset by half its 1 pt stroke.
    assert_eq!(*radius, 19.5);
}

#[test]
fn pill_glass_follows_opacity() {
    let full = theme::CARD_OPACITY;
    for (o, want) in [(0.0, 0.0), (0.25, 0.25 / full), (full, 1.0)] {
        let built = fixture_built_with("06-mixed-collapsed", |s| s.bg_opacity = o);
        let pill = &built.scene.nodes[0];
        assert_eq!(pill.key.0, "pill");
        let Some(Material::Glass { corner, alpha }) = pill.material else {
            panic!("the pill is glass");
        };
        assert_eq!(corner, 15.0);
        assert!((alpha - want).abs() < 1e-9, "alpha {alpha} at {o}");
        let Some(DrawCmd::RoundedRect {
            fill: Some(fill), ..
        }) = pill.cmds.first()
        else {
            panic!("the pill starts with its tint");
        };
        assert_eq!(fill.token, ThemeColor::Glass);
        assert!((fill.alpha - want).abs() < 1e-9, "tint {o}");
    }
}

#[test]
fn only_pill_and_panel_have_material() {
    for name in ["06-mixed-collapsed", "07-mixed-hover", "closed-2-open"] {
        let built = fixture_built(name);
        for node in &built.scene.nodes {
            let glass = node.key.0 == "pill" || node.key.0 == "panel";
            assert_eq!(node.material.is_some(), glass, "{name}: {}", node.key.0);
        }
    }
}

#[test]
fn section_labels_sentence_case() {
    let built = fixture_built("07-mixed-hover");
    let all: Vec<&str> = built.scene.nodes.iter().flat_map(texts).collect();
    for label in ["Cần bạn", "Xong", "Đang chạy"] {
        assert!(all.contains(&label), "{label} in {all:?}");
    }
    for label in ["CẦN BẠN", "XONG", "ĐANG CHẠY"] {
        assert!(!all.iter().any(|t| t.contains(label)), "{label} in {all:?}");
    }
}

#[test]
fn header_groups_quota_and_counts_on_the_right() {
    let (mut snap, panel) = mixed();
    snap.quota = Some(claude_sessions_core::quota::Quota {
        five_hour: 78,
        five_hour_reset: now(),
        weekly: 40,
        weekly_reset: now(),
        forecast: None,
    });
    let built = render(&snap, &panel);
    let header = built
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "header")
        .unwrap();
    assert_eq!(header.frame.h, layout::HEADER_HEIGHT);
    // The whole group stays in the right half of the header; the reset note drops when it would not fit there.
    let left_edge = header.frame.w / 2.0;
    let rect_of = |want: &str| {
        header.cmds.iter().find_map(|c| match c {
            DrawCmd::Text { rect, text, .. } if text == want => Some(*rect),
            _ => None,
        })
    };
    let quota: Vec<Rect> = ["5h", "78%", "Tuần", "40%"]
        .iter()
        .map(|t| rect_of(t).unwrap_or_else(|| panic!("no {t}")))
        .collect();
    assert!(
        !header
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Text { text, .. } if text.starts_with("· reset"))),
        "the reset note gives way first"
    );
    let rings = header
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Arc { .. }))
        .count();
    assert_eq!(rings, 4, "two rings, a track and a sweep each");
    assert!(quota[0].x < quota[1].x && quota[1].x < quota[2].x);
    let counts: Vec<Rect> = header
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { rect, text, .. } if text.chars().all(|c| c.is_ascii_digit()) => {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert!(!counts.is_empty());
    for r in quota.iter().chain(&counts) {
        assert!(r.x >= left_edge, "{r:?} is left of {left_edge}");
    }
    // The hairline between the two quotas is the other 0.5 pt one: the divider to the counts is the right-most.
    let divider = header
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                fill: Some(f),
                ..
            } if rect.w == 0.5 && f.token == ThemeColor::Separator => Some(*rect),
            _ => None,
        })
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .expect("a 0.5 pt divider");
    let quota_max = quota.iter().map(|r| r.x + r.w).fold(f64::MIN, f64::max);
    let counts_min = counts.iter().map(|r| r.x).fold(f64::MAX, f64::min);
    assert!(
        quota_max < divider.x && divider.x < counts_min,
        "{quota_max} < {} < {counts_min}",
        divider.x
    );
}

fn header_texts(built: &Built) -> Vec<String> {
    let header = built
        .scene
        .nodes
        .iter()
        .find(|n| n.key.0 == "header")
        .unwrap();
    header
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

// These pin which part gives way at the 560 pt panel with FakeMeasure's 7 pt-per-char widths; a real font changes
// the widths, not the order.
#[test]
fn a_forecast_outlives_the_weekly_quota_when_the_block_must_shrink() {
    let texts = header_texts(&fixture_built("quota-3-high-forecast"));
    assert!(
        texts.iter().any(|t| t == "hết ~14:30"),
        "the forecast stays: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "Tuần"),
        "the weekly quota gives way first: {texts:?}"
    );
}

#[test]
fn the_reset_note_stays_when_the_quota_fits_without_counts() {
    let mut snap = snapshot(vec![]);
    snap.quota = Some(claude_sessions_core::quota::Quota {
        five_hour: 40,
        five_hour_reset: now(),
        weekly: 20,
        weekly_reset: now(),
        forecast: None,
    });
    let texts = header_texts(&render(&snap, &open()));
    assert!(
        texts.iter().any(|t| t.starts_with("· reset")),
        "the reset note fits and stays: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Tuần"), "{texts:?}");
}

/// Every quota and count element of the header lies in its right half (the notch sits over the left half); the reset
/// note, then the weekly part, are what give way.
#[test]
fn header_quota_and_counts_stay_in_the_right_half() {
    for name in [
        "quota-1-normal",
        "quota-2-warn",
        "quota-3-high-forecast",
        "07-mixed-hover",
        "11-pending-hover",
        "35-background-agents",
    ] {
        // The count-heavy fixtures get a quota with a forecast, the widest note.
        let built = fixture_built_with(name, |snap| {
            snap.quota
                .get_or_insert(claude_sessions_core::quota::Quota {
                    five_hour: 97,
                    five_hour_reset: now(),
                    weekly: 40,
                    weekly_reset: now(),
                    forecast: Some(now()),
                });
        });
        let header = built
            .scene
            .nodes
            .iter()
            .find(|n| n.key.0 == "header")
            .unwrap();
        let mid = header.frame.w / 2.0;
        let mut texts = Vec::new();
        for cmd in &header.cmds {
            match cmd {
                DrawCmd::Text { rect, text, .. } => {
                    texts.push(text.as_str());
                    assert!(
                        rect.x >= mid,
                        "{name}: {text:?} at {} is left of {mid}",
                        rect.x
                    );
                }
                DrawCmd::Symbol { rect, .. } => assert!(rect.x >= mid, "{name}: symbol {rect:?}"),
                DrawCmd::Arc { center, radius, .. } => {
                    assert!(center.x - radius >= mid, "{name}: ring at {center:?}")
                }
                _ => {}
            }
        }

        assert!(
            texts.contains(&"5h"),
            "{name}: the 5h quota stays: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.ends_with('%')),
            "{name}: its percent stays: {texts:?}"
        );
    }
}

// ---- phase 4: grouped rows, buttons and fields ----

use claude_sessions_core::scene::{Color, Point, Rect};

/// The first rounded rect of a card with a `Group` fill: the row's background, as `(rect, radius)`.
fn group_bg(node: &Node) -> (Rect, f64) {
    node.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                radius,
                fill: Some(f),
                ..
            } if f.token == ThemeColor::Group => Some((*rect, *radius)),
            _ => None,
        })
        .expect("a row draws its Group background")
}

fn text_cmd<'a>(node: &'a Node, want: &str) -> Option<(&'a Rect, &'a Color)> {
    node.cmds.iter().find_map(|c| match c {
        DrawCmd::Text {
            rect, text, color, ..
        } if text == want => Some((rect, color)),
        _ => None,
    })
}

#[test]
fn rows_in_a_section_touch() {
    let (snap, panel) = mixed();
    let scene = render(&snap, &panel).scene;
    let mut checked = 0;
    for (_, ids) in snap.sections() {
        for pair in ids.windows(2) {
            let (a, b) = (card(&scene, &pair[0]).frame, card(&scene, &pair[1]).frame);
            assert_eq!(b.y, a.y + a.h, "{} touches {}", pair[1], pair[0]);
            checked += 1;
        }
    }
    assert_eq!(checked, 2, "two sections hold two rows");
    assert_eq!(layout::CARD_GAP, 0.0);
}

#[test]
fn group_corners_first_and_last() {
    let scene = render(&long_list(3), &open()).scene;
    let (first, mid, last) = (card(&scene, "s0"), card(&scene, "s1"), card(&scene, "s2"));
    // Nodes clip to their frame: a 13 pt rounded rect pushed past the edge that stays square leaves only the other corners round.
    let (r, radius) = group_bg(first);
    assert_eq!((radius, r.y), (13.0, 0.0));
    assert!(r.y + r.h > first.frame.h, "the bottom corners are clipped");
    let (r, radius) = group_bg(last);
    assert_eq!(radius, 13.0);
    assert!(r.y < 0.0 && r.y + r.h == last.frame.h, "{r:?}");
    let (r, radius) = group_bg(mid);
    assert_eq!(radius, 0.0);
    assert_eq!((r.y, r.h), (0.0, mid.frame.h));
    let one = render(&long_list(1), &open()).scene;
    let (r, radius) = group_bg(card(&one, "s0"));
    assert_eq!(radius, 13.0);
    assert_eq!((r.y, r.h), (0.0, card(&one, "s0").frame.h));
}

#[test]
fn separator_inset_to_text_column() {
    let scene = render(&long_list(3), &open()).scene;
    let seps = |node: &Node| -> Vec<Rect> {
        node.cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::RoundedRect {
                    rect,
                    fill: Some(f),
                    ..
                } if f.token == ThemeColor::Separator => Some(*rect),
                _ => None,
            })
            .collect()
    };
    assert!(
        seps(card(&scene, "s0")).is_empty(),
        "the first row has none"
    );
    for id in ["s1", "s2"] {
        let want = Rect::new(
            layout::CARD_INSET,
            0.0,
            layout::CARD_W - layout::CARD_INSET,
            0.5,
        );
        assert_eq!(seps(card(&scene, id)), [want], "{id}");
    }
    assert_eq!(layout::CARD_INSET, 40.0);
}

#[test]
fn hover_fixtures_show_their_quick_button() {
    for (name, id, target) in [
        ("10-last-reply-hover", "a", Target::Reply("a".into())),
        ("12-actions-hover", "f", Target::Stop("f".into())),
    ] {
        let (_, panel) = fixture_state(name);
        assert_eq!(panel.hovered_row.as_deref(), Some(id), "{name}");
        let built = fixture_built(name);
        let node = card(&built.scene, id);
        assert!(targets(&built, node).contains(&target), "{name}");
        assert!(
            built
                .scene
                .nodes
                .iter()
                .filter(|n| n.key.0.starts_with("card-") && n.key.0 != format!("card-{id}"))
                .all(|n| targets(&built, n)
                    .iter()
                    .all(|t| !matches!(t, Target::Reply(_) | Target::Stop(_)))),
            "{name}: only the hovered row shows a quick button"
        );
    }
}

#[test]
fn hovered_row_shows_actions() {
    let (snap, mut panel) = mixed();
    let quiet = render(&snap, &panel);
    for id in ["done", "run"] {
        let t = targets(&quiet, card(&quiet.scene, id));
        assert_eq!(t, [Target::Jump(id.into())], "{id} has no button at rest");
    }
    assert!(!symbols(card(&quiet.scene, "done")).contains(&"arrowshape.turn.up.left"));
    assert!(!symbols(card(&quiet.scene, "run")).contains(&"stop.fill"));
    panel.hovered_row = Some("done".into());
    let hover = render(&snap, &panel);
    let done = card(&hover.scene, "done");
    assert!(symbols(done).contains(&"arrowshape.turn.up.left"));
    assert_eq!(
        targets(&hover, done),
        [Target::Reply("done".into()), Target::Jump("done".into())]
    );
    assert_eq!(
        targets(&hover, card(&hover.scene, "run")),
        [Target::Jump("run".into())],
        "only the hovered row shows its button"
    );
    panel.hovered_row = Some("run".into());
    let hover = render(&snap, &panel);
    assert!(symbols(card(&hover.scene, "run")).contains(&"stop.fill"));
    assert_eq!(
        targets(&hover, card(&hover.scene, "run")),
        [Target::Stop("run".into()), Target::Jump("run".into())]
    );
}

#[test]
fn keyboard_selected_row_shows_actions() {
    let (snap, mut panel) = mixed();
    panel.keyboard = true;
    panel.selected = Some("run".into());
    let built = render(&snap, &panel);
    assert_eq!(
        targets(&built, card(&built.scene, "run")),
        [Target::Stop("run".into()), Target::Jump("run".into())]
    );
    assert_eq!(
        targets(&built, card(&built.scene, "done")),
        [Target::Jump("done".into())]
    );
    panel.selected = Some("done".into());
    let built = render(&snap, &panel);
    assert_eq!(
        targets(&built, card(&built.scene, "done")),
        [Target::Reply("done".into()), Target::Jump("done".into())]
    );
}

#[test]
fn stop_arms_to_red_capsule() {
    let (snap, mut panel) = mixed();
    let rest = render(&snap, &panel);
    assert!(text_cmd(card(&rest.scene, "run"), "Dừng?").is_none());
    panel.stop_armed.insert("run".into(), now());
    let built = render(&snap, &panel);
    let run = card(&built.scene, "run");
    let (label, ink) = text_cmd(run, "Dừng?").expect("the armed button says Dừng?");
    assert_eq!(ink.token, ThemeColor::White);
    let capsule = run
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                radius,
                fill: Some(f),
                ..
            } if f.token == ThemeColor::Red => Some((*rect, *radius)),
            _ => None,
        })
        .expect("a red capsule");
    assert_eq!((capsule.0.h, capsule.1), (20.0, 10.0));
    assert!(capsule.0.contains(claude_sessions_core::scene::Point::new(
        label.x + 1.0,
        label.y + 1.0
    )));
    // Armed, the click is the second step: the button is in the hits without any hover.
    assert!(targets(&built, run).contains(&Target::Stop("run".into())));
}

/// The right-aligned time of the title line, when the row draws one.
fn time_cmd(node: &Node) -> Option<&DrawCmd> {
    node.cmds.iter().find(|c| {
        matches!(c, DrawCmd::Text { font, align: Align::Right, .. } if *font == theme::TIME_FONT)
    })
}

#[test]
fn armed_stop_stays_in_the_right_column() {
    let mut run = busy("run");
    run.since = Some(now() - Duration::from_secs(2 * 3600 + 30 * 60));
    let snap = snapshot(vec![run]);
    let mut panel = open();
    let rest = render(&snap, &panel);
    assert!(time_cmd(card(&rest.scene, "run")).is_some());
    panel.stop_armed.insert("run".into(), now());
    let built = render(&snap, &panel);
    let run = card(&built.scene, "run");
    let title = run
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { rect, text, .. } if text == "run" => Some(*rect),
            _ => None,
        })
        .expect("the title");
    let capsule = run
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                fill: Some(f),
                ..
            } if f.token == ThemeColor::Red => Some(*rect),
            _ => None,
        })
        .expect("a red capsule");
    assert!(
        capsule.x >= title.x + title.w,
        "the capsule {capsule:?} covers the title {title:?}"
    );
    assert!(capsule.x + capsule.w <= layout::CARD_W - layout::CARD_PAD_RIGHT + 0.01);
    assert!(
        time_cmd(run).is_none(),
        "the time makes way for the armed button"
    );
}

#[test]
fn allow_is_primary_accent() {
    let snap = snapshot(vec![approval("appr")]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "appr");
    let approve = node
        .hits
        .iter()
        .find(|h| matches!(built.targets.get(h.id), Some(Target::Approve { .. })))
        .unwrap()
        .rect;
    assert_eq!(approve.h, layout::BUTTON_H);
    let fill = node.cmds.iter().find_map(|c| match c {
        DrawCmd::RoundedRect {
            rect,
            fill: Some(f),
            ..
        } if *rect == approve => Some(f.token),
        _ => None,
    });
    assert_eq!(fill, Some(ThemeColor::Accent));
    let (label, ink) = text_cmd(node, "Cho phép").unwrap();
    assert_eq!(ink.token, ThemeColor::White);
    assert!(approve.contains(claude_sessions_core::scene::Point::new(label.x, label.y)));
    let (letter, faint) = text_cmd(node, "A").expect("the shortcut letter");
    assert_eq!((faint.token, faint.alpha), (ThemeColor::White, 0.5));
    assert!(approve.contains(claude_sessions_core::scene::Point::new(letter.x, letter.y)));
    // The deny button is a plain `Fill` capsule to the left of it.
    let deny = node
        .hits
        .iter()
        .find(|h| matches!(built.targets.get(h.id), Some(Target::Deny { .. })))
        .unwrap()
        .rect;
    assert!(deny.x + deny.w <= approve.x);
    let dfill = node.cmds.iter().find_map(|c| match c {
        DrawCmd::RoundedRect {
            rect,
            fill: Some(f),
            ..
        } if *rect == deny => Some(f.token),
        _ => None,
    });
    assert_eq!(dfill, Some(ThemeColor::Fill));
}

#[test]
fn round_send_faces_keep_frame() {
    let mut panel = open();
    panel.editing = Some(Editing {
        id: "done".into(),
        kind: EditKind::Reply,
        tool_id: None,
    });
    let face = |state: Option<SendState>| {
        let mut snap = snapshot(vec![finished("done")]);
        if let Some(st) = state {
            snap.sends
                .insert(SendKey::new("done", SendKind::Reply), (st, now()));
        }
        let built = render(&snap, &panel);
        let node = card(&built.scene, "done");
        let round = node
            .cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::RoundedRect { rect, radius, .. } if rect.w == 22.0 && *radius == 11.0 => {
                    Some(*rect)
                }
                _ => None,
            })
            .expect("the round send button");
        let hit = node
            .hits
            .iter()
            .find(|h| matches!(built.targets.get(h.id), Some(Target::ReplySend(_))))
            .map(|h| h.rect);
        let syms: Vec<String> = symbols(node).into_iter().map(str::to_string).collect();
        let tip = node
            .tips
            .iter()
            .find(|t| t.rect == round)
            .map(|t| t.text.clone());
        (round, hit, syms, node.spinner.is_some(), tip)
    };
    let (idle, hit, syms, spinner, _) = face(None);
    assert_eq!(hit, Some(idle));
    assert!(syms.iter().any(|s| s == "arrow.up") && !spinner);
    let (sending, hit, _, spinner, _) = face(Some(SendState::Sending));
    assert!(spinner, "sending shows the spinner");
    assert_eq!(hit, None, "no second click while it is in flight");
    let (sent, hit, syms, spinner, _) = face(Some(SendState::Sent));
    assert!(syms.iter().any(|s| s == "checkmark") && !spinner);
    assert_eq!(hit, Some(sent));
    let (failed, hit, syms, _, tip) = face(Some(SendState::Failed));
    assert!(syms.iter().any(|s| s == "exclamationmark"));
    assert_eq!(hit, Some(failed));
    assert!(
        tip.is_some_and(|t| t.contains("Lỗi")),
        "the tooltip carries the error"
    );
    assert_eq!(
        (idle, sent, failed),
        (sending, idle, idle),
        "the frame never moves"
    );
}

#[test]
fn chips_overflow_at_panel_width() {
    let built = fixture_built("23-ticket-row-overflow");
    let (snap, _) = fixture_state("23-ticket-row-overflow");
    let node = built
        .scene
        .nodes
        .iter()
        .find(|n| {
            n.hits
                .iter()
                .any(|h| matches!(built.targets.get(h.id), Some(Target::Menu(_))))
        })
        .expect("the card with the chips");
    let session = snap
        .sessions
        .iter()
        .find(|s| node.key.0 == format!("card-{}", s.id))
        .expect("the session of the card");
    let is_fill_chip = |c: &DrawCmd| {
        matches!(c, DrawCmd::RoundedRect { rect, radius, fill: Some(f), .. }
            if rect.h == layout::CHIP_H && *radius == 6.0 && f.token == ThemeColor::Fill)
    };
    // The link chips are the chips with a link hit to one of the session's links (the PR numbers link to their PR too); the
    // `+M` chip and the menu chip are the two Menu hits.
    let links = node
        .hits
        .iter()
        .filter(|h| {
            matches!(built.targets.get(h.id), Some(Target::Link { url, .. })
                if session.links.iter().any(|l| &l.url == url))
        })
        .count();
    let more = texts(node)
        .into_iter()
        .find(|t| t.starts_with('+'))
        .expect("a +M chip");
    let more: usize = more[1..].parse().unwrap();
    assert!(links >= 2 && more >= 1, "{links} shown, +{more}");
    assert_eq!(
        links + more,
        session.links.len(),
        "every link is a chip or counted in the +M chip"
    );
    // Fill chips: the links, the `+M` chip; the menu chip (`list.bullet`) is a Fill chip too, since no menu is open.
    assert!(symbols(node).contains(&"list.bullet"));
    assert_eq!(
        node.cmds.iter().filter(|c| is_fill_chip(c)).count(),
        links + 2
    );
    let edge = layout::CARD_W - layout::CARD_PAD_RIGHT;
    for c in &node.cmds {
        if let DrawCmd::RoundedRect {
            rect,
            fill: Some(f),
            ..
        } = c
            && rect.h == layout::CHIP_H
            && f.token == ThemeColor::Fill
        {
            assert!(rect.x >= layout::CARD_INSET);
            assert!(
                rect.x + rect.w <= edge + 0.01,
                "{rect:?} past the text column"
            );
        }
    }
}

#[test]
fn link_status_label_stays_inside_its_item() {
    let built = fixture_built("29-link-list-open");
    let node = built
        .scene
        .nodes
        .iter()
        .find(|n| texts(n).contains(&"Ready for Grooming with Engineering"))
        .expect("the card with the long status");
    let status = text_rect(node, "Ready for Grooming with Engineering");
    let item = item_hits(&built, node)
        .into_iter()
        .find(|r| status.y >= r.y && status.y < r.y + r.h)
        .expect("the item of the status");
    assert!(
        status.x + status.w <= item.x + item.w - 10.0 + 0.01,
        "{status:?} ends inside {item:?}"
    );
    assert!(status.x > item.x + 38.0, "right of the badge");
}

#[test]
fn question_option_row_24() {
    let built = fixture_built("question-4-two-questions");
    let node = built
        .scene
        .nodes
        .iter()
        .find(|n| {
            n.hits
                .iter()
                .any(|h| matches!(built.targets.get(h.id), Some(Target::PickOption { .. })))
        })
        .unwrap();
    let rows = option_hit_rects(&built, node);
    assert!(rows.iter().all(|r| r.h == 24.0));
    let (_, panel) = fixture_state("question-4-two-questions");
    let picked: usize = panel.answers.values().flatten().map(Vec::len).sum();
    for r in &rows {
        let radio = node.cmds.iter().find_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                radius,
                fill,
                stroke,
            } if rect.w == 14.0
                && *radius == 7.0
                && rect.y >= r.y
                && rect.y + rect.h <= r.y + r.h =>
            {
                Some((fill.map(|f| f.token), stroke.is_some()))
            }
            _ => None,
        });
        assert!(radio.is_some(), "a 14 pt radio in {r:?}");
    }
    let on = node
        .cmds
        .iter()
        .filter(|c| {
            matches!(c, DrawCmd::RoundedRect { rect, radius, fill: Some(f), .. }
                if rect.w == 14.0 && *radius == 7.0 && f.token == ThemeColor::Accent)
        })
        .count();
    assert_eq!(on, picked, "a picked option has the Accent radio");
}

#[test]
fn every_fixture_draws_the_height_the_size_model_predicts() {
    let mut seen = 0;
    for (name, _) in claude_sessions_core::fixtures::STATES {
        let built = fixture_built(name);
        if built.scene.nodes.iter().all(|n| n.key.0 != "panel") {
            continue;
        }
        let (snap, panel) = fixture_state(name);
        let l = expanded_layout(&snap, &panel, &FakeMeasure);
        for item in &l.items {
            if let layout::Item::Card { id, y, layout } = item {
                let node = card(&built.scene, id);
                assert_eq!(
                    (node.frame.y, node.frame.h),
                    (*y, layout.height),
                    "{name} {id}"
                );
                assert!(
                    node.cmds.iter().all(|c| {
                        // The row shape of a group's first / last row is pushed past the frame on purpose (the node clips it).
                        let row_shape = matches!(c, DrawCmd::RoundedRect { rect, .. }
                            if rect.x == 0.0 && rect.w == layout::CARD_W);
                        row_shape || bottom(c) <= layout.height + 0.001
                    }),
                    "{name} {id} draws past its row"
                );
                seen += 1;
            }
        }
    }
    assert!(seen > 20, "{seen} cards checked");
}

// ---- The PR inset list ----

const ITEM_H: f64 = layout::PR_ITEM_H;
/// Where an open PR's buttons stop short of the list's right edge.
const BTN_EDGE: f64 = 10.0;

/// A one-PR session whose PR has the title and no checks, comments or rabbit.
fn bare_pr(id: i64, state: &str, title: Option<&str>) -> PRStatus {
    let mut p = pr(id, state);
    p.reviewers = 0;
    p.changes_requested = 0;
    p.comments = 0;
    p.title = title.map(Into::into);
    p
}

fn session_with(prs: Vec<PRStatus>) -> Session {
    let mut s = finished("done");
    s.prs = prs;
    s
}

/// The inset list of the only card: (list rect, node), card-relative.
fn pr_list(snap: &Snapshot) -> (Rect, Built, layout::CardLayout) {
    let (built, l) = only_card(snap, &open());
    let block = l.find(Block::Prs).expect("the PR block is placed");
    let n = snap.sessions[0].prs.len() as f64;
    let list = Rect::new(
        layout::CARD_INSET,
        block.y + layout::BLOCK_GAP,
        layout::TEXT_W,
        n * ITEM_H,
    );
    (list, built, l)
}

fn item_rect(list: Rect, i: usize) -> Rect {
    Rect::new(list.x, list.y + i as f64 * ITEM_H, list.w, ITEM_H)
}

fn cy(r: &Rect) -> f64 {
    r.y + r.h / 2.0
}

fn text_in<'a>(node: &'a Node, want: &str, within: Rect) -> Option<&'a Rect> {
    node.cmds.iter().find_map(|c| match c {
        DrawCmd::Text { rect, text, .. }
            if text == want && rect.y >= within.y && rect.y < within.y + within.h =>
        {
            Some(rect)
        }
        _ => None,
    })
}

/// The hit under `at`, first registered first like the real view.
fn hit_under(b: &Built, node: &Node, at: Point) -> Option<Target> {
    node.hits
        .iter()
        .find(|h| h.rect.contains(at))
        .map(|h| b.targets.get(h.id).unwrap().clone())
}

fn hit_rect(b: &Built, node: &Node, want: impl Fn(&Target) -> bool) -> Rect {
    node.hits
        .iter()
        .find(|h| want(b.targets.get(h.id).unwrap()))
        .expect("the hit exists")
        .rect
}

#[test]
fn prs_block_height_is_fixed_per_pr() {
    let mut with_buttons = pr(1, "OPEN");
    with_buttons.rabbit = Some(Rabbit::AwaitingApproval);
    let merged = pr(2, "MERGED");
    let closed = pr(3, "CLOSED");
    let bare = bare_pr(4, "OPEN", None);
    for prs in [
        vec![],
        vec![bare.clone()],
        vec![with_buttons.clone()],
        vec![merged.clone()],
        vec![with_buttons.clone(), merged.clone(), closed.clone()],
        vec![bare, closed, with_buttons, merged],
    ] {
        let n = prs.len();
        let mut snap = snapshot(vec![session_with(prs)]);
        // Unseen, so each finished PR keeps its own item.
        mark(&mut snap, &[2, 3]);
        let l = card_layout(&snap.sessions[0], &snap, &open(), &FakeMeasure);
        match l.find(Block::Prs) {
            None => assert_eq!(n, 0),
            Some(p) => {
                assert_eq!(p.h, layout::BLOCK_GAP + n as f64 * 42.0, "{n} PRs");
                assert_eq!(p.h, layout::prs_height(n, 0, false));
            }
        }
    }
}

#[test]
fn pr_item_draws_title_and_meta_on_two_lines() {
    let mut p = bare_pr(7571, "OPEN", Some("Fix the parser"));
    p.reviewers = 5;
    p.comments = 3;
    let snap = snapshot(vec![session_with(vec![p])]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    let num = text_in(node, "#7571", it).expect("the number");
    let title = text_in(node, "Fix the parser", it).expect("the title");
    assert_eq!(num.y, it.y + 7.0);
    assert_eq!(num.h, 16.0);
    assert_eq!(title.y, it.y + 7.0);
    assert_eq!(num.x, it.x + 38.0);
    assert_eq!(title.x, num.x + 7.0 * 5.0 + 6.0, "6 pt after the number");
    let checks = text_in(node, "0/5", it).expect("the checks");
    let comments = text_in(node, "3", it).expect("the comments");
    assert_eq!(cy(checks), it.y + 24.0 + 7.0);
    assert_eq!(cy(comments), cy(checks));
    assert!(checks.x >= it.x + 38.0);
    // The badge: 20 x 20 at x0 + 10, centred, the branch symbol.
    assert!(symbols(node).contains(&"arrow.triangle.branch"));
    let badge = node.cmds.iter().find_map(|c| match c {
        DrawCmd::RoundedRect {
            rect,
            radius,
            fill: Some(f),
            ..
        } if f.token == ThemeColor::Green && *radius == 6.0 => Some(*rect),
        _ => None,
    });
    let badge = badge.expect("a green badge");
    assert_eq!(
        (badge.x, badge.w, badge.h),
        (it.x + 10.0, 20.0, 20.0),
        "{badge:?}"
    );
    assert_eq!(cy(&badge), cy(&it));
}

#[test]
fn pr_item_without_title_shows_only_the_number() {
    let mut p = bare_pr(7571, "OPEN", None);
    p.comments = 3;
    let snap = snapshot(vec![session_with(vec![p])]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    let line_one: Vec<&str> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { rect, text, .. } if rect.y == it.y + 7.0 && rect.x >= it.x => {
                Some(text.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(line_one, ["#7571"]);
    // The hover text of an untitled item is `PR #n`.
    assert!(node.tips.iter().any(|t| t.text == "PR #7571"));
}

#[test]
fn open_pr_without_meta_centres_line_one() {
    let snap = snapshot(vec![session_with(vec![bare_pr(
        7571,
        "OPEN",
        Some("Alone"),
    )])]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    let num = text_in(node, "#7571", it).unwrap();
    assert_eq!(cy(num), cy(&it));
}

#[test]
fn merged_pr_item_has_state_word_and_no_button() {
    let mut snap = snapshot(vec![session_with(vec![
        bare_pr(7567, "MERGED", Some("Old fix")),
        bare_pr(7568, "CLOSED", Some("Dropped")),
    ])]);
    mark(&mut snap, &[7567, 7568]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let merged = item_rect(list, 0);
    let (word, color) = {
        let r = text_in(node, "đã merge", merged).expect("the state word");
        let (_, c) = text_cmd(node, "đã merge").unwrap();
        (*r, *c)
    };
    assert_eq!(color.token, ThemeColor::TextSecondary);
    assert_eq!(cy(&word), merged.y + 24.0 + 7.0);
    let (_, title) = text_cmd(node, "Old fix").unwrap();
    assert_eq!(title.token, ThemeColor::TextSecondary);
    let (_, closed) = text_cmd(node, "đã đóng").unwrap();
    assert_eq!(closed.token, ThemeColor::TextSecondary);
    let syms = symbols(node);
    assert!(syms.contains(&"arrow.triangle.merge") && syms.contains(&"xmark"));
    let badge = |name: &str| {
        node.cmds.iter().find_map(|c| match c {
            DrawCmd::Symbol { name: n, color, .. } if n == name => Some(color.token),
            _ => None,
        })
    };
    assert_eq!(badge("arrow.triangle.merge"), Some(ThemeColor::Indigo));
    assert_eq!(badge("xmark"), Some(ThemeColor::Red));
    let t = texts(node);
    assert!(!t.contains(&"Nhờ Claude") && !t.contains(&"Nhắc duyệt"));
    assert!(
        !targets(&built, node)
            .iter()
            .any(|t| matches!(t, Target::AskClaude { .. } | Target::Nudge { .. }))
    );
}

fn awaiting() -> PRStatus {
    let mut p = bare_pr(7580, "OPEN", Some("Show thumbnails"));
    p.reviewers = 5;
    p.rabbit = Some(Rabbit::AwaitingApproval);
    p
}

#[test]
fn nudge_is_the_primary_button_left_of_ask_claude() {
    let snap = snapshot(vec![session_with(vec![awaiting()])]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    let nudge = hit_rect(&built, node, |t| matches!(t, Target::Nudge { .. }));
    let ask = hit_rect(&built, node, |t| matches!(t, Target::AskClaude { .. }));
    assert!(nudge.x + nudge.w < ask.x, "{nudge:?} {ask:?}");
    assert_eq!(ask.x - (nudge.x + nudge.w), 6.0);
    assert_eq!(ask.x + ask.w, list.x + list.w - BTN_EDGE);
    for r in [nudge, ask] {
        assert_eq!(r.h, layout::PR_BUTTON_H);
        assert_eq!(cy(&r), cy(&it));
    }
    let fill_of = |r: Rect| {
        node.cmds.iter().find_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                fill: Some(f),
                ..
            } if *rect == r => Some(f.token),
            _ => None,
        })
    };
    assert_eq!(fill_of(nudge), Some(ThemeColor::Accent));
    assert_eq!(fill_of(ask), Some(ThemeColor::Fill));
    let (_, white) = text_cmd(node, "Nhắc duyệt").unwrap();
    assert_eq!(white.token, ThemeColor::White);
}

#[test]
fn whole_pr_item_opens_the_pr_except_its_buttons() {
    let mut second = awaiting();
    second.ref_.id = 7581;
    second.url = url("https://bitbucket.org/w/r/pull-requests/7581");
    let mut snap = snapshot(vec![session_with(vec![
        bare_pr(7567, "MERGED", Some("Old")),
        awaiting(),
        second,
    ])]);
    mark(&mut snap, &[7567]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let want_url = |id: i64| url(&format!("https://bitbucket.org/w/r/pull-requests/{id}"));
    // Merged item: all of it.
    let it0 = item_rect(list, 0);
    for at in [
        Point::new(it0.x + 2.0, it0.y + 2.0),
        Point::new(cy_x(&it0), cy(&it0)),
        Point::new(it0.x + it0.w - 2.0, it0.y + it0.h - 2.0),
    ] {
        assert_eq!(
            hit_under(&built, node, at),
            Some(Target::Link {
                session: "done".into(),
                url: want_url(7567)
            }),
            "{at:?}"
        );
    }
    // Open item: the link everywhere left of the buttons, the buttons win over it.
    let it1 = item_rect(list, 1);
    let nudge = hit_rect(
        &built,
        node,
        |t| matches!(t, Target::Nudge { pr, .. } if pr.id == 7580),
    );
    let ask = hit_rect(
        &built,
        node,
        |t| matches!(t, Target::AskClaude { pr, .. } if pr.id == 7580),
    );
    assert_eq!(
        hit_under(&built, node, Point::new(it1.x + 40.0, it1.y + 4.0)),
        Some(Target::Link {
            session: "done".into(),
            url: want_url(7580)
        })
    );
    assert!(matches!(
        hit_under(&built, node, Point::new(cy_x(&nudge), cy(&nudge))),
        Some(Target::Nudge { .. })
    ));
    assert!(matches!(
        hit_under(&built, node, Point::new(cy_x(&ask), cy(&ask))),
        Some(Target::AskClaude { .. })
    ));
    // The third item is its own link.
    let it2 = item_rect(list, 2);
    assert_eq!(
        hit_under(&built, node, Point::new(it2.x + 40.0, it2.y + 4.0)),
        Some(Target::Link {
            session: "done".into(),
            url: want_url(7581)
        })
    );
}

fn cy_x(r: &Rect) -> f64 {
    r.x + r.w / 2.0
}

#[test]
fn crowded_meta_line_drops_parts_before_the_buttons() {
    use claude_sessions_core::pull_requests::PRComment;
    let mut p = awaiting();
    p.title = Some("Show PDF thumbnails".into());
    p.changes_requested = 1;
    p.comments = 23;
    p.last_other = Some(PRComment {
        name: "Linh".into(),
        at: now() - Duration::from_secs(120),
    });
    let mut snap = snapshot(vec![session_with(vec![p])]);
    snap.pr_stale_since = Some(now() - Duration::from_secs(7 * 60));
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    let nudge = hit_rect(&built, node, |t| matches!(t, Target::Nudge { .. }));
    let limit = nudge.x - 8.0;
    let t = texts(node);
    // The clock goes first, then the person, then the word `CodeRabbit `.
    assert!(!t.contains(&"cũ 7m"), "{t:?}");
    assert!(!t.iter().any(|s| s.starts_with("Linh")), "{t:?}");
    assert!(t.contains(&"chờ duyệt"), "{t:?}");
    // What stays keeps its place and ends before the buttons.
    for c in &node.cmds {
        if let DrawCmd::Text { rect, .. } | DrawCmd::Symbol { rect, .. } = c
            && rect.y >= it.y
            && rect.y < it.y + it.h
            && rect.x < nudge.x
            && rect.x >= it.x
        {
            assert!(
                rect.x + rect.w <= limit + 0.001,
                "{rect:?} under the buttons"
            );
        }
    }
    // With room all of it shows, the word included.
    let mut roomy = awaiting();
    roomy.rabbit = Some(Rabbit::Approved);
    roomy.rabbit_threads = Some(claude_sessions_core::pull_requests::RabbitThreads {
        pending: 0,
        total: 1,
    });
    let snap = snapshot(vec![session_with(vec![roomy])]);
    let (_, built, _) = pr_list(&snap);
    assert!(texts(card(&built.scene, "done")).contains(&"CodeRabbit đã duyệt"));
}

#[test]
fn stale_clock_comes_after_the_rabbit_without_a_reviewer() {
    let mut p = awaiting();
    p.reviewers = 0;
    let mut snap = snapshot(vec![session_with(vec![p])]);
    snap.pr_stale_since = Some(now() - Duration::from_secs(7 * 60));
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    let clock = text_in(node, "cũ 7m", it).expect("the clock");
    let hare = node
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Symbol { name, rect, .. } if name == "hare" => Some(*rect),
            _ => None,
        })
        .expect("the hare");
    assert!(hare.x < clock.x, "{hare:?} {clock:?}");
}

#[test]
fn a_crowded_meta_line_never_draws_past_the_buttons() {
    let mut checked = 0;
    for comments_digits in 1..=15u32 {
        for changes_digits in 0..=15u32 {
            for reviewers in [0, 5, 123456] {
                let mut p = awaiting();
                p.reviewers = reviewers;
                p.comments = 10_i64.pow(comments_digits - 1);
                p.changes_requested = if changes_digits == 0 {
                    0
                } else {
                    10_i64.pow(changes_digits - 1)
                };
                let snap = snapshot(vec![session_with(vec![p])]);
                let (list, built, _) = pr_list(&snap);
                let node = card(&built.scene, "done");
                let it = item_rect(list, 0);
                let nudge = hit_rect(&built, node, |t| matches!(t, Target::Nudge { .. }));
                let limit = nudge.x - 8.0;
                for c in &node.cmds {
                    if let DrawCmd::Text { rect, .. } | DrawCmd::Symbol { rect, .. } = c
                        && rect.y >= it.y + 24.0
                        && rect.y < it.y + it.h
                        && rect.x < nudge.x
                        && rect.x >= it.x
                    {
                        assert!(
                            rect.x + rect.w <= limit + 0.001,
                            "{rect:?} past {limit} ({comments_digits} {changes_digits} {reviewers})"
                        );
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 0);
}

#[test]
fn long_title_truncates_before_the_buttons() {
    let long = "x".repeat(100);
    let mut p = awaiting();
    p.title = Some(long.clone());
    let snap = snapshot(vec![session_with(vec![p])]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    let title = text_in(node, &long, it)
        .expect("the title is one text")
        .to_owned();
    let nudge = hit_rect(&built, node, |t| matches!(t, Target::Nudge { .. }));
    let ask = hit_rect(&built, node, |t| matches!(t, Target::AskClaude { .. }));
    assert!(title.w < 100.0 * 7.0, "the rect is narrower than the text");
    assert!(
        title.x + title.w <= nudge.x - 8.0 + 0.001,
        "{title:?} {nudge:?}"
    );
    assert!(ask.x + ask.w <= list.x + list.w - BTN_EDGE + 0.001);
    assert!(nudge.x > list.x + 38.0);
    let max_lines = node.cmds.iter().find_map(|c| match c {
        DrawCmd::Text {
            text, max_lines, ..
        } if *text == long => Some(*max_lines),
        _ => None,
    });
    assert_eq!(max_lines, Some(1), "one line, cut with an ellipsis");
}

#[test]
fn approval_failed_reason_is_the_rabbit_tooltip() {
    let mut p = bare_pr(7580, "OPEN", Some("Failing"));
    p.rabbit = Some(Rabbit::ApprovalFailed("Bitbucket 403".into()));
    let snap = snapshot(vec![session_with(vec![p])]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    let tip = node
        .tips
        .iter()
        .find(|t| t.text == "Bitbucket 403")
        .expect("the reason is a tooltip");
    assert!(tip.rect.y >= it.y + 20.0 && tip.rect.y + tip.rect.h <= it.y + it.h);
    let (label, color) = text_cmd(node, "CodeRabbit duyệt lỗi").expect("the label");
    assert_eq!(color.token, ThemeColor::Red);
    assert!(tip.rect.contains(Point::new(label.x + 4.0, cy(label))));
    // The tip sits on the label alone: no other tip overlaps it.
    for other in node.tips.iter().filter(|t| t.text != "Bitbucket 403") {
        let (a, b) = (other.rect, tip.rect);
        let overlap = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        assert!(!overlap, "{other:?} overlaps the reason tip");
    }
}

#[test]
fn pr_send_result_without_button_stays_in_the_item() {
    use claude_sessions_core::pull_requests::RabbitThreads;
    let mut p = bare_pr(7631, "OPEN", Some("Done review"));
    p.reviewers = 5;
    p.rabbit = Some(Rabbit::Approved);
    p.rabbit_threads = Some(RabbitThreads {
        pending: 0,
        total: 1,
    });
    let mut key = SendKey::new("done", SendKind::AskClaude);
    key.pr = Some(p.ref_.clone());
    let mut snap = snapshot(vec![session_with(vec![p])]);
    snap.sends.insert(key, (SendState::Sent, now()));
    let (list, built, l) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    assert_eq!(
        l.find(Block::Prs).unwrap().h,
        layout::prs_height(1, 0, false)
    );
    let sent = text_in(node, "Đã gửi ✓", it).expect("the result is drawn in the item");
    assert!(sent.x + sent.w <= list.x + list.w - BTN_EDGE + 0.001);
    assert_eq!(cy(sent), cy(&it));
    // No capsule: the button is gone, so is its hit.
    assert!(
        !targets(&built, node)
            .iter()
            .any(|t| matches!(t, Target::AskClaude { .. }))
    );
    // The title and the meta line stop before it.
    let title = text_in(node, "Done review", it).unwrap();
    assert!(title.x + title.w <= sent.x - 8.0 + 0.001);
    let rabbit = text_in(node, "CodeRabbit đã duyệt", it)
        .or_else(|| text_in(node, "đã duyệt", it))
        .expect("the label");
    assert!(rabbit.x + rabbit.w <= sent.x - 8.0 + 0.001);
}

#[test]
fn pr_list_uses_appearance_tokens() {
    use claude_sessions_core::scene::Appearance;
    assert_eq!(
        ThemeColor::Inset.rgba(Appearance::Dark),
        [0.0, 0.0, 0.0, 0.16]
    );
    assert_eq!(
        ThemeColor::Inset.rgba(Appearance::Light),
        [0.0, 0.0, 0.0, 0.035]
    );
    assert_eq!(
        ThemeColor::InsetEdge.rgba(Appearance::Dark),
        [1.0, 1.0, 1.0, 0.06]
    );
    assert_eq!(
        ThemeColor::InsetEdge.rgba(Appearance::Light),
        [0.0, 0.0, 0.0, 0.06]
    );
    // The scene names the tokens, not colours: both appearances resolve them.
    let snap = snapshot(vec![session_with(vec![awaiting()])]);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let rect = node.cmds.iter().find_map(|c| match c {
        DrawCmd::RoundedRect {
            rect,
            radius,
            fill: Some(f),
            ..
        } if f.token == ThemeColor::Inset && *rect == list => Some((*radius, f.alpha)),
        _ => None,
    });
    assert_eq!(rect, Some((layout::PR_LIST_RADIUS, 1.0)));
    let edge = node.cmds.iter().any(|c| {
        matches!(
            c,
            DrawCmd::RoundedRect { stroke: Some(s), radius, .. }
                if s.token == ThemeColor::InsetEdge
                    && s.alpha == 0.5
                    && *radius == layout::PR_LIST_RADIUS - 0.5
        )
    });
    assert!(
        edge,
        "the 1 pt inner edge is drawn with its token at half alpha"
    );
    // Text colours are tokens too, so they follow the appearance.
    let (_, c) = text_cmd(node, "Show thumbnails").unwrap();
    assert_eq!(c.token, ThemeColor::Text);
}

#[test]
fn fresh_first_item_tint_follows_the_list_corners() {
    use claude_sessions_core::store::NewMark;
    let a = bare_pr(1, "OPEN", Some("A"));
    let b = bare_pr(2, "OPEN", Some("B"));
    let c = bare_pr(3, "OPEN", Some("C"));
    let mut snap = snapshot(vec![session_with(vec![a.clone(), b, c])]);
    let mut mark = NewMark::default();
    mark.prs.insert(a.ref_.clone());
    snap.unseen.insert("done".into(), mark);
    let (list, built, _) = pr_list(&snap);
    let node = card(&built.scene, "done");
    let tints: Vec<(Rect, f64)> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                radius,
                fill: Some(f),
                ..
            } if f.token == ThemeColor::Indigo && f.alpha == 0.10 => Some((*rect, *radius)),
            _ => None,
        })
        .collect();
    assert_eq!(tints.len(), 1, "only the fresh item is tinted: {tints:?}");
    let (rect, radius) = tints[0];
    assert_eq!((rect.x, rect.y, rect.w), (list.x, list.y, list.w));
    assert_eq!(radius, layout::PR_LIST_RADIUS, "the list's corner radius");
    assert!(rect.h <= ITEM_H, "the tint stays inside its own item");
    // The sparkle comes before the number.
    let it = item_rect(list, 0);
    let (num, _) = text_cmd(node, "#1").unwrap();
    assert_eq!(num.x, it.x + 38.0 + 18.0);
    assert!(symbols(node).contains(&"sparkle"));
    // Separators sit between the items only.
    let seps: Vec<Rect> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                fill: Some(f),
                ..
            } if f.token == ThemeColor::Separator
                && rect.h == 0.5
                && rect.y >= list.y
                && rect.y < list.y + list.h =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(seps.len(), 2);
    for (i, s) in seps.iter().enumerate() {
        assert_eq!(s.y, list.y + (i + 1) as f64 * ITEM_H);
        assert_eq!(s.x, list.x + 38.0);
        assert_eq!(s.x + s.w, list.x + list.w);
    }
}

fn rrect_fills(c: &Canvas) -> Vec<(Rect, ThemeColor)> {
    c.cmds
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCmd::RoundedRect {
                rect,
                fill: Some(f),
                ..
            } => Some((*rect, f.token)),
            _ => None,
        })
        .collect()
}

#[test]
fn switch_draws_one_hit_and_its_state() {
    for on in [true, false] {
        let mut c = Canvas::default();
        let rect = Rect::new(0.0, 0.0, 51.0, 31.0);
        let t = Target::Menu("sw".into());
        c.switch(rect, on, t.clone());
        assert_eq!(c.hits, vec![(rect, t)]);
        let fills = rrect_fills(&c);
        let (track, track_color) = fills[0];
        assert_eq!(track, rect);
        assert_eq!(
            track_color,
            if on {
                ThemeColor::Green
            } else {
                ThemeColor::Text
            }
        );
        let (knob, knob_color) = *fills.last().unwrap();
        assert_eq!(knob_color, ThemeColor::White);
        assert_eq!((knob.w, knob.h), (27.0, 27.0));
        // The knob is wider than half the track, so it is its centre that sits in the right or left half.
        let mid = rect.x + rect.w / 2.0;
        let centre = knob.x + knob.w / 2.0;
        if on {
            assert!(centre > mid && knob.x + knob.w == rect.x + rect.w - 2.0);
        } else {
            assert!(centre < mid && knob.x == rect.x + 2.0);
        }
    }
}

#[test]
fn segmented_has_one_hit_per_segment() {
    let mut c = Canvas::default();
    let rect = Rect::new(0.0, 0.0, 300.0, 28.0);
    let targets: Vec<Target> = (0..5).map(|i| Target::Menu(format!("s{i}"))).collect();
    c.segmented(
        rect,
        &["0%", "25%", "50%", "75%", "92%"],
        2,
        targets.clone(),
    );
    assert_eq!(c.hits.len(), 5);
    for (i, (r, t)) in c.hits.iter().enumerate() {
        assert_eq!(*r, Rect::new(i as f64 * 60.0, 0.0, 60.0, 28.0));
        assert_eq!(*t, targets[i]);
    }
    let fills = rrect_fills(&c);
    assert_eq!(fills[0], (rect, ThemeColor::Fill));
    let (raised, _) = *fills.last().unwrap();
    let seg = c.hits[2].0;
    assert!(
        raised.x >= seg.x
            && raised.y >= seg.y
            && raised.x + raised.w <= seg.x + seg.w
            && raised.y + raised.h <= seg.y + seg.h
    );
    assert_eq!(fills.len(), 2);
}

#[test]
fn canvas_field_is_a_line_field() {
    let mut c = Canvas::default();
    c.field(
        "k".into(),
        Rect::new(0.0, 0.0, 100.0, 30.0),
        "p",
        String::new(),
        false,
    );
    assert_eq!(
        c.fields[0].kind,
        claude_sessions_core::scene::FieldKind::Line
    );
}

mod settings_view {
    use crate::support::FakeMeasure;
    use claude_sessions::hits::Target;
    use claude_sessions::hotkey::Hotkeys;
    use claude_sessions::settings_model::{
        CheckState, SettingsAction, SettingsModel, apply, token_key,
    };
    use claude_sessions::theme;
    use claude_sessions::views::Built;
    use claude_sessions::views::settings::{SettingsView, WIDTH, build};
    use claude_sessions_core::auto_approve::{AutoApprove, LastApproval};
    use claude_sessions_core::chrome_allow::{LastKind, LastPress};
    use claude_sessions_core::credentials::Service::{Bitbucket, Jira};
    use claude_sessions_core::kv::MemoryStore;
    use claude_sessions_core::pull_requests::DEFAULT_PROMPT;
    use claude_sessions_core::scene::{Color, DrawCmd, FieldKind, ThemeColor};
    use claude_sessions_core::store::{Paths, Store, StoreOptions};
    use std::time::{Duration, SystemTime};

    fn store(dir: &std::path::Path) -> Store {
        Store::new(
            Paths {
                sessions: dir.join("sessions"),
                projects: dir.join("projects"),
                tasks: dir.join("tasks"),
            },
            StoreOptions::default(),
        )
    }

    fn built(store: &Store, model: &SettingsModel, max_h: f64) -> Built {
        built_at(store, model, max_h, SystemTime::now())
    }

    fn built_at(store: &Store, model: &SettingsModel, max_h: f64, now: SystemTime) -> Built {
        let hotkeys = Hotkeys::load(&MemoryStore::default());
        let clock = |_: SystemTime| "11:02".to_string();
        build(&SettingsView {
            model,
            store,
            hotkeys: &hotkeys,
            measure: &FakeMeasure,
            clock: &clock,
            now,
            max_h,
        })
    }

    const OFF_LINE: &str = "Chrome sẽ hỏi mỗi khi một phiên Claude kết nối";
    const OPEN_BUTTON: &str = "Mở System Settings";

    /// The `CHROME` group's texts with their colours.
    fn chrome_texts(b: &Built) -> Vec<(String, Color)> {
        group_texts(b, "settings-chrome")
    }

    /// A group's texts with their colours.
    fn group_texts(b: &Built, key: &str) -> Vec<(String, Color)> {
        let node = b.scene.nodes.iter().find(|n| n.key.0 == key);
        node.unwrap_or_else(|| panic!("no group {key}"))
            .cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { text, color, .. } => Some((text.clone(), *color)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn claude_group_sits_above_chrome_and_has_the_switch() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let b = built(&s, &m, 2000.0);
        let keys: Vec<&str> = b.scene.nodes.iter().map(|n| n.key.0.as_str()).collect();
        let at = |k: &str| keys.iter().position(|x| *x == k).unwrap();
        assert_eq!(at("settings-claude"), at("settings-hotkeys") + 1);
        assert_eq!(at("settings-chrome"), at("settings-claude") + 1);
        let texts = group_texts(&b, "settings-claude");
        for want in ["CLAUDE", "Tự cho phép lệnh Bash khi bypass"] {
            assert!(texts.iter().any(|t| t.0 == want), "no {want} in {texts:?}");
        }
        assert!(actions(&b).contains(&SettingsAction::ToggleAutoApprove));
    }

    #[test]
    fn auto_approve_line_says_what_happened() {
        use ThemeColor::{Red, TextSecondary};
        let dir = tempfile::tempdir().unwrap();
        let mut s = store(dir.path());
        let mut m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let last = |cwd: &str| {
            Some(LastApproval {
                at: SystemTime::UNIX_EPOCH,
                command: "grep -n a b".into(),
                cwd: cwd.into(),
            })
        };
        let state = |on, hook_installed, last, failed| {
            let state = AutoApprove {
                on,
                hook_installed,
                last,
            };
            (state, failed)
        };
        let off = "Claude vẫn chờ bạn duyệt";
        let no_hook = "Chưa cài hook: bash install.sh --only auto-approve";
        let not_written = "Không đổi được công tắc";
        let repo = last("/x/skills-repo");
        let cases = [
            (state(false, false, repo.clone(), false), off, TextSecondary),
            (state(true, false, repo.clone(), false), no_hook, Red),
            (state(true, true, None, false), "Đang bật", TextSecondary),
            (
                state(true, true, repo.clone(), false),
                "Lần cuối: 11:02, skills-repo · grep -n a b",
                TextSecondary,
            ),
            (
                state(true, true, last("/"), false),
                "Lần cuối: 11:02, / · grep -n a b",
                TextSecondary,
            ),
            (state(false, true, None, true), not_written, Red),
            (state(true, false, repo, true), not_written, Red),
        ];
        for ((auto_approve, failed), line, color) in cases {
            s.auto_approve = auto_approve;
            m.auto_approve_failed = failed;
            let b = built(&s, &m, 2000.0);
            let texts = group_texts(&b, "settings-claude");
            assert!(
                texts.contains(&(line.to_string(), theme::solid(color))),
                "no {line} in {texts:?}"
            );
        }
    }

    #[test]
    fn chrome_group_has_the_switch() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let b = built(&s, &m, 2000.0);
        let texts = chrome_texts(&b);
        for want in ["CHROME", "Tự nhấn Allow cho Claude"] {
            assert!(texts.iter().any(|t| t.0 == want), "no {want} in {texts:?}");
        }
        assert!(actions(&b).contains(&SettingsAction::ToggleChromeAllow));
    }

    #[test]
    fn chrome_status_line_says_what_happened_in_its_colour() {
        use ThemeColor::{Orange, Red, TextSecondary};
        let dir = tempfile::tempdir().unwrap();
        let mut s = store(dir.path());
        let m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let last = |kind, text: &str| {
            Some(LastPress {
                kind,
                at: SystemTime::UNIX_EPOCH,
                text: text.to_string(),
            })
        };
        let allowed = last(LastKind::Allowed, "Sửa trang đăng nhập");
        let cases = [
            (false, true, allowed.clone(), OFF_LINE, TextSecondary),
            (
                true,
                true,
                allowed.clone(),
                "Cần quyền điều khiển máy (Accessibility)",
                Red,
            ),
            (true, false, None, "Đang bật", TextSecondary),
            (
                true,
                false,
                allowed,
                "Lần cuối: 11:02, Sửa trang đăng nhập",
                TextSecondary,
            ),
            (
                true,
                false,
                last(LastKind::Foreign, "node"),
                "11:02: không nhấn, có kết nối từ node",
                Orange,
            ),
            (
                true,
                false,
                last(LastKind::Failed, ""),
                "11:02: không nhấn được, hãy nhấn tay",
                Red,
            ),
        ];
        for (on, no_permission, last, line, color) in cases {
            s.chrome_auto_allow = on;
            s.chrome_no_permission = no_permission;
            s.chrome_last = last;
            let b = built(&s, &m, 2000.0);
            let texts = chrome_texts(&b);
            assert!(
                texts.contains(&(line.to_string(), theme::solid(color))),
                "no {line} in {texts:?}"
            );
            let needs_permission = on && no_permission;
            assert_eq!(
                actions(&b).contains(&SettingsAction::OpenAccessibility),
                needs_permission,
                "{line}"
            );
        }
    }

    #[test]
    fn the_accessibility_button_reads_opened_for_three_seconds() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = store(dir.path());
        s.chrome_auto_allow = true;
        s.chrome_no_permission = true;
        let mut m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let has = |b: &Built, want: &str| chrome_texts(b).iter().any(|t| t.0 == want);
        assert!(has(&built(&s, &m, 2000.0), OPEN_BUTTON));
        apply(
            &mut m,
            &mut s,
            SettingsAction::OpenAccessibility,
            SystemTime::now(),
        );
        let clicked = m.accessibility_opened.unwrap();
        let b = built_at(&s, &m, 2000.0, clicked + Duration::from_secs(2));
        assert!(has(&b, "Đã mở") && !has(&b, OPEN_BUTTON));
        let b = built_at(&s, &m, 2000.0, clicked + Duration::from_secs(3));
        assert!(has(&b, OPEN_BUTTON) && !has(&b, "Đã mở"));
    }

    /// The settings targets of every hit in the scene, in order.
    fn actions(b: &Built) -> Vec<SettingsAction> {
        b.scene
            .nodes
            .iter()
            .flat_map(|n| n.hits.iter())
            .filter_map(|h| match b.targets.get(h.id) {
                Some(Target::Settings(a)) => Some(a.clone()),
                _ => None,
            })
            .collect()
    }

    fn texts(b: &Built) -> Vec<String> {
        b.scene
            .nodes
            .iter()
            .flat_map(|n| n.cmds.iter())
            .filter_map(|c| match c {
                DrawCmd::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn settings_scene_has_every_group_and_hit() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let b = built(&s, &m, 2000.0);
        assert_eq!(b.scene.size.w, WIDTH);
        let a = actions(&b);
        let count = |f: fn(&SettingsAction) -> bool| a.iter().filter(|x| f(x)).count();
        assert_eq!(count(|x| matches!(x, SettingsAction::Close)), 1);
        assert_eq!(count(|x| matches!(x, SettingsAction::SetOpacity(_))), 5);
        assert_eq!(count(|x| matches!(x, SettingsAction::ToggleMute)), 1);
        assert_eq!(count(|x| matches!(x, SettingsAction::PickHotkey(_))), 2);
        assert_eq!(count(|x| matches!(x, SettingsAction::PromptReset)), 1);
        assert_eq!(count(|x| matches!(x, SettingsAction::OpenTokenPage)), 2);
        assert_eq!(count(|x| matches!(x, SettingsAction::Check(_))), 2);
        assert_eq!(count(|x| matches!(x, SettingsAction::Save(_))), 2);
        let t = texts(&b);
        for want in [
            "Cài đặt",
            "GIAO DIỆN",
            "PHÍM TẮT",
            "PROMPT NHỜ CLAUDE",
            "KẾT NỐI",
            "Jira",
            "Bitbucket",
            "Độ đậm nền",
            "Mở widget",
            "Nhảy tới session chờ",
            "Email",
            "Site",
            "Token",
            "Khôi phục mặc định",
            "Tạo token…",
            "Kiểm tra",
            "Lưu",
        ] {
            assert!(t.iter().any(|x| x == want), "missing {want}");
        }
    }

    #[test]
    fn settings_fields_have_their_keys_and_kinds() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = store(dir.path());
        s.jira_projects
            .insert("A".into(), "guess.atlassian.net".into());
        s.accounts.insert(Bitbucket, "bb@x".into());
        let m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let b = built(&s, &m, 2000.0);
        let fields: Vec<_> = b.scene.nodes.iter().flat_map(|n| n.fields.iter()).collect();
        let by = |k: &str| fields.iter().find(|f| f.key == k).unwrap();
        assert_eq!(by("settings.prompt").kind, FieldKind::Multiline);
        assert_eq!(by("settings.prompt").text, DEFAULT_PROMPT);
        assert_eq!(by("settings.site").placeholder, "guess.atlassian.net");
        assert_eq!(by("settings.site").text, "");
        assert_eq!(by("settings.email.bitbucket").text, "bb@x");
        let jt = by(&token_key(Jira, 0));
        let bt = by(&token_key(Bitbucket, 0));
        assert_eq!((jt.kind, bt.kind), (FieldKind::Secure, FieldKind::Secure));
        assert_eq!((jt.text.as_str(), bt.text.as_str()), ("", ""));
        assert_eq!(jt.placeholder, "API token");
        assert_eq!(bt.placeholder, "Đã lưu · để trống để giữ");
        assert_eq!(fields.len(), 6);
    }

    #[test]
    fn site_placeholder_without_a_guess_is_the_example() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let b = built(&s, &m, 2000.0);
        let site = b
            .scene
            .nodes
            .iter()
            .flat_map(|n| n.fields.iter())
            .find(|f| f.key == "settings.site")
            .unwrap();
        assert_eq!(site.placeholder, "ten-cong-ty.atlassian.net");
    }

    #[test]
    fn a_busy_service_shows_in_flight_labels_without_hits() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let mut m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        m.bitbucket.check = CheckState::Checking;
        m.jira.check = CheckState::Saving;
        let b = built(&s, &m, 2000.0);
        let a = actions(&b);
        assert!(
            !a.iter()
                .any(|x| matches!(x, SettingsAction::Check(_) | SettingsAction::Save(_)))
        );
        let t = texts(&b);
        assert!(t.iter().any(|x| x == "Đang kiểm tra…"));
        assert!(t.iter().any(|x| x == "Đang lưu…"));
        assert!(t.iter().any(|x| x == "Đang gọi api.bitbucket.org…"));
        assert!(t.iter().any(|x| x.starts_with("Đang gọi ")));
    }

    #[test]
    fn settings_height_is_capped_and_scrolls() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let m = SettingsModel::new(&s, DEFAULT_PROMPT, true);
        let b = built(&s, &m, 500.0);
        assert_eq!(b.scene.size.h, 500.0);
        let scroll = b.scene.nodes.iter().find_map(|n| n.scroll).unwrap();
        assert!(scroll.h > 500.0);
        let full = built(&s, &m, 5000.0);
        assert!(full.scene.size.h < 5000.0);
        assert!(full.scene.nodes.iter().all(|n| n.scroll.is_none()));
    }
}

#[test]
fn synthesized_closed_row_resumes_in_its_pwd() {
    let cs = closed("x");
    let procs = session_procs("x", vec![command("x:1", "vite", &[3000], 100)], 10);
    let mut snap = snapshot(vec![finished("a")]);
    snap.closed_rows = vec![ClosedRow {
        closed_at: None,
        procs: Some(procs),
        ..plain_row(&cs)
    }];
    let node = closed_node(&snap);
    let resume = Target::Resume("x".into());
    let built = render(&snap, &{
        let mut p = open();
        p.closed_open = true;
        p
    });
    assert!(targets(&built, &node).contains(&resume));
    let click = resume.click(&claude_sessions::hits::ClickEnv {
        snap: &snap,
        panel: &open(),
        now: now(),
        text: "",
        pr_prompt: "",
    });
    assert_eq!(
        click,
        claude_sessions::hits::Click::Action(claude_sessions_core::action::Action::Resume(
            cs.clone()
        ))
    );
}

#[test]
fn synthesized_closed_row_without_cwd_cannot_resume() {
    let cs = ClosedSession {
        cwd: String::new(),
        ..closed("x")
    };
    let procs = session_procs("x", vec![command("x:1", "vite", &[3000], 100)], 10);
    let mut snap = snapshot(vec![finished("a")]);
    snap.closed_rows = vec![ClosedRow {
        closed_at: None,
        procs: Some(procs),
        ..plain_row(&cs)
    }];
    let node = closed_node(&snap);
    let resume = Target::Resume("x".into());
    let built = render(&snap, &{
        let mut p = open();
        p.closed_open = true;
        p
    });
    assert!(!targets(&built, &node).contains(&resume));
    let click = resume.click(&claude_sessions::hits::ClickEnv {
        snap: &snap,
        panel: &open(),
        now: now(),
        text: "",
        pr_prompt: "",
    });
    assert_eq!(click, claude_sessions::hits::Click::Stale);
}

#[test]
fn kill_all_needs_two_leftover_rows_not_two_groups() {
    let cs = closed("x");
    let two_groups = session_procs(
        "x",
        vec![
            command("x:1", "vite", &[3000], 100),
            command("x:2", "node", &[4000], 100),
        ],
        10,
    );
    let mut snap = snapshot(vec![finished("a")]);
    snap.closed_rows = vec![ClosedRow {
        procs: Some(two_groups.clone()),
        ..plain_row(&cs)
    }];
    // `Tắt cả` is the armed face of the title's kill control.
    let all_node = |snap: &Snapshot| {
        let mut panel = open();
        panel.closed_open = true;
        panel.kill_armed.insert("all".into(), now());
        render(snap, &panel)
            .scene
            .nodes
            .iter()
            .find(|n| n.key.0 == "closed")
            .unwrap()
            .clone()
    };
    let one = all_node(&snap);
    assert!(!texts(&one).iter().any(|t| t.starts_with("Tắt cả")));
    let other = closed("y");
    snap.closed_rows.push(ClosedRow {
        procs: Some(two_groups),
        ..plain_row(&other)
    });
    let two = all_node(&snap);
    assert!(texts(&two).contains(&"Tắt cả 6"), "{:?}", texts(&two));
}

#[test]
fn open_live_list_is_not_placed_once_its_suffix_is_gone() {
    let mut snap = snapshot(vec![finished("a")]);
    snap.procs
        .insert("a".into(), session_procs("a", vec![], 750));
    let mut panel = open();
    panel.open_procs.insert("a".into());
    let b = render(&snap, &panel);
    let node = card(&b.scene, "a").clone();
    assert!(
        !texts(&node).contains(&"Claude và MCP"),
        "{:?}",
        texts(&node)
    );
}

// ---- The fold line of finished PRs ----

const DONE_H: f64 = layout::PR_DONE_H;

/// Marks the PRs `ids` of session `done` unseen.
fn mark(snap: &mut Snapshot, ids: &[i64]) {
    let refs = &mut snap.unseen.entry("done".into()).or_default().prs;
    refs.extend(ids.iter().map(|&id| PRRef {
        workspace: "w".into(),
        repo: "r".into(),
        id,
    }));
}

fn unfolded() -> PanelState {
    let mut p = open();
    p.open_prs.insert("done".into());
    p
}

/// The only card of `snap`: the inset list of `h` pt the PR block holds, and the node.
fn folded_list(snap: &Snapshot, panel: &PanelState) -> (Rect, Built) {
    let (built, l) = only_card(snap, panel);
    let block = l.find(Block::Prs).expect("the PR block is placed");
    assert_eq!(card(&built.scene, "done").frame.h, l.height);
    let list = Rect::new(
        layout::CARD_INSET,
        block.y + layout::BLOCK_GAP,
        layout::TEXT_W,
        block.h - layout::BLOCK_GAP,
    );
    (list, built)
}

fn toggle_hit(built: &Built) -> Rect {
    let node = card(&built.scene, "done");
    hit_rect(built, node, |t| *t == Target::TogglePrs("done".into()))
}

fn list_hairlines(node: &Node, list: Rect) -> Vec<Rect> {
    node.cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundedRect {
                rect,
                fill: Some(f),
                ..
            } if rect.h == 0.5 && f.token == ThemeColor::Separator && rect.y >= list.y => {
                Some(*rect)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn finished_prs_fold_into_one_line() {
    let mut prs = vec![bare_pr(1, "OPEN", None)];
    prs.extend((10..17).map(|i| bare_pr(i, "MERGED", None)));
    prs.extend((20..23).map(|i| bare_pr(i, "DECLINED", None)));
    let snap = snapshot(vec![session_with(prs)]);
    let (list, built) = folded_list(&snap, &open());
    let node = card(&built.scene, "done");
    assert_eq!(list.h, ITEM_H + DONE_H);
    let t = texts(node);
    assert!(t.contains(&"7 đã merge · 3 đã đóng"), "{t:?}");
    assert!(t.contains(&"#1"));
    assert!(
        !t.iter().any(|t| t.starts_with("#1") && t.len() > 2),
        "{t:?}"
    );
    assert!(!t.iter().any(|t| t.starts_with("#2")), "{t:?}");
    assert!(symbols(node).contains(&"chevron.right"));
    let line = Rect::new(list.x, list.y + ITEM_H, list.w, DONE_H);
    assert_eq!(toggle_hit(&built), line);
    let (text, color) = text_cmd(node, "7 đã merge · 3 đã đóng").unwrap();
    assert_eq!(color.token, ThemeColor::TextSecondary);
    assert_eq!(text.x, list.x + 38.0);
    assert_eq!(cy(text), cy(&line));
    assert_eq!(list_hairlines(node, list).len(), 1);
}

#[test]
fn fold_line_leaves_out_a_zero_kind() {
    for (prs, want) in [
        (vec![bare_pr(1, "MERGED", None)], "1 đã merge"),
        (
            vec![bare_pr(1, "DECLINED", None), bare_pr(2, "SUPERSEDED", None)],
            "2 đã đóng",
        ),
    ] {
        let snap = snapshot(vec![session_with(prs)]);
        let (list, built) = folded_list(&snap, &open());
        let node = card(&built.scene, "done");
        assert_eq!(list.h, DONE_H);
        assert!(texts(node).contains(&want), "{:?}", texts(node));
        assert!(!texts(node).iter().any(|t| t.starts_with('#')));
        assert!(list_hairlines(node, list).is_empty());
    }
}

#[test]
fn open_fold_lists_the_finished_prs() {
    let snap = snapshot(vec![session_with(vec![
        bare_pr(1, "OPEN", None),
        bare_pr(2, "MERGED", None),
        bare_pr(3, "DECLINED", None),
    ])]);
    let (list, built) = folded_list(&snap, &unfolded());
    let node = card(&built.scene, "done");
    assert_eq!(list.h, ITEM_H * 3.0 + DONE_H);
    assert!(symbols(node).contains(&"chevron.down"));
    assert!(!symbols(node).contains(&"chevron.right"));
    let line = toggle_hit(&built);
    assert_eq!(line.y, list.y + ITEM_H);
    for (i, id) in [2, 3].into_iter().enumerate() {
        let it = Rect::new(list.x, line.y + DONE_H + i as f64 * ITEM_H, list.w, ITEM_H);
        text_in(node, &format!("#{id}"), it).expect("below the line");
        assert_eq!(
            hit_under(&built, node, Point::new(it.x + 40.0, it.y + 4.0)),
            Some(Target::Link {
                session: "done".into(),
                url: url(&format!("https://bitbucket.org/w/r/pull-requests/{id}")),
            })
        );
    }
}

#[test]
fn toggle_prs_opens_and_closes() {
    let snap = snapshot(vec![]);
    let mut panel = PanelState::new();
    let toggle = Target::TogglePrs("a".into()).click(&ClickEnv {
        snap: &snap,
        panel: &panel,
        now: now(),
        text: "",
        pr_prompt: "",
    });
    assert_eq!(toggle, Click::Panel(PanelChange::TogglePrs("a".into())));
    PanelChange::TogglePrs("a".into()).apply(&mut panel, &snap, now());
    assert!(panel.open_prs.contains("a"));
    PanelChange::TogglePrs("a".into()).apply(&mut panel, &snap, now());
    assert!(panel.open_prs.is_empty());
}

#[test]
fn unseen_finished_pr_keeps_its_row() {
    let mut snap = snapshot(vec![session_with(vec![
        bare_pr(1, "MERGED", None),
        bare_pr(2, "MERGED", None),
    ])]);
    mark(&mut snap, &[2]);
    let (list, built) = folded_list(&snap, &open());
    let node = card(&built.scene, "done");
    let it = item_rect(list, 0);
    text_in(node, "#2", it).expect("its own row");
    assert!(node.cmds.iter().any(|c| matches!(c,
        DrawCmd::RoundedRect { rect, fill: Some(f), .. }
            if *rect == it && f.token == ThemeColor::Indigo)));
    assert!(texts(node).contains(&"1 đã merge"));
    assert_eq!(toggle_hit(&built).y, list.y + ITEM_H);
}

#[test]
fn seen_finished_pr_joins_the_open_fold() {
    let mut snap = snapshot(vec![session_with(vec![
        bare_pr(1, "MERGED", None),
        bare_pr(2, "MERGED", None),
    ])]);
    mark(&mut snap, &[2]);
    let (list, built) = folded_list(&snap, &unfolded());
    assert!(texts(card(&built.scene, "done")).contains(&"1 đã merge"));
    assert_eq!(toggle_hit(&built).y, list.y + ITEM_H);

    snap.unseen.clear();
    let (list, built) = folded_list(&snap, &unfolded());
    let node = card(&built.scene, "done");
    assert!(texts(node).contains(&"2 đã merge"));
    let line = toggle_hit(&built);
    assert_eq!(line.y, list.y);
    let below = Rect::new(list.x, line.y + DONE_H, list.w, ITEM_H * 2.0);
    text_in(node, "#2", below).expect("below the line");
}

#[test]
fn fresh_row_above_the_fold_line_is_not_rounded() {
    let mut snap = snapshot(vec![session_with(vec![
        bare_pr(1, "OPEN", None),
        bare_pr(2, "MERGED", None),
        bare_pr(3, "MERGED", None),
    ])]);
    mark(&mut snap, &[2]);
    let (list, built) = folded_list(&snap, &open());
    let node = card(&built.scene, "done");
    let radius = node.cmds.iter().find_map(|c| match c {
        DrawCmd::RoundedRect {
            rect,
            radius,
            fill: Some(f),
            ..
        } if *rect == item_rect(list, 1) && f.token == ThemeColor::Indigo => Some(*radius),
        _ => None,
    });
    assert_eq!(radius, Some(0.0));
}

fn waiting_input(id: &str) -> Session {
    let mut s = Session::new(id, id, "/work/repo", "waiting");
    s.waiting_for = Some("input needed".into());
    s
}

fn end_kill(id: &str) -> Target {
    Target::Kill {
        session: id.into(),
        key: format!("end:{id}"),
    }
}

/// A waiting, a finished and a busy session and a permission prompt outside cmux, and a finished one in cmux (`in`).
fn outside() -> Snapshot {
    let mut snap = snapshot(vec![
        waiting_input("wait"),
        finished("done"),
        busy("run"),
        finished("in"),
        approval("appr"),
    ]);
    for (i, id) in ["wait", "done", "run", "appr"].into_iter().enumerate() {
        snap.outside_cmux.insert(id.into(), (10 + i as i32, 1));
    }
    snap
}

#[test]
fn end_control_replaces_the_quick_button() {
    let snap = outside();
    let rest = render(&snap, &open());
    for id in ["wait", "done", "run"] {
        let t = targets(&rest, card(&rest.scene, id));
        assert_eq!(t, [Target::Jump(id.into())], "{id} has no button at rest");
        let built = render(&snap, &hovered(id));
        let node = card(&built.scene, id);
        assert_eq!(
            targets(&built, node),
            [end_kill(id), Target::Jump(id.into())],
            "{id}"
        );
        assert!(symbols(node).contains(&"xmark"), "{id}");
        assert!(
            node.tips
                .iter()
                .any(|t| t.text == "Tắt session (bấm hai lần)")
        );
    }
    // A permission prompt keeps its own buttons and gets the end control too.
    let built = render(&snap, &hovered("appr"));
    let node = card(&built.scene, "appr");
    assert!(texts(node).contains(&"chờ duyệt · Bash"));
    assert!(targets(&built, node).contains(&end_kill("appr")));
    // The keyboard selection shows it too.
    let mut panel = open();
    panel.keyboard = true;
    panel.selected = Some("wait".into());
    let built = render(&snap, &panel);
    assert!(targets(&built, card(&built.scene, "wait")).contains(&end_kill("wait")));
    // In cmux the card is as before.
    let built = render(&snap, &hovered("in"));
    assert_eq!(
        targets(&built, card(&built.scene, "in")),
        [Target::Reply("in".into()), Target::Jump("in".into())]
    );
}

#[test]
fn end_control_faces() {
    let mut snap = outside();
    for s in &mut snap.sessions {
        s.since = Some(now() - Duration::from_secs(2 * 3600));
    }
    let face = |snap: &Snapshot, panel: &PanelState| {
        let b = render(snap, panel);
        let node = card(&b.scene, "wait").clone();
        let shown: Vec<String> = texts(&node).iter().map(|t| t.to_string()).collect();
        (
            shown,
            time_cmd(&node).is_some(),
            targets(&b, &node).contains(&end_kill("wait")),
        )
    };
    let mut panel = open();
    assert!(face(&snap, &panel).1, "the time at rest");
    panel.kill_armed.insert("end:wait".into(), now());
    let (t, time, hit) = face(&snap, &panel);
    assert!(t.contains(&"Tắt?".to_string()) && !time && hit);
    // Not hovered: the kill in flight or done still shows.
    for state in [SendState::Sending, SendState::Sent] {
        snap.sends
            .insert(kill_key("wait", "end:wait"), (state, now()));
        for panel in [open(), hovered("wait")] {
            let (t, _, hit) = face(&snap, &panel);
            assert!(t.contains(&"Đang tắt…".to_string()) && !hit, "{state:?}");
        }
    }
    snap.sends
        .insert(kill_key("wait", "end:wait"), (SendState::Failed, now()));
    let (t, _, hit) = face(&snap, &open());
    assert!(t.contains(&"Không tắt được".to_string()) && hit);
    // Clicking the failed word arms again, and the card says so at once.
    panel
        .kill_armed
        .insert("end:wait".into(), now() + Duration::from_millis(500));
    let (t, _, hit) = face(&snap, &panel);
    assert!(t.contains(&"Tắt?".to_string()) && hit);
}

#[test]
fn outside_card_keeps_its_height() {
    let measure = claude_sessions_macos::text::CoreTextMeasure;
    let failed = measure
        .measure("Không tắt được", &theme::DANGER_FONT, 1000.0, 1)
        .w
        .ceil();
    assert!(failed <= layout::END_COLUMN, "{failed}");

    let mut long = waiting_input("wait");
    long.ai_title = Some("Thêm bộ lọc theo site cho dashboard và viết thêm test ".repeat(3));
    let title = long.title().to_string();
    let mut snap = snapshot(vec![long]);
    snap.outside_cmux.insert("wait".into(), (10, 1));
    let mut armed = open();
    armed.kill_armed.insert("end:wait".into(), now());
    let mut sending = snap.clone();
    sending
        .sends
        .insert(kill_key("wait", "end:wait"), (SendState::Sending, now()));
    let mut failure = snap.clone();
    failure
        .sends
        .insert(kill_key("wait", "end:wait"), (SendState::Failed, now()));

    let clock = |_: SystemTime| "14:30".to_string();
    let mut heights = Vec::new();
    for (snap, panel) in [
        (&snap, open()),
        (&snap, hovered("wait")),
        (&snap, armed),
        (&sending, open()),
        (&failure, open()),
    ] {
        let built = build(&View {
            snap,
            panel: &panel,
            measure: &measure,
            now: now(),
            clock: &clock,
        });
        let node = card(&built.scene, "wait");
        heights.push(node.frame.h);
        let text = text_rect(node, &title);
        for c in &node.cmds {
            if let DrawCmd::Text {
                rect,
                align: Align::Right | Align::Center,
                ..
            } = c
                && rect.y < text.y + text.h
            {
                assert!(rect.x >= text.x + text.w, "{rect:?} covers {text:?}");
            }
        }
    }
    assert!(heights.iter().all(|h| *h == heights[0]), "{heights:?}");
}

const CHROME_LINE_TEXT: &str = "✓ Phiên này đang dùng Chrome";

/// The top of the footer's line of text.
fn footer_line(l: &layout::CardLayout) -> f64 {
    l.find(Block::Footer).expect("a footer").y
        + layout::FOOTER_GAP
        + layout::FOOTER_RULE_H
        + layout::FOOTER_PAD
}

/// The hairline of the footer, when the node draws one.
fn footer_rule(node: &Node) -> Option<GRect> {
    node.cmds.iter().find_map(|c| match c {
        DrawCmd::RoundedRect { rect, .. } if rect.h == layout::FOOTER_RULE_H => Some(*rect),
        _ => None,
    })
}

#[test]
fn the_process_numbers_hit_covers_them_and_the_chevron() {
    let mut snap = snapshot(vec![finished("a")]);
    snap.procs.insert("a".into(), tail_procs("a"));
    snap.chrome_connected.insert("a".to_string());
    let built = render(&snap, &open());
    let node = card(&built.scene, "a");
    let (hit, _) = hits_of(&built, node)
        .into_iter()
        .find(|(_, t)| matches!(t, Target::ToggleProcs(_)))
        .expect("a hit on the numbers");
    let chevron = node
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Symbol { name, rect, .. } if name == "chevron.right" => Some(*rect),
            _ => None,
        })
        .expect("a chevron");
    let parts = TAIL.map(|part| *text_cmd(node, part).unwrap_or_else(|| panic!("{part}")).0);
    for r in parts.into_iter().chain([chevron]) {
        assert!(
            hit.x <= r.x
                && r.x + r.w <= hit.x + hit.w
                && hit.y <= r.y
                && r.y + r.h <= hit.y + hit.h,
            "{r:?} outside {hit:?}"
        );
    }
    let l = card_layout(&snap.sessions[0], &snap, &open(), &FakeMeasure);
    let footer = l.find(Block::Footer).expect("a footer");
    let rule = footer_rule(node).expect("a hairline");
    // Under the hairline; the hit's 2 pt slop may reach into the card's bottom padding.
    assert!(hit.y >= rule.y + rule.h, "{hit:?}");
    assert!(hit.y + hit.h <= footer.y + footer.h + 2.0, "{hit:?}");
    assert!(
        hit.x >= layout::CARD_INSET && hit.x + hit.w <= layout::CARD_W,
        "{hit:?}"
    );
}

#[test]
fn a_connected_session_has_a_green_line_in_its_footer() {
    let mut snap = snapshot(vec![finished("a"), finished("b")]);
    snap.chrome_connected.insert("a".to_string());
    let scene = render(&snap, &open()).scene;
    let l = card_layout(&snap.sessions[0], &snap, &open(), &FakeMeasure);
    let node = card(&scene, "a");
    let (rect, color) = text_cmd(node, CHROME_LINE_TEXT).unwrap();
    assert_eq!(*color, theme::solid(ThemeColor::Green));
    assert_eq!((rect.x, rect.y), (layout::CARD_INSET, footer_line(&l)));
    assert!(node.cmds.iter().any(|c| matches!(c,
        DrawCmd::Text { text, font, .. } if text == CHROME_LINE_TEXT && *font == theme::SUB_FONT)));
    let rule = footer_rule(node).expect("a hairline");
    assert_eq!(
        (rule.x, rule.w, rule.y),
        (
            layout::CARD_INSET,
            layout::CARD_W - layout::CARD_PAD_RIGHT - layout::CARD_INSET,
            l.find(Block::Footer).unwrap().y + layout::FOOTER_GAP
        )
    );
    let other = card(&scene, "b");
    assert!(!texts(other).contains(&CHROME_LINE_TEXT));
    assert_eq!(footer_rule(other), None);
}

#[test]
fn a_long_folder_line_is_cut_and_nothing_overlaps() {
    let mut s = question("a");
    s.waiting_for = Some("input needed".into());
    let (repo, branch, worktree) = ("r".repeat(60), "b".repeat(60), "w".repeat(60));
    s.branch = Some(branch.clone());
    s.place = Some(WorkPlace {
        root: "/work/repo".into(),
        repo,
        branch: Some(branch),
        worktree: Some(worktree),
    });
    let label = layout::state_label(&s);
    let mut snap = snapshot(vec![s]);
    snap.procs.insert(
        "a".into(),
        session_procs(
            "a",
            vec![
                command("a:1", "vite", &[5173], 100),
                command("a:2", "api", &[8080], 100),
            ],
            2430,
        ),
    );
    snap.chrome_connected.insert("a".to_string());
    let scene = render(&snap, &open()).scene;
    let node = card(&scene, "a");

    let full = |t: &str| t.chars().count() as f64 * 7.0;
    for part in [label.as_str(), ":5173 :8080", "2,6 GB", CHROME_LINE_TEXT] {
        let (rect, _) = text_cmd(node, part).unwrap_or_else(|| panic!("{part}"));
        assert!(rect.w >= full(part), "{part}: {rect:?}");
    }
    let rest = format!("· {}", card::place_text(&snap.sessions[0]));
    let (folder, _) = text_cmd(node, &rest).unwrap();
    assert!(folder.w < full(&rest), "{folder:?}");

    let rects: Vec<_> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { rect, .. } | DrawCmd::Rich { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    for (i, a) in rects.iter().enumerate() {
        assert!(a.x + a.w <= layout::CARD_INSET + layout::TEXT_W, "{a:?}");
        for b in &rects[i + 1..] {
            let apart =
                a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
            assert!(apart, "{a:?} overlaps {b:?}");
        }
    }
}

/// Ports, heavy memory and a busy loop: the widest tail.
fn tail_procs(id: &str) -> SessionProcs {
    let mut p = session_procs(
        id,
        vec![
            command("a:1", "vite", &[5173], 100),
            command("a:2", "api", &[8080], 100),
        ],
        2430,
    );
    p.commands[0].cpu_percent = Some(590.0);
    p
}

const TAIL: [&str; 3] = [":5173 :8080", "2,6 GB", "CPU cao"];

fn apart(a: &claude_sessions_core::scene::Rect, b: &claude_sessions_core::scene::Rect) -> bool {
    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y
}

/// No two texts, buttons, capsules, tags, hairlines or symbols of `node` overlap, but for a button's or tag's own glyph
/// or label (inside it and centred on it); the title is there, and each part of the numbers once when `numbers`.
fn assert_card_is_clear(node: &Node, title: &str, numbers: bool, case: &str) {
    let items: Vec<(String, claude_sessions_core::scene::Rect)> = node
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { rect, text, .. } => Some((text.clone(), *rect)),
            DrawCmd::Rich { rect, runs, .. } => Some((runs[0].text.clone(), *rect)),
            DrawCmd::Symbol { name, rect, .. } => Some((name.clone(), *rect)),
            DrawCmd::RoundedRect { rect, .. }
                if rect.h == theme::ROW_BUTTON || rect.h == card::TAG_H =>
            {
                Some(("button".to_string(), *rect))
            }
            DrawCmd::RoundedRect { rect, .. } if rect.h == layout::FOOTER_RULE_H => {
                Some(("rule".to_string(), *rect))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        items.iter().filter(|(name, _)| name == title).count(),
        1,
        "{case}: {items:?}"
    );
    for part in TAIL {
        let found = items.iter().filter(|(name, _)| name == part).count();
        assert_eq!(found, usize::from(numbers), "{case}: {part} in {items:?}");
    }
    let own = |button: &(String, claude_sessions_core::scene::Rect),
               inner: &(String, claude_sessions_core::scene::Rect)| {
        let (b, i) = (&button.1, &inner.1);
        button.0 == "button"
            && inner.0 != "button"
            && i.x >= b.x
            && i.y >= b.y
            && i.x + i.w <= b.x + b.w
            && i.y + i.h <= b.y + b.h
            && (i.x + i.w / 2.0 - b.x - b.w / 2.0).abs() <= 1.0
            && (i.y + i.h / 2.0 - b.y - b.h / 2.0).abs() <= 1.0
    };
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            assert!(
                apart(&a.1, &b.1) || own(a, b) || own(b, a),
                "{case}: {a:?} overlaps {b:?}"
            );
        }
    }
}

#[test]
fn the_numbers_sit_in_the_footer_and_nothing_overlaps() {
    // Real font widths: the kill faces must fit the column the title leaves them.
    let measure = claude_sessions_macos::text::CoreTextMeasure;
    let clock = |_: SystemTime| "14:30".to_string();
    let long_title = "Thêm bộ lọc theo site cho dashboard ".repeat(4);
    for title in ["Ngắn", long_title.as_str()] {
        let mut done = finished("a");
        done.ai_title = Some(title.into());
        let mut running = busy("a");
        running.ai_title = Some(title.into());
        let mut long_names = placed(Some(&"b".repeat(80)));
        long_names.ai_title = Some(title.into());
        let mut tagged = placed(Some("fix-int-tests"));
        tagged.ai_title = Some(title.into());
        tagged.agents = vec!["explore: tìm".into()];

        let armed = || {
            let mut p = hovered("a");
            p.stop_armed.insert(
                "a".into(),
                SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_001),
            );
            p
        };
        let kill_armed = || {
            let mut p = hovered("a");
            p.kill_armed.insert("end:a".into(), now());
            p
        };
        // The widest times.
        let aged = |s: &Session, secs: u64| {
            let mut s = s.clone();
            s.since = Some(now() - Duration::from_secs(secs));
            s
        };
        let outside = |send: Option<SendState>| {
            let mut snap = snapshot(vec![done.clone()]);
            snap.outside_cmux.insert("a".into(), (10, 1));
            if let Some(state) = send {
                snap.sends.insert(kill_key("a", "end:a"), (state, now()));
            }
            snap
        };
        let one = |s: &Session| snapshot(vec![s.clone()]);
        let (reply, stop) = (Some("arrowshape.turn.up.left"), Some("stop.fill"));

        for (case, base, panel, control) in [
            ("long names", one(&long_names), hovered("a"), None),
            ("wt tag", one(&tagged), hovered("a"), None),
            ("idle", one(&done), open(), None),
            ("Trả lời", one(&done), hovered("a"), reply),
            ("Dừng", one(&running), hovered("a"), stop),
            ("Dừng?", one(&running), armed(), Some("Dừng?")),
            ("✕", outside(None), hovered("a"), Some("xmark")),
            ("Tắt?", outside(None), kill_armed(), Some("Tắt?")),
            (
                "Đang tắt…",
                outside(Some(SendState::Sending)),
                open(),
                Some("Đang tắt…"),
            ),
            (
                "Không tắt được",
                outside(Some(SendState::Failed)),
                open(),
                Some("Không tắt được"),
            ),
            (
                "99h59",
                one(&aged(&done, 100 * 3600 - 1)),
                hovered("a"),
                reply,
            ),
            (
                "1000h",
                one(&aged(&running, 1000 * 3600 + 300)),
                hovered("a"),
                stop,
            ),
        ] {
            for (chrome, numbers, list) in [
                (false, false, false),
                (true, false, false),
                (false, true, false),
                (true, true, false),
                (false, true, true),
                (true, true, true),
            ] {
                let case = format!("{case}, {title}, {chrome} {numbers} {list}");
                let mut snap = base.clone();
                if chrome {
                    snap.chrome_connected.insert("a".into());
                }
                if numbers {
                    snap.procs.insert("a".into(), tail_procs("a"));
                }
                let mut panel = panel.clone();
                if list {
                    panel.open_procs.insert("a".into());
                }
                let built = build(&View {
                    snap: &snap,
                    panel: &panel,
                    measure: &measure,
                    now: now(),
                    clock: &clock,
                });
                let node = card(&built.scene, "a");
                let s = &snap.sessions[0];
                let l = card_layout(s, &snap, &panel, &measure);
                assert_eq!(node.frame.h, l.height, "{case}");
                if let Some(c) = control {
                    assert!(
                        texts(node).contains(&c) || symbols(node).contains(&c),
                        "{case}: no {c}"
                    );
                }
                assert_card_is_clear(node, s.title(), numbers, &case);
                assert_eq!(footer_rule(node).is_some(), chrome || numbers, "{case}");
                assert_eq!(texts(node).contains(&CHROME_LINE_TEXT), chrome, "{case}");
                assert_eq!(
                    targets(&built, node).contains(&Target::ToggleProcs("a".into())),
                    numbers,
                    "{case}"
                );
                if !numbers {
                    continue;
                }
                let line = footer_line(&l);
                for part in TAIL {
                    let (rect, _) =
                        text_cmd(node, part).unwrap_or_else(|| panic!("{case}: {part}"));
                    let full = measure.measure(part, &theme::SUB_FONT, 1000.0, 1).w;
                    assert!(rect.w >= full, "{case}: {part}");
                    assert_eq!(rect.y, line, "{case}: {part}");
                }
                // The chevron ends the line at the right edge.
                let chevron = if list {
                    "chevron.down"
                } else {
                    "chevron.right"
                };
                let end = node.cmds.iter().find_map(|c| match c {
                    DrawCmd::Symbol { name, rect, .. }
                        if name == chevron && rect.y > line && rect.y < line + layout::SUB_H =>
                    {
                        Some(rect.x + rect.w)
                    }
                    _ => None,
                });
                assert_eq!(end, Some(layout::CARD_W - layout::CARD_PAD_RIGHT), "{case}");
            }
        }
    }
}

#[test]
fn process_numbers_never_wrap_the_title() {
    let mut snap = snapshot(vec![finished("a")]);
    let free = layout::card_layout(&snap.sessions[0], &snap, &open(), &FakeMeasure).title_w;
    let title = "a".repeat((free / 7.0).floor() as usize);
    snap.sessions[0].ai_title = Some(title.clone());
    let plain = layout::card_layout(&snap.sessions[0], &snap, &open(), &FakeMeasure);
    snap.procs.insert("a".into(), tail_procs("a"));
    let tailed = layout::card_layout(&snap.sessions[0], &snap, &open(), &FakeMeasure);
    assert_eq!((plain.title_text_h, tailed.title_text_h), (16.0, 16.0));
    assert_eq!(tailed.height - plain.height, layout::FOOTER_H);
    let built = render(&snap, &open());
    let node = card(&built.scene, "a");
    let rect = text_rect(node, &title);
    assert_eq!((rect.w, rect.h), (tailed.title_w, tailed.title_text_h));
    assert_eq!(node.frame.h, tailed.height);
}

#[test]
fn a_cut_folder_line_shows_the_whole_place_on_hover() {
    let tips = |s: Session| {
        let snap = snapshot(vec![s]);
        let built = render(&snap, &open());
        card(&built.scene, "a").tips.clone()
    };
    let short = placed(Some("main"));
    assert!(tips(short).iter().all(|t| !t.text.contains("talo6")));

    // Every branch length: the place tooltip appears exactly when the text is cut, and never shares a point with
    // the agent count's.
    let (mut fitted, mut cut, mut both) = (0, 0, 0);
    for len in 1..100 {
        let mut s = placed(Some(&"b".repeat(len)));
        s.agents = vec!["explore: tìm".into()];
        let line = card::place_text(&s);
        let snap = snapshot(vec![s]);
        let built = render(&snap, &open());
        let node = card(&built.scene, "a");
        let drawn = texts(node)
            .into_iter()
            .find(|t| t.ends_with(&line))
            .unwrap()
            .to_string();
        let (rect, _) = text_cmd(node, &drawn).unwrap();
        let is_cut = drawn.chars().count() as f64 * 7.0 > rect.w;
        let found = node.tips.iter().find(|t| t.text == line);
        assert_eq!(found.is_some(), is_cut, "{len}: {:?}", node.tips);
        if is_cut {
            cut += 1;
        } else {
            fitted += 1;
        }
        if let [a, b] = node.tips.as_slice() {
            assert!(apart(&a.rect, &b.rect), "{len}: {a:?} {b:?}");
            both += 1;
        }
    }
    assert!(fitted > 0 && cut > 0 && both > 0, "{fitted} {cut} {both}");
}

#[test]
fn a_full_state_word_leaves_no_overlap() {
    // `tagged`: the worktree repeats the branch, so a `wt` tag and the agent count also want room.
    for tagged in [false, true] {
        let mut s = placed(Some(if tagged { "fix-int-tests" } else { "main" }));
        s.status = "waiting".into();
        s.waiting_for = Some("permission prompt".into());
        s.pending = Some(PendingState::One(Pending {
            tool_id: "t1".into(),
            tool: "m".repeat(100),
            text: "{}".into(),
        }));
        s.agents = vec!["explore: tìm".into()];
        let label = layout::state_label(&s);
        let place = if tagged {
            "talo6-dct-backend · fix-int-tests (wt:fix-int-tests)"
        } else {
            "talo6-dct-backend · main (wt:fix-int-tests)"
        };
        let snap = snapshot(vec![s]);
        let built = render(&snap, &open());
        let node = card(&built.scene, "a");
        let (word, _) = text_cmd(node, &label).unwrap();
        assert_eq!(word.w, layout::TEXT_W, "{label}");
        let tip = node.tips.iter().find(|t| t.text == place);
        assert_eq!(tip.map(|t| t.rect), Some(*word), "{:?}", node.tips);
        // AppKit reads a zero width as no limit: nothing else is drawn on the line.
        let on_line: Vec<_> = node
            .cmds
            .iter()
            .filter(|c| matches!(c, DrawCmd::Text { rect, .. } if rect.y >= word.y && rect.y < word.y + word.h))
            .collect();
        assert_eq!(on_line.len(), 1, "{on_line:?}");
    }
}

fn placed(branch: Option<&str>) -> Session {
    let mut s = finished("a");
    s.branch = branch.map(String::from);
    s.place = Some(WorkPlace {
        root: "/work/talo6-dct-backend/.worktrees/fix-int-tests".into(),
        repo: "talo6-dct-backend".into(),
        branch: branch.map(String::from),
        worktree: Some("fix-int-tests".into()),
    });
    s
}

/// The `wt` tag of the node, when it draws one.
fn wt_tag(node: &Node) -> Option<(GRect, ThemeColor)> {
    let (text, color) = text_cmd(node, "wt")?;
    assert_eq!(*color, theme::solid(ThemeColor::TextSecondary));
    node.cmds.iter().find_map(|c| match c {
        DrawCmd::RoundedRect {
            rect,
            fill: Some(f),
            ..
        } if rect.x == text.x && rect.w == text.w => Some((*rect, f.token)),
        _ => None,
    })
}

#[test]
fn a_worktree_named_like_its_branch_is_a_wt_tag() {
    let mut s = placed(Some("bugfix/fix-int-tests"));
    s.agents = vec!["explore: tìm".into()];
    assert_eq!(
        card::place_text(&s),
        "talo6-dct-backend · bugfix/fix-int-tests"
    );
    let snap = snapshot(vec![s]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "a");
    let (place, _) = text_cmd(node, "talo6-dct-backend · bugfix/fix-int-tests").unwrap();
    let (tag, fill) = wt_tag(node).expect("a tag");
    assert_eq!(fill, ThemeColor::Fill);
    assert_eq!(tag.x, place.x + place.w + 6.0);
    // Centred on the line, whose 15 pt cannot centre 14 pt exactly.
    assert!((mid_y(tag) - mid_y(*place)).abs() <= 0.5);
    let (agents, _) = text_cmd(node, " · 1 agent").unwrap();
    assert_eq!(agents.x, tag.x + tag.w);
    // The tooltip names the worktree, over the place and the tag, clear of the agents' one.
    let tip = node
        .tips
        .iter()
        .find(|t| t.text == "talo6-dct-backend · bugfix/fix-int-tests (wt:fix-int-tests)")
        .unwrap_or_else(|| panic!("{:?}", node.tips));
    assert_eq!(
        (tip.rect.x, tip.rect.x + tip.rect.w),
        (place.x, tag.x + tag.w)
    );
    assert!(
        node.tips
            .iter()
            .any(|t| t.text == "explore: tìm" && apart(&t.rect, &tip.rect))
    );
}

#[test]
fn a_worktree_named_unlike_its_branch_is_spelled_out() {
    let s = placed(Some("main"));
    let line = "talo6-dct-backend · main (wt:fix-int-tests)";
    assert_eq!(card::place_text(&s), line);
    let snap = snapshot(vec![s]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "a");
    assert!(text_cmd(node, line).is_some());
    assert!(!texts(node).contains(&"wt"));
}

#[test]
fn the_place_without_a_branch_keeps_the_worktree() {
    assert_eq!(
        card::place_text(&placed(None)),
        "talo6-dct-backend (wt:fix-int-tests)"
    );
}

#[test]
fn the_place_is_cut_before_the_tag_and_the_agents() {
    let branch = format!("{}/fix-int-tests", "b".repeat(80));
    let mut s = placed(Some(&branch));
    s.status = "waiting".into();
    s.waiting_for = Some("input needed".into());
    s.agents = vec!["explore: tìm".into()];
    let label = layout::state_label(&s);
    let rest = format!("· {}", card::place_text(&s));
    let snap = snapshot(vec![s]);
    let built = render(&snap, &open());
    let node = card(&built.scene, "a");
    let (word, _) = text_cmd(node, &label).unwrap();
    assert_eq!(word.w, label.chars().count() as f64 * 7.0);
    let (place, _) = text_cmd(node, &rest).unwrap();
    assert!(place.w < rest.chars().count() as f64 * 7.0, "{place:?}");
    let (tag, _) = wt_tag(node).expect("a tag");
    let (agents, _) = text_cmd(node, " · 1 agent").unwrap();
    assert_eq!(agents.w, " · 1 agent".chars().count() as f64 * 7.0);
    assert_eq!(agents.x + agents.w, layout::CARD_INSET + layout::TEXT_W);
    assert!(place.x + place.w < tag.x && tag.x + tag.w <= agents.x);
}

#[test]
fn a_long_state_word_keeps_whichever_of_the_tag_and_the_agents_fits() {
    let right = layout::CARD_INSET + layout::TEXT_W;
    // A permission prompt names its tool, so the tool's name sets the width of the state word (7 pt a letter).
    let case = |chars: usize| {
        let mut s = approval("a");
        let asked = placed(Some("fix-int-tests"));
        (s.branch, s.place) = (asked.branch, asked.place);
        s.agents = vec!["explore: tìm".into()];
        let named = |s: &mut Session, name: String| {
            let Some(PendingState::One(p)) = &mut s.pending else {
                panic!("one pending approval");
            };
            p.tool = name;
        };
        named(&mut s, String::new());
        let bare = layout::state_label(&s).chars().count();
        named(&mut s, "t".repeat(chars - bare));
        let label = layout::state_label(&s);
        assert_eq!(label.chars().count(), chars);
        let built = render(&snapshot(vec![s]), &open());
        let node = card(&built.scene, "a").clone();
        let (word, _) = text_cmd(&node, &label).unwrap();
        (*word, node)
    };

    // 54 pt left: the tag (24 pt after 6 pt) fits, the 70 pt agent count does not.
    let (word, node) = case(62);
    let (tag, _) = wt_tag(&node).expect("the tag");
    assert!(
        tag.x >= word.x + word.w && tag.x + tag.w <= right,
        "{tag:?}"
    );
    assert!(text_cmd(&node, " · 1 agent").is_none());

    // 82 pt left: the agent count fits, the tag no longer does beside it.
    let (word, node) = case(58);
    let (agents, _) = text_cmd(&node, " · 1 agent").expect("the agent count");
    assert!(
        agents.x >= word.x + word.w && agents.x + agents.w <= right,
        "{agents:?}"
    );
    assert!(wt_tag(&node).is_none());
}

#[test]
fn the_title_tooltip_is_the_typed_prompt_or_the_cut_title() {
    let title_tips = |s: Session| {
        let title = s.title().to_string();
        let snap = snapshot(vec![s]);
        let built = render(&snap, &open());
        let node = card(&built.scene, "a");
        let rect = text_rect(node, &title);
        node.tips
            .iter()
            .filter(|t| t.rect == rect)
            .map(|t| t.text.clone())
            .collect::<Vec<_>>()
    };
    let mut s = finished("a");
    s.first_prompt = Some("Review lại UI".into());
    s.first_prompt_tip = Some("/brainstorm-pro review lại UI".into());
    assert_eq!(title_tips(s.clone()), ["/brainstorm-pro review lại UI"]);
    s.first_prompt_tip = None;
    assert!(title_tips(s.clone()).is_empty());
    let long = "Thêm bộ lọc theo site cho dashboard ".repeat(8);
    s.first_prompt = Some(long.clone());
    assert_eq!(title_tips(s.clone()), [long]);
    // An AI title drops the prompt's tooltip.
    s.first_prompt_tip = Some("/cook x".into());
    s.ai_title = Some("Ngắn".into());
    assert!(title_tips(s).is_empty());
}

#[test]
fn the_button_takes_the_place_of_the_time() {
    let right = layout::CARD_W - layout::CARD_PAD_RIGHT;
    let aged = |mut s: Session| {
        s.since = Some(now() - Duration::from_secs(2 * 3600));
        s
    };
    let mut ask = question("a");
    ask.status = "waiting".into();
    for (s, button) in [
        (aged(finished("a")), true),
        (aged(busy("a")), true),
        (aged(ask), false),
        (aged(approval("a")), false),
    ] {
        let snap = snapshot(vec![s]);
        let rest = render(&snap, &open());
        let rest = card(&rest.scene, "a");
        assert!(time_cmd(rest).is_some(), "the time at rest");
        let mut keyboard = open();
        keyboard.keyboard = true;
        keyboard.selected = Some("a".into());
        for panel in [hovered("a"), keyboard] {
            let built = render(&snap, &panel);
            let node = card(&built.scene, "a");
            assert_eq!(node.frame.h, rest.frame.h);
            let title = snap.sessions[0].title();
            assert_eq!(text_rect(node, title), text_rect(rest, title));
            let quick = hits_of(&built, node)
                .into_iter()
                .find(|(_, t)| matches!(t, Target::Reply(_) | Target::Stop(_)));
            if button {
                assert!(time_cmd(node).is_none(), "the button replaces the time");
                let (rect, _) = quick.expect("a button");
                assert_eq!((rect.x + rect.w, rect.y), (right, layout::CARD_PAD_Y));
            } else {
                assert!(time_cmd(node).is_some(), "no button, the time stays");
                assert!(quick.is_none());
            }
        }
    }
}

#[test]
fn outside_cmux_the_end_control_takes_the_place_of_the_time() {
    for mut s in [finished("a"), busy("a")] {
        s.since = Some(now() - Duration::from_secs(2 * 3600));
        let mut snap = snapshot(vec![s]);
        snap.outside_cmux.insert("a".into(), (10, 1));
        let rest = render(&snap, &open());
        let rest = card(&rest.scene, "a");
        assert!(time_cmd(rest).is_some(), "the time at rest");
        assert!(!symbols(rest).contains(&"xmark"));
        let mut keyboard = open();
        keyboard.keyboard = true;
        keyboard.selected = Some("a".into());
        for panel in [hovered("a"), keyboard] {
            let built = render(&snap, &panel);
            let node = card(&built.scene, "a");
            assert!(symbols(node).contains(&"xmark"));
            assert!(
                time_cmd(node).is_none(),
                "the end control replaces the time"
            );
            assert_eq!(node.frame.h, rest.frame.h);
            let title = snap.sessions[0].title();
            assert_eq!(text_rect(node, title), text_rect(rest, title));
        }
    }
}

#[test]
fn a_send_in_flight_takes_the_place_of_the_time() {
    for (s, kind) in [
        (finished("a"), SendKind::Reply),
        (busy("a"), SendKind::Stop),
    ] {
        for state in [SendState::Sending, SendState::Sent, SendState::Failed] {
            let mut snap = snapshot(vec![s.clone()]);
            snap.sends.insert(SendKey::new("a", kind), (state, now()));
            let built = render(&snap, &open());
            let node = card(&built.scene, "a");
            assert!(time_cmd(node).is_none(), "{kind:?} {state:?}");
            let left = layout::CARD_W - layout::CARD_PAD_RIGHT - theme::ROW_BUTTON;
            let face = node
                .cmds
                .iter()
                .filter_map(|c| match c {
                    DrawCmd::Symbol { rect, .. } => Some(*rect),
                    _ => None,
                })
                .chain(node.spinner)
                .any(|r| r.x > left && r.y < layout::CARD_PAD_Y + theme::ROW_BUTTON);
            assert!(face, "{kind:?} {state:?}: {:?}", node.cmds);
        }
    }
}

#[test]
fn the_open_list_stays_under_the_footer_without_chrome() {
    let mut snap = snapshot(vec![finished("a")]);
    snap.procs.insert("a".into(), tail_procs("a"));
    snap.chrome_connected.insert("a".into());
    let mut panel = open();
    panel.open_procs.insert("a".into());
    let with = card_layout(&snap.sessions[0], &snap, &panel, &FakeMeasure);
    snap.chrome_connected.clear();
    let built = render(&snap, &panel);
    let node = card(&built.scene, "a");
    let l = card_layout(&snap.sessions[0], &snap, &panel, &FakeMeasure);
    assert_eq!(l.height, with.height);
    let footer = l.find(Block::Footer).unwrap();
    let list = l.find(Block::Procs).unwrap();
    assert_eq!(list.y, footer.y + footer.h);
    assert!(!texts(node).contains(&CHROME_LINE_TEXT));
    assert!(footer_rule(node).is_some());
    let (numbers, _) = text_cmd(node, "2,6 GB").unwrap();
    assert_eq!(numbers.y, footer_line(&l));
    let (row, _) = text_cmd(node, "vite").expect("the list's rows");
    assert!(row.y >= list.y, "{row:?}");
}

#[test]
fn a_closed_row_shows_the_repo_and_no_worktree() {
    let s = placed(Some("bugfix/fix-int-tests"));
    let cs = s.closed(now());
    let mut snap = snapshot(vec![]);
    snap.closed = vec![cs.clone()];
    snap.closed_rows = vec![plain_row(&cs)];
    let mut panel = open();
    panel.closed_open = true;
    let built = render(&snap, &panel);
    let all: Vec<&str> = built.scene.nodes.iter().flat_map(texts).collect();
    assert!(
        all.contains(&"talo6-dct-backend · bugfix/fix-int-tests"),
        "{all:?}"
    );
}
