use std::rc::Rc;

use gpui::{
    Context, IntoElement, KeyUpEvent, Keystroke, Modifiers, ParentElement, Render, Styled,
    TestAppContext, Window, div, point, px,
};
use jiff::civil::{Date, DateTime, Time, date, time};
use serde_json::Value;

use super::setup;
use crate::forms::{Calendar, DatePicker, DateRangePicker, DateTimePicker, TimePicker};

const TODAY: Date = date(2026, 9, 25);

struct Day {
    value: Option<Date>,
    disabled: bool,
}

impl Render for Day {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div().size_full().child(
            DatePicker::new("day", self.value)
                .today(TODAY)
                .disabled(self.disabled)
                .on_change(move |picked, _, cx| {
                    view.update(cx, |view, cx| {
                        view.value = Some(picked);
                        cx.notify();
                    })
                }),
        )
    }
}

#[gpui::test]
fn a_date_picker_opens_and_picks_from_the_keyboard(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Day {
        value: Some(date(2026, 9, 10)),
        disabled: false,
    });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter right enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        Some(date(2026, 9, 11))
    );
}

#[gpui::test]
fn date_picker_disabled_accessibility_marks_the_final_combo_box_then_reenables(
    cx: &mut TestAppContext,
) {
    fn combo(cx: &mut gpui::VisualTestContext) -> Value {
        let tree: Value = serde_json::from_str(&cx.update(|window, _| {
            window
                .debug_a11y_tree_json()
                .expect("date picker accessibility tree")
        }))
        .expect("valid accessibility JSON");
        tree["nodes"]
            .as_object()
            .expect("accessibility nodes")
            .values()
            .find(|node| node["aria"]["role"] == "ComboBox")
            .expect("date picker ComboBox")
            .clone()
    }

    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Day {
        value: Some(date(2026, 9, 10)),
        disabled: false,
    });
    cx.run_until_parked();
    assert!(
        combo(cx)["aria"]["on_action"]
            .as_array()
            .is_some_and(|actions| actions
                .iter()
                .any(|action| action == "Click" || action == "Focus"))
    );

    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    let disabled = combo(cx);
    assert!(
        !disabled["aria"]["on_action"]
            .as_array()
            .is_some_and(|actions| actions
                .iter()
                .any(|action| action == "Click" || action == "Focus"))
    );

    view.update(cx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    cx.run_until_parked();
    let enabled = combo(cx);
    assert!(
        enabled["aria"]["on_action"]
            .as_array()
            .is_some_and(|actions| actions
                .iter()
                .any(|action| action == "Click" || action == "Focus"))
    );
    assert!(
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.focused(cx).is_some()
        }),
        "reenabled date picker takes keyboard focus"
    );
}

struct Span {
    value: Option<(Date, Date)>,
}

impl Render for Span {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div().size_full().child(
            DateRangePicker::new("span", self.value)
                .today(TODAY)
                .on_change(move |picked, _, cx| {
                    view.update(cx, |view, cx| {
                        view.value = Some(picked);
                        cx.notify();
                    })
                }),
        )
    }
}

#[gpui::test]
fn a_range_picker_takes_two_picks_in_either_order(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Span { value: None });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter enter left left enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        Some((date(2026, 9, 23), TODAY))
    );
}

struct Clock {
    value: Option<Time>,
}

impl Render for Clock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div()
            .size_full()
            .child(
                TimePicker::new("clock", self.value)
                    .step(15)
                    .on_change(move |picked, _, cx| {
                        view.update(cx, |view, cx| {
                            view.value = Some(picked);
                            cx.notify();
                        })
                    }),
            )
    }
}

#[gpui::test]
fn a_time_picker_steps_with_the_arrows(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Clock {
        value: Some(time(9, 30, 0, 0)),
    });
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter down down");
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        Some(time(10, 0, 0, 0))
    );
}

