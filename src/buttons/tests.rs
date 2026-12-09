use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyBinding, KeyUpEvent, Keystroke,
    Modifiers, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window, div,
    point, px,
};

use super::{Button, SegmentedControl, ToggleButton, ToggleItem};
use crate::{
    primitives::{FocusNext, FocusScope},
    theme::Theme,
};

struct ProviderButton;

impl Render for ProviderButton {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(327.)).child(
            Button::new("provider", "Continue with GitHub")
                .full_width()
                .debug_selector(|| "provider-button".into()),
        )
    }
}

#[gpui::test]
fn maximum_text_keeps_the_provider_name_visible_in_a_full_width_button(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    cx.update(|cx| Theme::update(cx, |theme| theme.touch_mode = true));
    for size in [14., 15., 16., 17., 19., 21., 23., 28., 33., 40., 47., 53.] {
        let (_, vcx) = cx.add_window_view(|window, _| {
            window.set_rem_size(px(16. * size / 17.));
            ProviderButton
        });
        vcx.run_until_parked();
        let button = vcx.debug_bounds("provider-button").unwrap();
        let label = vcx.debug_bounds("full-width-button-label").unwrap();
        assert!(button.right() <= px(327.));
        assert!(
            button.size.height >= px(48.),
            "touch target stays usable at {size}: {button:?}"
        );
        assert!(
            label.left() >= button.left()
                && label.right() <= button.right()
                && label.top() >= button.top()
                && label.bottom() <= button.bottom(),
            "complete provider label stays within button at {size}: {label:?}, {button:?}"
        );
        if size == 53. {
            assert!(
                button.size.height > px(120.),
                "the full provider label needs two lines: {button:?}"
            );
        }
    }
}

/// One button that counts its presses.
struct Bench {
    root: FocusHandle,
    loading: bool,
    presses: usize,
}

impl Render for Bench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        FocusScope::new(&self.root).root().size_full().child(
            Button::new("save", "Save")
                .loading(self.loading)
                .on_click(move |_, _, cx| view.update(cx, |bench, _| bench.presses += 1)),
        )
    }
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    let os = cx.update(|_, cx| cx.platform_info().os);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse_with_os(key, os).expect("a key"),
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_loading_button_ignores_presses_and_keeps_its_tab_stop(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        cx.bind_keys([KeyBinding::new("tab", FocusNext, None)]);
    });
    let (view, cx) = cx.add_window_view(|_, cx| Bench {
        root: cx.focus_handle(),
        loading: true,
        presses: 0,
    });
    let root = view.read_with(cx, |bench, _| bench.root.clone());
    cx.update(|window, cx| window.focus(&root, cx));
    press("tab", cx);
    press("enter", cx);
    assert_eq!(view.read_with(cx, |bench, _| bench.presses), 0);
    view.update(cx, |bench, cx| {
        bench.loading = false;
        cx.notify();
    });
    cx.run_until_parked();
    press("enter", cx);
    assert_eq!(
        view.read_with(cx, |bench, _| bench.presses),
        1,
        "focus stayed on it"
    );
}

/// One toggle that counts its presses.
struct Toggles {
    disabled: bool,
    presses: usize,
}

impl Render for Toggles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div().size_full().child(
            ToggleButton::new("bold", ToggleItem::new("bold").label("B"), false)
                .disabled(self.disabled)
                .on_toggle(move |_, _, cx| view.update(cx, |toggles, _| toggles.presses += 1)),
        )
    }
}

#[gpui::test]
fn a_disabled_toggle_ignores_clicks(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (view, cx) = cx.add_window_view(|_, _| Toggles {
        disabled: true,
        presses: 0,
    });
    cx.simulate_click(point(px(4.0), px(4.0)), Modifiers::none());
    assert_eq!(view.read_with(cx, |toggles, _| toggles.presses), 0);
    view.update(cx, |toggles, cx| {
        toggles.disabled = false;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_click(point(px(4.0), px(4.0)), Modifiers::none());
    assert_eq!(view.read_with(cx, |toggles, _| toggles.presses), 1);
}

/// Segments whose chosen value left with a change of list.
struct Stale;

impl Render for Stale {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(300.0)).child(
            SegmentedControl::new("views", "gone")
                .segment("list", "List", None)
                .segment("grid", "Grid", None),
        )
    }
}

#[gpui::test]
fn a_choice_missing_from_its_segments_marks_none(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|_, _| Stale);
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
    }
    assert!(cx.debug_bounds("segment list").is_some());
    assert!(
        cx.debug_bounds("segment-thumb").is_none(),
        "no thumb marks a choice"
    );
}

struct NarrowSegments;

impl Render for NarrowSegments {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "narrow-segments".into())
            .w(px(240.0))
            .child(
                SegmentedControl::new("views", "comfortable")
                    .segment("compact", "Compact", None)
                    .segment("standard", "Standard", None)
                    .segment("comfortable", "Comfortable", None),
            )
    }
}

#[gpui::test]
fn narrow_segments_stack_inside_their_parent_at_maximum_font(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|_, _| NarrowSegments);
    cx.update(|window, _| {
        window.set_rem_size(px(16.0 * 53.0 / 17.0));
        window.refresh();
    });
    cx.simulate_resize(gpui::size(px(240.0), px(600.0)));
    cx.run_until_parked();
    let parent = cx.debug_bounds("narrow-segments").expect("parent");
    let first = cx.debug_bounds("segment compact").expect("first segment");
    let second = cx.debug_bounds("segment standard").expect("second segment");
    assert!(
        first.left() >= parent.left()
            && first.right() <= parent.right()
            && second.left() >= parent.left()
            && second.right() <= parent.right(),
        "the segments stay inside their parent: parent={parent:?}, first={first:?}, second={second:?}"
    );
    assert!(
        second.top() >= first.bottom(),
        "narrow segments stack instead of collapsing: first={first:?}, second={second:?}"
    );
}
