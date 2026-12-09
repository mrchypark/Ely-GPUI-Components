use gpui::{
    Context, IntoElement, KeyUpEvent, Keystroke, Modifiers, ParentElement, Render, TestAppContext,
    Window, div,
};

use super::setup;
use crate::{forms::Switch, theme::Theme};

struct SwitchFixture {
    on: bool,
    rtl: bool,
    disabled: bool,
    changes: Vec<bool>,
}

impl Render for SwitchFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div().child(
            Switch::new("rtl-switch", self.on)
                .label("Notifications")
                .rtl(self.rtl)
                .disabled(self.disabled)
                .on_change(move |on, _, cx| {
                    view.update(cx, |view, cx| {
                        view.on = on;
                        view.changes.push(on);
                        cx.notify();
                    })
                }),
        )
    }
}

fn assert_geometry(rtl: bool, on: bool, cx: &mut gpui::VisualTestContext) {
    let track = cx.debug_bounds("switch-track").expect("switch track");
    let thumb = cx.debug_bounds("switch-thumb").expect("switch thumb");
    let label = cx.debug_bounds("switch-label").expect("switch label");
    let thumb_is_left = thumb.center().x < track.center().x;

    assert_eq!(
        thumb_is_left,
        on == rtl,
        "rtl={rtl}, on={on}, track={track:?}, thumb={thumb:?}"
    );
    if rtl {
        assert!(
            label.right() <= track.left(),
            "RTL label must precede its track: label={label:?}, track={track:?}"
        );
    } else {
        assert!(
            track.right() <= label.left(),
            "LTR track must precede its label: track={track:?}, label={label:?}"
        );
    }
}

#[gpui::test]
fn switch_rtl_mirrors_thumb_endpoints_and_label_order_with_reduced_motion(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| Theme::update(cx, |theme| theme.reduced_motion = true));
    let (view, cx) = cx.add_window_view(|_, _| SwitchFixture {
        on: false,
        rtl: false,
        disabled: false,
        changes: Vec::new(),
    });

    for (rtl, on) in [(false, false), (false, true), (true, false), (true, true)] {
        view.update(cx, |view, cx| {
            view.rtl = rtl;
            view.on = on;
            cx.notify();
        });
        cx.run_until_parked();
        assert_geometry(rtl, on, cx);
    }
}

fn release(key: &str, cx: &mut gpui::VisualTestContext) {
    let os = cx.update(|_, cx| cx.platform_info().os);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse_with_os(key, os).expect("valid key"),
    });
}

#[gpui::test]
fn switch_rtl_keeps_activation_and_disabled_behavior(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| SwitchFixture {
        on: false,
        rtl: true,
        disabled: false,
        changes: Vec::new(),
    });
    cx.run_until_parked();

    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("space");
    release("space", cx);
    cx.simulate_keystrokes("enter");
    release("enter", cx);
    let bounds = cx.debug_bounds("switch-track").expect("switch track");
    cx.simulate_click(bounds.center(), Modifiers::none());
    assert_eq!(
        view.read_with(cx, |view, _| view.changes.clone()),
        &[true, false, true]
    );

    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    let bounds = cx
        .debug_bounds("switch-track")
        .expect("disabled switch track");
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.simulate_keystrokes("space enter");
    release("space", cx);
    release("enter", cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.changes.clone()),
        &[true, false, true]
    );
}