#[gpui::test]
fn time_picker_rows_fit_touch_and_desktop_and_keep_the_selected_hour_visible(
    cx: &mut TestAppContext,
) {
    setup(cx);
    for touch in [false, true] {
        cx.update(|cx| crate::theme::Theme::update(cx, |theme| theme.touch_mode = touch));
        let (view, cx) = cx.add_window_view(|_, _| Clock {
            value: Some(time(9, 30, 0, 0)),
        });
        cx.simulate_resize(gpui::size(px(390.), px(844.)));
        cx.update(|window, cx| window.focus_next(cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let hour = cx.debug_bounds("time-hour-9").expect("selected hour");
        let minute = cx.debug_bounds("time-minute-45").expect("minute choice");
        let expected = if touch { px(48.) } else { px(24.) };
        assert_eq!(hour.size.height, expected);
        assert_eq!(minute.size.height, expected);
        if touch {
            assert!(hour.size.width >= px(48.));
            assert!(minute.size.width >= px(48.));
        }
        let hours = cx.debug_bounds("time-column-hours").expect("hour column");
        assert!(hour.top() >= hours.top() && hour.bottom() <= hours.bottom());
        cx.simulate_click(minute.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |view, _| view.value),
            Some(time(9, 45, 0, 0))
        );
    }
}

struct Moment {
    value: Option<DateTime>,
}

impl Render for Moment {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div().p_4().child(
            DateTimePicker::new("moment", self.value)
                .today(TODAY)
                .step(15)
                .on_change(move |picked, _, cx| {
                    view.update(cx, |view, cx| {
                        view.value = Some(picked);
                        cx.notify();
                    })
                }),
        )
    }
}

#[gpui::test]
fn date_time_popup_keeps_time_columns_inside_narrow_windows(cx: &mut TestAppContext) {
    setup(cx);
    for touch in [true, false] {
        cx.update(|cx| crate::theme::Theme::update(cx, |theme| theme.touch_mode = touch));
        for (width, height) in [(320., 600.), (390., 844.)] {
            let (_, cx) = cx.add_window_view(|_, _| Moment {
                value: Some(date(2026, 9, 10).to_datetime(time(9, 30, 0, 0))),
            });
            cx.simulate_resize(gpui::size(px(width), px(height)));
            cx.update(|window, cx| window.focus_next(cx));
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
            let popup = cx.debug_bounds("date-time-popup").expect("popup opened");
            let last_day = cx.debug_bounds("calendar-day-2026-10-11").unwrap();
            let hours = cx.debug_bounds("time-column-hours").expect("hour column");
            assert!(
                popup.left() >= px(0.) && popup.right() <= px(width),
                "{touch} {width}x{height}: popup {popup:?} crosses the viewport horizontally"
            );
            assert!(
                popup.top() >= px(0.) && popup.bottom() <= px(height),
                "{touch} {width}x{height}: popup {popup:?} crosses the viewport vertically"
            );
            assert!(
                hours.top() >= last_day.bottom(),
                "{touch} {width}x{height}: time columns {hours:?} did not stack under {last_day:?}"
            );
            for column in ["time-column-hours", "time-column-minutes"] {
                let bounds = cx.debug_bounds(column).expect("time column");
                assert!(
                    bounds.left() >= popup.left() && bounds.right() <= popup.right(),
                    "{touch} {width}x{height}: {column} {bounds:?} outside {popup:?}"
                );
            }
        }
    }
}

struct LimitedClock {
    value: Option<Time>,
    min: Option<Time>,
    max: Option<Time>,
    changes: usize,
}

impl Render for LimitedClock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        div().size_full().child(
            TimePicker::new("limited-clock", self.value)
                .step(15)
                .range(self.min, self.max)
                .on_change(move |value, _, cx| {
                    owner.update(cx, |view, cx| {
                        view.value = Some(value);
                        view.changes += 1;
                        cx.notify();
                    })
                }),
        )
    }
}

#[path = "dates_bounds.rs"]
mod bounds;
