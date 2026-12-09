use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, TouchDragEvent,
    TouchPhase, VisualTestContext, Window, div, point, px,
};
use serde_json::Value;

use super::{Slider, fraction, keyed, value_at};

#[test]
fn values_snap_to_the_step_and_stay_in_range() {
    assert_eq!(fraction(25.0, 0.0, 100.0), 0.25);
    assert_eq!(value_at(0.26, 0.0, 100.0, 5.0), 25.0);
    assert_eq!(value_at(1.4, 0.0, 100.0, 5.0), 100.0);
    assert_eq!(value_at(0.5, -1.0, 1.0, 0.5), 0.0);
}

#[test]
fn keys_step_jump_and_reach_the_ends() {
    assert_eq!(
        keyed("right", 10.0, 0.0, 100.0, 1.0, false, false),
        Some(11.0)
    );
    assert_eq!(
        keyed("pagedown", 5.0, 0.0, 100.0, 1.0, false, false),
        Some(0.0)
    );
    assert_eq!(
        keyed("end", 5.0, 0.0, 100.0, 1.0, false, false),
        Some(100.0)
    );
    assert_eq!(keyed("a", 5.0, 0.0, 100.0, 1.0, false, false), None);
}

struct RtlProbe {
    rtl: bool,
    vertical: bool,
    disabled: bool,
    value: f64,
    changes: Rc<RefCell<Vec<f64>>>,
}

impl Render for RtlProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let slider = Slider::new("rtl-track", self.value)
            .rtl(self.rtl)
            .disabled(self.disabled)
            .on_change(move |value, _, cx| {
                view.update(cx, |probe, cx| {
                    probe.value = value;
                    probe.changes.borrow_mut().push(value);
                    cx.notify();
                })
            });
        let slider = if self.vertical {
            slider.vertical()
        } else {
            slider
        };
        div().w(px(240.)).h(px(240.)).child(slider)
    }
}

#[gpui::test]
fn horizontal_rtl_slider_reverses_real_pointer_keyboard_and_touch_input(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    cx.update(|cx| crate::theme::Theme::update(cx, |theme| theme.touch_mode = true));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|_, _| RtlProbe {
        rtl: false,
        vertical: false,
        disabled: false,
        value: 50.,
        changes: changes.clone(),
    });

    for (rtl, left, right, left_key, touch_right) in
        [(false, 0., 100., 49., 75.), (true, 100., 0., 51., 25.)]
    {
        view.update(cx, |probe, cx| {
            probe.rtl = rtl;
            probe.value = 50.;
            probe.changes.borrow_mut().clear();
            cx.notify();
        });
        cx.run_until_parked();
        let track = cx.debug_bounds("slider-track").expect("slider track");
        let at = |fraction| point(track.left() + track.size.width * fraction, track.center().y);

        cx.simulate_click(at(0.), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |probe, _| probe.value), left);
        cx.simulate_click(at(1.), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |probe, _| probe.value), right);

        view.update(cx, |probe, cx| {
            probe.value = 50.;
            cx.notify();
        });
        cx.run_until_parked();
        let thumb = cx.debug_bounds("slider-thumb-0").expect("slider thumb");
        cx.simulate_click(thumb.center(), Modifiers::none());
        cx.simulate_keystrokes("left");
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |probe, _| probe.value), left_key);
        cx.simulate_keystrokes("home");
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |probe, _| probe.value),
            0.,
            "Home stays logical"
        );
        cx.simulate_keystrokes("end");
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |probe, _| probe.value),
            100.,
            "Home/End stay logical"
        );

        view.update(cx, |probe, cx| {
            probe.value = 50.;
            cx.notify();
        });
        cx.run_until_parked();
        let track = cx.debug_bounds("slider-track").expect("slider track");
        let start = point(track.center().x, track.center().y);
        let end = point(track.left() + track.size.width * 0.75, track.center().y);
        cx.simulate_event(TouchDragEvent {
            phase: TouchPhase::Started,
            start_position: start,
            position: start,
        });
        cx.simulate_event(TouchDragEvent {
            phase: TouchPhase::Moved,
            start_position: start,
            position: end,
        });
        cx.simulate_event(TouchDragEvent {
            phase: TouchPhase::Ended,
            start_position: start,
            position: end,
        });
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |probe, _| probe.value), touch_right);
    }

    view.update(cx, |probe, cx| {
        probe.rtl = true;
        probe.vertical = true;
        probe.value = 50.;
        cx.notify();
    });
    cx.run_until_parked();
    let track = cx
        .debug_bounds("slider-track")
        .expect("vertical slider track");
    let at = |fraction| {
        point(
            track.center().x,
            track.bottom() - track.size.height * fraction,
        )
    };
    cx.simulate_click(at(0.), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |probe, _| probe.value),
        0.,
        "RTL does not reverse vertical pointer input"
    );
    cx.simulate_click(at(1.), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |probe, _| probe.value), 100.);

    view.update(cx, |probe, cx| {
        probe.value = 50.;
        cx.notify();
    });
    cx.run_until_parked();
    let thumb = cx
        .debug_bounds("slider-thumb-0")
        .expect("vertical slider thumb");
    cx.simulate_click(thumb.center(), Modifiers::none());
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |probe, _| probe.value),
        49.,
        "RTL does not reverse vertical keys"
    );
}

