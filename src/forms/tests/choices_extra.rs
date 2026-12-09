use super::*;

#[gpui::test]
fn a_full_enter_press_opens_a_multi_select_and_keeps_it_open(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Several { chosen: Vec::new() });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter");
    release("enter", cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |view, _| view.chosen.clone()), ["a"]);
}

struct DisabledMulti {
    chosen: Vec<SharedString>,
    disabled: bool,
    changes: usize,
    next: Entity<TextInput>,
}

impl Render for DisabledMulti {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div()
            .flex()
            .flex_col()
            .child(
                MultiSelect::new("disabled-multi", abc(false))
                    .selected(self.chosen.clone())
                    .disabled(self.disabled)
                    .on_change(move |next, _, cx| {
                        view.update(cx, |view, cx| {
                            view.chosen = next.to_vec();
                            view.changes += 1;
                            cx.notify();
                        });
                    }),
            )
            .child(crate::forms::Input::new(&self.next))
    }
}

#[gpui::test]
fn disabling_an_open_multi_select_closes_it_and_blocks_changes(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|window, cx| DisabledMulti {
        chosen: vec!["a".into()],
        disabled: false,
        changes: 0,
        next: cx.new(|cx| TextInput::new(window, cx)),
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter");
    release("enter", cx);
    cx.run_until_parked();
    assert!(cx.debug_bounds("option-list").is_some());

    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("option-list").is_none());
    assert!(cx.update(|window, cx| window.focused(cx)).is_none());
    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("accessibility tree")),
    )
    .expect("valid accessibility JSON");
    let field = tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .find(|node| node["aria"]["role"] == "ComboBox")
        .expect("disabled multi select accessibility node");
    assert!(
        !field["aria"]["on_action"]
            .as_array()
            .is_some_and(|actions| actions
                .iter()
                .any(|action| action == "Click" || action == "Focus")),
        "disabled multi select exposes no AX Click or Focus"
    );
    let chip = cx.debug_bounds("multi-chip-0").expect("selected chip");
    cx.simulate_click(
        point(chip.right() - px(4.), chip.center().y),
        Modifiers::none(),
    );
    let field = cx.debug_bounds("multi-select-root").expect("multi select");
    cx.simulate_click(field.center(), Modifiers::none());
    cx.simulate_keystrokes("backspace enter space down");
    cx.run_until_parked();
    assert!(cx.debug_bounds("option-list").is_none());
    view.read_with(cx, |view, _| {
        assert_eq!(view.chosen, ["a"]);
        assert_eq!(view.changes, 0);
    });
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
        assert!(view.read(cx).next.read(cx).focus().is_focused(window));
    });
    view.update(cx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    cx.run_until_parked();
    let chip = cx.debug_bounds("multi-chip-0").expect("enabled chip");
    cx.simulate_click(
        point(chip.right() - px(10.), chip.center().y),
        Modifiers::none(),
    );
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert!(view.chosen.is_empty());
        assert_eq!(view.changes, 1);
    });
}

struct MultiWithDisabledChoice {
    chosen: Vec<SharedString>,
    changes: usize,
}

impl Render for MultiWithDisabledChoice {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        MultiSelect::new("multi-disabled-choice", abc(true))
            .selected(self.chosen.clone())
            .on_change(move |next, _, cx| {
                view.update(cx, |view, cx| {
                    view.chosen = next.to_vec();
                    view.changes += 1;
                    cx.notify();
                });
            })
    }
}

#[gpui::test]
fn disabled_selected_choice_cannot_be_removed_by_chip_or_backspace(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| MultiWithDisabledChoice {
        chosen: vec!["a".into(), "b".into()],
        changes: 0,
    });
    cx.run_until_parked();
    let disabled_chip = cx
        .debug_bounds("multi-chip-1")
        .expect("disabled selected chip");
    cx.simulate_click(
        point(disabled_chip.right() - px(4.), disabled_chip.center().y),
        Modifiers::none(),
    );
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(view.chosen, ["a", "b"]);
        assert_eq!(view.changes, 0);
    });
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(view.chosen, ["b"]);
        assert_eq!(view.changes, 1);
    });
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(view.chosen, ["b"]);
        assert_eq!(view.changes, 1);
    });
}

/// A free size field that steps by one and keeps each value it sends.
struct Stepped {
    field: Entity<TextInput>,
    sent: Vec<String>,
}

impl Render for Stepped {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let sizes = ["10", "12"].map(|size| Choice::new(size, size));
        let combobox = Combobox::new("size", &self.field, sizes)
            .free()
            .selected("10")
            .steps(|text, by| {
                let size = text.trim().parse::<i32>().ok()? + i32::from(by);
                Some(SharedString::from(size.to_string()))
            })
            .on_change(move |value, _, cx| {
                view.update(cx, |view, cx| {
                    view.sent.push(value.to_string());
                    cx.notify();
                })
            });
        div().pt(px(200.0)).w(px(240.0)).child(combobox)
    }
}

#[gpui::test]
fn the_arrows_and_keys_step_a_combobox(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| Theme::update(cx, |theme| theme.reduced_motion = true));
    let (view, cx) = cx.add_window_view(|window, cx| Stepped {
        field: cx.new(|cx| TextInput::new(window, cx)),
        sent: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    frames(cx);
    for half in [
        "combobox-step-up",
        "combobox-step-down",
        "combobox-step-down",
    ] {
        let at = cx
            .debug_bounds(half)
            .unwrap_or_else(|| panic!("{half} is drawn"))
            .center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_click(at, Modifiers::none());
        frames(cx);
    }
    assert_eq!(
        view.read_with(cx, |view, _| view.sent.clone()),
        ["11", "10", "9"]
    );
    let field = view.read_with(cx, |view, _| view.field.clone());
    let focus = field.read_with(cx, |field, _| field.focus().clone());
    cx.update(|window, cx| focus.focus(window, cx));
    frames(cx);
    cx.simulate_keystrokes("up up down");
    frames(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.sent.clone()),
        ["11", "10", "9", "10", "11", "10"]
    );
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_string()),
        "10"
    );
}
