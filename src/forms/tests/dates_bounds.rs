use super::*;

#[gpui::test]
fn bounded_time_picker_uses_minute_base_and_disables_unavailable_rows(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| crate::theme::Theme::update(cx, |theme| theme.touch_mode = true));
    let (view, cx) = cx.add_window_view(|_, _| LimitedClock {
        value: Some(time(9, 5, 0, 0)),
        min: Some(time(9, 5, 0, 0)),
        max: Some(time(10, 20, 0, 0)),
        changes: 0,
    });
    cx.simulate_resize(gpui::size(px(390.), px(844.)));
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let hour = cx.debug_bounds("time-hour-10").unwrap();
    cx.simulate_click(hour.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        Some(time(10, 5, 0, 0))
    );
    let invalid = cx.debug_bounds("time-minute-35").unwrap();
    cx.simulate_click(invalid.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.changes), 1);
    let valid = cx.debug_bounds("time-minute-20").unwrap();
    cx.simulate_click(valid.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        Some(time(10, 20, 0, 0))
    );
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.changes), 2);
}

#[gpui::test]
fn overnight_time_picker_steps_across_midnight_but_stops_at_its_limit(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| LimitedClock {
        value: Some(time(23, 45, 0, 0)),
        min: Some(time(23, 0, 0, 0)),
        max: Some(time(0, 0, 0, 0)),
        changes: 0,
    });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter down");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        Some(time(0, 0, 0, 0))
    );
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.changes), 1);
}

#[gpui::test]
fn one_sided_time_bounds_wrap_toward_the_limit_but_not_past_it(cx: &mut TestAppContext) {
    setup(cx);
    for (start, min, max, toward, past, expected) in [
        (
            time(0, 0, 0, 0),
            None,
            Some(time(23, 45, 0, 0)),
            "up",
            "down",
            time(23, 45, 0, 0),
        ),
        (
            time(23, 45, 0, 0),
            Some(time(0, 0, 0, 0)),
            None,
            "down",
            "up",
            time(0, 0, 0, 0),
        ),
    ] {
        let (view, cx) = cx.add_window_view(|_, _| LimitedClock {
            value: Some(start),
            min,
            max,
            changes: 0,
        });
        cx.update(|window, cx| window.focus_next(cx));
        cx.simulate_keystrokes("enter");
        cx.simulate_keystrokes(toward);
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(expected));
        cx.simulate_keystrokes(past);
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |view, _| view.changes), 1);
    }
}

#[gpui::test]
fn time_picker_uses_initial_value_as_step_base_without_a_minimum(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| LimitedClock {
        value: Some(time(12, 31, 0, 0)),
        min: None,
        max: None,
        changes: 0,
    });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter down");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        Some(time(12, 46, 0, 0))
    );
    assert!(cx.debug_bounds("time-minute-31").is_some());
    assert!(cx.debug_bounds("time-minute-46").is_some());
}

struct Bounded {
    picked: Option<Date>,
    max: Option<Date>,
}

impl Render for Bounded {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let calendar = Calendar::new("bounded").selected(TODAY).today(TODAY);
        let calendar = match self.max {
            Some(max) => calendar.max(max),
            None => calendar,
        };
        calendar.on_pick(move |picked, _, cx| {
            view.update(cx, |view, cx| {
                view.picked = Some(picked);
                cx.notify();
            })
        })
    }
}

#[gpui::test]
fn a_calendar_refuses_days_past_its_max(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Bounded {
        picked: None,
        max: Some(TODAY),
    });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("right enter");
    assert_eq!(view.read_with(cx, |view, _| view.picked), None);
    cx.simulate_keystrokes("left enter");
    assert_eq!(view.read_with(cx, |view, _| view.picked), Some(TODAY));
}

#[gpui::test]
fn a_picker_disabled_while_open_stops_picking(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Day {
        value: Some(date(2026, 9, 10)),
        disabled: false,
    });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter");
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    cx.simulate_keystrokes("right enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        Some(date(2026, 9, 10))
    );
}

#[gpui::test]
fn the_month_buttons_carry_the_cursor(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Bounded {
        picked: None,
        max: None,
    });
    cx.update(|window, cx| {
        window.focus_next(cx);
        window.focus_next(cx);
        window.focus_next(cx);
    });
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
    cx.update(|window, cx| {
        window.focus_prev(cx);
        window.focus_prev(cx);
    });
    cx.simulate_keystrokes("enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.picked),
        Some(date(2026, 10, 25))
    );
}

/// A calendar that records every preview it reports.
struct Watched {
    seen: Vec<Option<Date>>,
}

impl Render for Watched {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        Calendar::new("watched")
            .selected(TODAY)
            .today(TODAY)
            .on_hover(Rc::new(move |date, _, cx| {
                view.update(cx, |view, cx| {
                    view.seen.push(date);
                    cx.notify();
                })
            }))
    }
}

#[gpui::test]
fn keys_keep_the_preview_under_a_resting_pointer(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Watched { seen: Vec::new() });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_mouse_move(point(px(120.0), px(200.0)), None, Modifiers::none());
    let pointed = view.read_with(cx, |view, _| view.seen.last().copied().flatten());
    assert!(pointed.is_some(), "the pointer rests on a day");
    cx.simulate_keystrokes("pagedown");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.seen.last().copied().flatten()),
        Some(date(2026, 10, 25)),
        "the keyboard's day stays the preview"
    );
}

#[gpui::test]
fn leaving_the_grid_after_a_key_clears_the_preview(cx: &mut TestAppContext) {
    setup(cx);
    for key in ["right", "a", "pagedown"] {
        let (view, cx) = cx.add_window_view(|_, _| Watched { seen: Vec::new() });
        cx.update(|window, cx| window.focus_next(cx));
        cx.simulate_mouse_move(point(px(120.0), px(200.0)), None, Modifiers::none());
        cx.simulate_keystrokes(key);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.simulate_mouse_move(point(px(700.0), px(480.0)), None, Modifiers::none());
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |view, _| view.seen.last().copied().flatten()),
            None,
            "after {key}, leaving the grid clears its preview"
        );
    }
}
