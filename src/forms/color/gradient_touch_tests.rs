#[path = "gradient_touch_axes_tests.rs"]
mod axes;
use std::{cell::Cell, rc::Rc};

use gpui::{
    Context, InteractiveElement, IntoElement, Modifiers, ParentElement, Pixels, Render,
    ScrollDelta, ScrollEvent, ScrollSource, StatefulInteractiveElement, Styled, TestAppContext,
    TouchPhase, VisualTestContext, Window, div, point, px, rgb,
};

use super::{GradientEditor, GradientStop};
use crate::theme::Theme;

struct GradientProbe {
    stops: Vec<GradientStop>,
}

struct DisabledGradientProbe {
    stops: Vec<GradientStop>,
    disabled: bool,
    changes: usize,
}

impl Render for DisabledGradientProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        div().w_full().child(
            GradientEditor::new("disabled-gradient", self.stops.clone())
                .disabled(self.disabled)
                .on_change(move |stops, _, cx| {
                    owner.update(cx, |view, cx| {
                        view.stops = stops.to_vec();
                        view.changes += 1;
                        cx.notify();
                    })
                }),
        )
    }
}

#[gpui::test]
fn disabling_gradient_clears_focus_and_blocks_bar_keys_and_touch(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init_for_tests(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (view, cx) = cx.add_window_view(|_, _| DisabledGradientProbe {
        stops: vec![
            GradientStop {
                at: 0.0,
                color: rgb(0xff0000).into(),
            },
            GradientStop {
                at: 1.0,
                color: rgb(0x0000ff).into(),
            },
        ],
        disabled: false,
        changes: 0,
    });
    cx.simulate_resize(gpui::size(px(390.), px(844.)));
    cx.run_until_parked();
    let bar = cx.debug_bounds("disabled-gradient-bar").unwrap();
    cx.simulate_click(bar.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.changes), 1);
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.focused(cx)).is_none());
    let before = view.read_with(cx, |view, _| view.stops.clone());
    cx.simulate_click(bar.center(), Modifiers::none());
    let remove = cx.debug_bounds("disabled-gradient-remove").unwrap();
    cx.simulate_click(remove.center(), Modifiers::none());
    let rail = cx.debug_bounds("disabled-gradient-rail").unwrap();
    scroll(cx, TouchPhase::Started, rail.center(), px(10.), px(0.));
    scroll(
        cx,
        TouchPhase::Moved,
        rail.center() + point(px(30.), px(0.)),
        px(30.),
        px(0.),
    );
    scroll(cx, TouchPhase::Ended, rail.center(), px(0.), px(0.));
    cx.simulate_keystrokes("right delete");
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(view.stops, before);
        assert_eq!(view.changes, 1);
    });
    assert!(cx.update(|window, cx| window.focused(cx)).is_none());
}

struct GradientAncestorProbe {
    stops: Vec<GradientStop>,
    taps: usize,
}

struct GradientScrollProbe {
    stops: Vec<GradientStop>,
    wheels: Rc<Cell<usize>>,
    scroll: gpui::ScrollHandle,
}

impl Render for GradientAncestorProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let taps = view.clone();
        div()
            .id("gradient-ancestor")
            .size_full()
            .on_click(move |_, _, cx| {
                taps.update(cx, |view, cx| {
                    view.taps += 1;
                    cx.notify();
                });
            })
            .child(
                GradientEditor::new("gradient-touch", self.stops.clone()).on_change(
                    move |stops, _, cx| {
                        view.update(cx, |view, cx| {
                            view.stops = stops.to_vec();
                            cx.notify();
                        });
                    },
                ),
            )
    }
}

impl Render for GradientProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div().size_full().child(
            GradientEditor::new("gradient-touch", self.stops.clone()).on_change(
                move |stops, _, cx| {
                    view.update(cx, |view, cx| {
                        view.stops = stops.to_vec();
                        cx.notify();
                    });
                },
            ),
        )
    }
}

