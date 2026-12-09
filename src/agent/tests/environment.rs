use gpui::{
    AppContext as _, Context, Entity, IntoElement, KeyBinding, ParentElement, Render, SharedString,
    Styled, TestAppContext, VisualTestContext, Window, div, px, size,
};
use jiff::Timestamp;
use serde_json::Value;

use super::{press, settle};
use crate::{
    agent::{
        Checkpoint, CheckpointList, McpServer, McpServerList, Memory, MemoryPanel, SandboxState,
        SandboxStatus, ServerState,
    },
    forms::{self, TextInput},
    primitives::FocusNext,
    theme::Theme,
};

fn setup(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        forms::bind_keys(cx);
        cx.bind_keys([KeyBinding::new("tab", FocusNext, None)]);
    });
}

/// A memory panel over a field, and the words it kept.
struct Memories {
    field: Entity<TextInput>,
    disabled: Option<bool>,
    kept: Vec<String>,
    forgotten: Vec<SharedString>,
}

impl Render for Memories {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let add_view = cx.entity();
        let forget_view = cx.entity();
        let memory = Memory {
            key: "tone".into(),
            text: "Prefers plain words".into(),
            source: None,
            at: Timestamp::UNIX_EPOCH,
        };
        let mut panel = MemoryPanel::new("memory", &self.field, [memory]);
        if let Some(disabled) = self.disabled {
            panel = panel.disabled(disabled);
        }
        div().w(px(360.0)).child(
            panel
                .on_add(move |text, _, cx| {
                    add_view.update(cx, |memories, _| memories.kept.push(text.to_string()))
                })
                .on_forget(move |key, _, cx| {
                    forget_view.update(cx, |memories, _| memories.forgotten.push(key.clone()))
                }),
        )
    }
}

fn memories(cx: &mut TestAppContext) -> (Entity<Memories>, &mut VisualTestContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|window, cx| Memories {
        field: cx.new(|cx| TextInput::new(window, cx)),
        disabled: None,
        kept: Vec::new(),
        forgotten: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    (view, cx)
}

#[gpui::test]
fn disabled_memory_controls_are_visible_ax_disabled_and_inert(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|window, cx| Memories {
        field: cx.new(|cx| TextInput::new(window, cx)),
        disabled: Some(true),
        kept: Vec::new(),
        forgotten: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);

    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_input("must not be kept");
    press("enter", cx);
    view.read_with(cx, |memories, cx| {
        assert!(memories.field.read(cx).is_disabled());
        assert!(
            memories.kept.is_empty(),
            "disabled memory input must stay inert"
        );
    });

    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("a tree was captured")),
    )
    .expect("accessibility tree JSON");
    let controls: Vec<_> = tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .filter(|node| node["aria"]["label"] == "Remember" || node["aria"]["label"] == "Forget")
        .map(|node| {
            (
                node["accesskit_id"]
                    .as_str()
                    .expect("memory control node ID")
                    .parse::<u64>()
                    .expect("numeric memory control node ID"),
                node["aria"]["on_action"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(controls.len(), 2, "memory controls remain visible: {tree}");
    assert!(
        controls.iter().all(|(_, actions)| {
            !actions
                .iter()
                .any(|action| action == "Click" || action == "Focus")
        }),
        "disabled memory control semantics: {controls:?}"
    );
    cx.run_until_parked();
    view.read_with(cx, |memories, _| {
        assert!(
            memories.kept.is_empty(),
            "disabled Remember must ignore accessibility Click"
        );
        assert!(
            memories.forgotten.is_empty(),
            "disabled Forget must ignore accessibility Click"
        );
    });
}

#[gpui::test]
fn default_memory_panel_preserves_a_callers_disabled_input(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|window, cx| Memories {
        field: cx.new(|cx| {
            let mut field = TextInput::new(window, cx);
            field.set_disabled(true, cx);
            field
        }),
        disabled: None,
        kept: Vec::new(),
        forgotten: Vec::new(),
    });
    settle(cx);
    assert!(
        view.read_with(cx, |memories, cx| memories.field.read(cx).is_disabled()),
        "MemoryPanel without an override must preserve the caller's disabled input"
    );
}

#[gpui::test]
fn explicit_memory_panel_disabled_false_enables_its_input(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|window, cx| Memories {
        field: cx.new(|cx| {
            let mut field = TextInput::new(window, cx);
            field.set_disabled(true, cx);
            field
        }),
        disabled: Some(false),
        kept: Vec::new(),
        forgotten: Vec::new(),
    });
    settle(cx);
    assert!(
        !view.read_with(cx, |memories, cx| memories.field.read(cx).is_disabled()),
        "an explicit false override must re-enable the caller's input"
    );
}

#[gpui::test]
fn enter_keeps_a_memory_and_empties_the_field(cx: &mut TestAppContext) {
    let (view, cx) = memories(cx);
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_input("  ");
    press("enter", cx);
    cx.simulate_input("Lifts stay under 20%");
    press("enter", cx);
    view.read_with(cx, |memories, cx| {
        assert_eq!(
            memories.kept,
            ["Lifts stay under 20%"],
            "blank words are kept out"
        );
        assert_eq!(memories.field.read(cx).text(), "");
    });
}

/// Two servers, and the switches thrown.
struct Servers {
    disabled: bool,
    thrown: Vec<(SharedString, bool)>,
}

impl Render for Servers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let server = |key: &str, state| McpServer {
            key: key.to_string().into(),
            name: key.to_string().into(),
            detail: "npx server".into(),
            state,
            tools: 3,
        };
        div().w(px(360.0)).child(
            McpServerList::new(
                "servers",
                [
                    server("files", ServerState::Connected),
                    server("web", ServerState::Off),
                ],
            )
            .disabled(self.disabled)
            .on_toggle(move |key, on, _, cx| {
                view.update(cx, |servers, _| servers.thrown.push((key.clone(), on)))
            }),
        )
    }
}