#[gpui::test]
fn slider_exposes_increment_and_decrement_actions_only_when_enabled(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let (view, cx) = cx.add_window_view(|_, _| RtlProbe {
        rtl: false,
        vertical: false,
        disabled: false,
        value: 75.,
        changes: Rc::new(RefCell::new(Vec::new())),
    });

    let action_surface = |cx: &mut VisualTestContext| {
        let tree: Value = serde_json::from_str(
            &cx.update(|window, _| window.debug_a11y_tree_json().expect("a tree was captured")),
        )
        .expect("accessibility tree JSON");
        let node = tree["nodes"]
            .as_object()
            .expect("accessibility nodes")
            .values()
            .find(|node| node["aria"]["role"] == "Slider")
            .expect("slider accessibility node");
        let id = node["accesskit_id"]
            .as_str()
            .expect("slider node ID")
            .parse::<u64>()
            .expect("numeric slider node ID");
        (
            gpui::accesskit::NodeId(id),
            node["aria"]["on_action"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
        )
    };
    let dispatch = |cx: &mut VisualTestContext, _target_node, action| {
        match action {
            gpui::AccessibleAction::Increment => cx.simulate_keystrokes("up"),
            gpui::AccessibleAction::Decrement => cx.simulate_keystrokes("down"),
            _ => {}
        }
        cx.run_until_parked();
    };

    let (node, actions) = action_surface(cx);
    let thumb = cx
        .debug_bounds("slider-thumb-0")
        .expect("enabled slider thumb");
    cx.simulate_click(thumb.center(), Modifiers::none());
    assert!(actions.iter().any(|action| action == "Increment"));
    assert!(actions.iter().any(|action| action == "Decrement"));
    dispatch(cx, node, gpui::AccessibleAction::Increment);
    assert_eq!(view.read_with(cx, |probe, _| probe.value), 76.);
    let (node, _) = action_surface(cx);
    dispatch(cx, node, gpui::AccessibleAction::Decrement);
    assert_eq!(view.read_with(cx, |probe, _| probe.value), 75.);

    view.update(cx, |probe, cx| {
        probe.rtl = true;
        probe.value = 99.;
        cx.notify();
    });
    cx.run_until_parked();
    let (node, rtl_actions) = action_surface(cx);
    assert!(rtl_actions.iter().any(|action| action == "Increment"));
    assert!(rtl_actions.iter().any(|action| action == "Decrement"));
    dispatch(cx, node, gpui::AccessibleAction::Increment);
    assert_eq!(
        view.read_with(cx, |probe, _| probe.value),
        100.,
        "RTL Increment stays logical"
    );
    let (node, _) = action_surface(cx);
    dispatch(cx, node, gpui::AccessibleAction::Increment);
    assert_eq!(
        view.read_with(cx, |probe, _| probe.value),
        100.,
        "Increment clamps at max"
    );
    let (node, _) = action_surface(cx);
    dispatch(cx, node, gpui::AccessibleAction::Decrement);
    assert_eq!(
        view.read_with(cx, |probe, _| probe.value),
        99.,
        "RTL Decrement stays logical"
    );

    view.update(cx, |probe, cx| {
        probe.value = 0.;
        cx.notify();
    });
    cx.run_until_parked();
    let (node, _) = action_surface(cx);
    dispatch(cx, node, gpui::AccessibleAction::Decrement);
    assert_eq!(
        view.read_with(cx, |probe, _| probe.value),
        0.,
        "Decrement clamps at min"
    );

    view.update(cx, |probe, cx| {
        probe.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    let (node, disabled_actions) = action_surface(cx);
    assert!(
        cx.update(|window, cx| window.focused(cx).is_none()),
        "disabling the slider releases its focus"
    );
    let disabled_tree: Value =
        serde_json::from_str(&cx.update(|window, _| window.debug_a11y_tree_json().unwrap()))
            .unwrap();
    assert!(
        disabled_tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter(|node| node["aria"]["role"] == "Slider")
            .all(
                |node| !node["aria"]["on_action"].as_array().is_some_and(|actions| {
                    actions
                        .iter()
                        .any(|a| a == "Increment" || a == "Decrement" || a == "Focus")
                })
            )
    );
    assert!(!disabled_actions.iter().any(|action| action == "Increment"));
    assert!(!disabled_actions.iter().any(|action| action == "Decrement"));
    dispatch(cx, node, gpui::AccessibleAction::Decrement);
    assert_eq!(
        view.read_with(cx, |probe, _| probe.value),
        0.,
        "disabled slider ignores accessibility actions"
    );
}

struct NamedSlider;

impl Render for NamedSlider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(240.))
            .child(Slider::new("named", 50.).aria_label("Source position"))
    }
}

#[gpui::test]
fn slider_exposes_its_explicit_accessibility_label(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let (_, cx) = cx.add_window_view(|_, _| NamedSlider);
    cx.run_until_parked();
    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("accessibility tree")),
    )
    .expect("accessibility JSON");
    assert!(
        tree["nodes"]
            .as_object()
            .expect("nodes")
            .values()
            .any(|node| {
                node["aria"]["role"] == "Slider" && node["aria"]["label"] == "Source position"
            })
    );
}