impl Render for GradientScrollProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let wheels = self.wheels.clone();
        div()
            .id("gradient-scroll-parent")
            .w(px(320.))
            .h(px(160.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_scroll(move |event, _, _| {
                if let ScrollDelta::Pixels(delta) = event.delta
                    && (delta.x != Pixels::ZERO || delta.y != Pixels::ZERO)
                {
                    wheels.set(wheels.get() + 1);
                }
            })
            .child(
                GradientEditor::new("gradient-touch", self.stops.clone()).on_change(
                    move |stops, _, cx| {
                        view.update(cx, |view, cx| {
                            view.stops = stops.to_vec();
                            cx.notify();
                        });
                    },
                ),
            )
            .child(div().h(px(1000.)))
    }
}

fn scroll(
    cx: &mut VisualTestContext,
    phase: TouchPhase,
    position: gpui::Point<gpui::Pixels>,
    x: Pixels,
    y: Pixels,
) {
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(x, y)),
        modifiers: Modifiers::none(),
        touch_phase: phase,
        source: ScrollSource::Touch,
    });
}

fn places(stops: &[GradientStop]) -> Vec<f32> {
    stops.iter().map(|stop| stop.at).collect()
}

fn place(stops: &[GradientStop], color: u32) -> f32 {
    let color: gpui::Hsla = rgb(color).into();
    stops
        .iter()
        .find(|stop| stop.color == color)
        .expect("gradient stop")
        .at
}

#[gpui::test]
fn gradient_stop_touch_drag_accumulates_moves_and_cancel_restores(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let stop = |at, color| GradientStop {
        at,
        color: rgb(color).into(),
    };
    let (view, cx) = cx.add_window_view(|_, _| GradientProbe {
        stops: vec![stop(0.0, 0xff0000), stop(1.0, 0x0000ff)],
    });
    cx.simulate_resize(gpui::size(px(390.), px(844.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    let bar = cx.debug_bounds("gradient-touch-bar").expect("gradient bar");
    cx.simulate_click(
        point(bar.left() + bar.size.width * 0.8, bar.center().y),
        Modifiers::none(),
    );
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.stops.len()), 3);

    // Mirror the emulator's horizontal drag (x=420..600 at y=815) on the 390px viewport.
    let rail = cx
        .debug_bounds("gradient-touch-rail")
        .expect("gradient rail");
    let at = |t: f32| point(rail.left() + rail.size.width * t, rail.center().y);
    let start = at(0.8);
    let end = at(0.65);
    let step = (end.x - start.x) / 5.;
    scroll(
        cx,
        TouchPhase::Started,
        point(start.x + step, start.y),
        step,
        Pixels::ZERO,
    );
    for moved in 1..=3 {
        scroll(
            cx,
            TouchPhase::Moved,
            point(start.x + step * moved as f32, start.y),
            step,
            Pixels::ZERO,
        );
    }
    scroll(cx, TouchPhase::Ended, end, step, Pixels::ZERO);
    cx.run_until_parked();
    let moved = view.read_with(cx, |view, _| view.stops.clone());
    assert!(
        (places(&moved)[1] - 0.65).abs() < 0.01,
        "touch drag left the stop at {moved:?}"
    );

    let start = at(0.65);
    let cancelled = at(0.3);
    let step = (cancelled.x - start.x) / 3.;
    scroll(
        cx,
        TouchPhase::Started,
        point(start.x + step, start.y),
        step,
        Pixels::ZERO,
    );
    for moved in 1..=2 {
        scroll(
            cx,
            TouchPhase::Moved,
            point(start.x + step * moved as f32, start.y),
            step,
            Pixels::ZERO,
        );
    }
    cx.run_until_parked();
    scroll(
        cx,
        TouchPhase::Cancelled,
        cancelled,
        Pixels::ZERO,
        Pixels::ZERO,
    );
    scroll(
        cx,
        TouchPhase::Moved,
        start,
        -rail.size.width * 0.2,
        Pixels::ZERO,
    );
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.stops.clone()),
        moved,
        "a cancelled drag must restore its origin and ignore later moves"
    );

    cx.simulate_click(
        point(bar.left() + bar.size.width * 0.9, bar.center().y),
        Modifiers::none(),
    );
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.stops.len()),
        4,
        "tapping the bar must still add a stop"
    );
}

#[path = "gradient_touch_extra_tests.rs"]
mod extra;