#[gpui::test]
fn a_servers_switch_turns_it_off_and_on(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Servers {
        disabled: false,
        thrown: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("space", cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("space", cx);
    let thrown = view.read_with(cx, |servers, _| servers.thrown.clone());
    assert_eq!(thrown, [("files".into(), false), ("web".into(), true)]);
}

#[gpui::test]
fn disabled_server_switches_are_ax_disabled_and_inert(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Servers {
        disabled: true,
        thrown: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);

    cx.update(|window, cx| window.focus_next(cx));
    press("space", cx);
    assert!(
        view.read_with(cx, |servers, _| servers.thrown.is_empty()),
        "disabled server switches must not toggle"
    );

    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("a tree was captured")),
    )
    .expect("accessibility tree JSON");
    let switches: Vec<_> = tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .filter(|node| node["aria"]["role"] == "Switch")
        .collect();
    assert_eq!(
        switches.len(),
        2,
        "disabled server switches remain visible: {tree}"
    );
    assert!(
        switches.iter().all(|node| {
            !node["aria"]["on_action"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|action| action == "Click" || action == "Focus")
        }),
        "disabled server switch semantics: {switches:?}"
    );
}

/// Three checkpoints standing on the middle one, and the rewinds asked for.
struct Points {
    asked: Vec<usize>,
}

impl Render for Points {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let point = |key: &str| Checkpoint {
            key: key.to_string().into(),
            label: key.to_string().into(),
            at: Timestamp::UNIX_EPOCH,
            files: 2,
        };
        div().w(px(360.0)).child(
            CheckpointList::new(
                "points",
                [point("first"), point("second"), point("third")],
                1,
            )
            .on_rewind(move |ix, _, cx| view.update(cx, |points, _| points.asked.push(ix))),
        )
    }
}

#[gpui::test]
fn every_checkpoint_but_the_current_rewinds(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Points { asked: Vec::new() });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    assert_eq!(
        view.read_with(cx, |points, _| points.asked.clone()),
        [2, 0],
        "newest first, the current skipped"
    );
}

/// A sandbox past its memory limit and checkpoints whose current one left.
struct Overrun;

impl Render for Overrun {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let point = Checkpoint {
            key: "one".into(),
            label: "One".into(),
            at: Timestamp::UNIX_EPOCH,
            files: 1,
        };
        div()
            .w(px(360.0))
            .child(SandboxStatus::new("box", "python", SandboxState::Ready).memory(5, 4))
            .child(CheckpointList::new("points", [point], 4))
    }
}

#[gpui::test]
fn memory_past_its_limit_and_a_gone_checkpoint_draw(cx: &mut TestAppContext) {
    setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| Overrun);
    settle(cx);
}

struct MaximumCheckpoint;

impl Render for MaximumCheckpoint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let point = Checkpoint {
            key: "max".into(),
            label: "Checkpoint label remains readable".into(),
            at: Timestamp::UNIX_EPOCH,
            files: 1,
        };
        div().size_full().child(
            CheckpointList::new("maximum-checkpoint", [point], 0)
                .time_labels([Some("Yesterday at 10:30".into())]),
        )
    }
}

#[gpui::test]
fn maximum_font_checkpoint_stacks_its_time_below_a_readable_label(cx: &mut TestAppContext) {
    setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| MaximumCheckpoint);
    cx.update(|window, _| {
        window.set_rem_size(px(16.0 * 53.0 / 17.0));
        window.resize(size(px(402.0), px(900.0)));
    });
    settle(cx);

    let title = cx.debug_bounds("timeline-title").expect("checkpoint label");
    let time = cx.debug_bounds("timeline-time").expect("checkpoint time");
    assert!(
        title.size.width >= px(16.0 * 53.0 / 17.0 * 8.0),
        "the label keeps an eight-rem word lane: {title:?}"
    );
    assert!(
        time.top() >= title.bottom(),
        "the time stacks below the maximum-font label: {title:?} {time:?}"
    );
}

#[test]
#[should_panic(expected = "cpu 1.8 of 1")]
fn cpu_past_full_fails_loud() {
    let _ = SandboxStatus::new("box", "python", SandboxState::Ready).cpu(1.8);
}
