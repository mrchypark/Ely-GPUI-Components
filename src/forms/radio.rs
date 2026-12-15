use std::rc::Rc;

use gpui::{
    Animation, AnimationExt, AnyElement, App, ElementId, FocusHandle, InteractiveElement,
    IntoElement, MouseButton, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::*,
};

use super::{
    A11yDisabled, Choice,
    options::{OnValue, Run, step},
};
use crate::{
    i18n, motion,
    primitives::tab_stop,
    theme::{ActiveTheme, TextSize},
};

/// The circle alone, shared by radios and cards. `changes` replays its motion.
pub(crate) fn radio_mark(
    on: bool,
    focused: bool,
    disabled: bool,
    changes: usize,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let border = if focused {
        colors.focus
    } else if on {
        colors.accent
    } else {
        colors.border_strong
    };
    let (dot, accent) = (theme.radio_dot(), colors.accent);
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(theme.check_size())
        .rounded_full()
        .border_1()
        .border_color(border)
        .bg(colors.surface)
        .when(disabled, |mark| mark.opacity(0.5))
        .when(on, |mark| {
            let fill = div().size(dot).rounded_full().bg(accent);
            if changes == 0 {
                return mark.child(fill);
            }
            mark.child(fill.with_animation(
                ("radio-dot", changes),
                Animation::new(motion::duration(motion::BASE, cx)),
                move |fill, t| fill.size(dot * motion::spring(t)),
            ))
        })
        .into_any_element()
}

/// One choice of several, with an optional label beside it.
#[derive(IntoElement)]
pub struct Radio {
    id: ElementId,
    on: bool,
    label: Option<SharedString>,
    disabled: bool,
    focus: Option<FocusHandle>,
    on_select: Option<Run>,
}

impl Radio {
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            label: None,
            disabled: false,
            focus: None,
            on_select: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs when chosen while off.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Focus owned by a group that moves it with the arrows.
    fn focus(mut self, handle: FocusHandle) -> Self {
        self.focus = Some(handle);
        self
    }
}

impl RenderOnce for Radio {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = match self.focus {
            Some(handle) => handle,
            None => tab_stop(
                (self.id.clone(), "focus").into(),
                !self.disabled,
                window,
                cx,
            ),
        };
        if self.disabled && focus.is_focused(window) {
            window.blur(cx);
        }
        let changes = motion::changes((self.id.clone(), "changes"), self.on, window, cx);
        let focused = focus.is_focused(window);
        let (on, on_select) = (self.on, self.on_select);
        let theme = cx.theme();
        let fg = if self.disabled {
            theme.colors.fg_disabled
        } else {
            theme.colors.fg
        };
        let debug_id = format!("radio-choice-{:?}", self.id);
        div()
            .id(self.id)
            .debug_selector(move || debug_id)
            .role(Role::RadioButton)
            .map(|row| theme.touch_target(row))
            .aria_toggled(on.into())
            .when_some(self.label.clone(), |row, label| row.aria_label(label))
            .when(self.disabled, |row| {
                row.aria_description(i18n::text(cx, "state.unavailable", &[]))
            })
            .when(!self.disabled, |row| row.track_focus(&focus))
            .flex()
            .items_center()
            .gap_2()
            .text_size(theme.text_size(TextSize::Base))
            .text_color(fg)
            .when(!self.disabled, |row| {
                row.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(move |_, window, cx| {
                        if let (false, Some(on_select)) = (on, &on_select) {
                            on_select(window, cx);
                        }
                    })
            })
            .child(radio_mark(self.on, focused, self.disabled, changes, cx))
            .children(self.label.map(|label| {
                div()
                    .debug_selector(|| "radio-label".into())
                    .flex_1()
                    .min_w_0()
                    .child(label)
            }))
            .map(|row| {
                if self.disabled {
                    A11yDisabled::new(row).into_any_element()
                } else {
                    row.into_any_element()
                }
            })
    }
}

/// Radios for a list of choices. One Tab stop; the arrows move the choice.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    choices: Vec<Choice>,
    selected: Option<SharedString>,
    horizontal: bool,
    disabled: bool,
    on_change: Option<OnValue>,
}

impl RadioGroup {
    pub fn new(id: impl Into<ElementId>, choices: impl IntoIterator<Item = Choice>) -> Self {
        Self {
            id: id.into(),
            choices: choices.into_iter().collect(),
            selected: None,
            horizontal: false,
            disabled: false,
            on_change: None,
        }
    }

    pub fn selected(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    /// Lays the radios in a row.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.choices.len();
        assert!(count > 0, "radio group {:?} has no choices", self.id);
        let disabled = self.disabled;
        let handles = window.use_keyed_state((self.id.clone(), "focus"), cx, |_, _| Vec::new());
        if handles.read(cx).len() != count {
            handles.update(cx, |handles: &mut Vec<FocusHandle>, cx| {
                handles.resize_with(count, || cx.focus_handle());
            });
        }
        let choices = Rc::new(self.choices);
        let chosen = self
            .selected
            .as_ref()
            .and_then(|value| choices.iter().position(|choice| choice.value == *value));
        let stop = match chosen {
            Some(ix) if !disabled && !choices[ix].disabled => ix,
            _ => step(&choices, count - 1, 1),
        };
        let handles: Vec<FocusHandle> = handles
            .read(cx)
            .iter()
            .enumerate()
            .map(|(ix, handle)| {
                handle
                    .clone()
                    .tab_stop(ix == stop && !disabled && !choices[ix].disabled)
            })
            .collect();
        let pick: OnValue = {
            let (id, on_change) = (self.id.clone(), self.on_change);
            Rc::new(move |value, window, cx| {
                log::info!("radio group {id:?}: {value}");
                if let Some(on_change) = &on_change {
                    on_change(value, window, cx);
                }
            })
        };
        let radios: Vec<_> = choices
            .iter()
            .enumerate()
            .map(|(ix, choice)| {
                let (pick, value) = (pick.clone(), choice.value.clone());
                Radio::new(("radio", ix), chosen == Some(ix))
                    .label(choice.label.clone())
                    .disabled(disabled || choice.disabled)
                    .focus(handles[ix].clone())
                    .on_select(move |window, cx| pick(&value, window, cx))
            })
            .collect();
        div()
            .id(self.id)
            .role(Role::RadioGroup)
            .flex()
            .when(self.horizontal, |group| group.flex_row().gap_4())
            .when(self.horizontal && cx.theme().touch_mode, |group| {
                group.flex_wrap()
            })
            .when(!self.horizontal, |group| group.flex_col().gap_2())
            .when(cx.theme().touch_mode, |group| {
                let gap = window.rem_size() * if self.horizontal { 1.0 } else { 0.5 };
                group.gap(gap.max(cx.theme().touch_spacing()))
            })
            .on_key_down(move |event, window, cx| {
                let by = match event.keystroke.key.as_str() {
                    "up" | "left" => -1,
                    "down" | "right" => 1,
                    _ => return,
                };
                let Some(at) = handles.iter().position(|handle| handle.is_focused(window)) else {
                    return;
                };
                cx.stop_propagation();
                let next = step(&choices, at, by);
                window.focus(&handles[next], cx);
                pick(&choices[next].value, window, cx);
            })
            .children(radios)
    }
}

#[cfg(test)]
#[cfg(feature = "test-support")]
mod mobile_tests {
    use super::{Choice, RadioGroup};
    use crate::theme::Theme;
    use gpui::{
        Context, InteractiveElement, IntoElement, Modifiers, ParentElement, Pixels, Render, Styled,
        TestAppContext, Window, div, px, size,
    };

    struct Host {
        selected: Option<String>,
        width: Pixels,
        labels: &'static [&'static str],
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let host = cx.entity();
            let choices = self
                .labels
                .iter()
                .enumerate()
                .map(|(ix, label)| Choice::new(format!("{ix}"), *label));
            let mut group = RadioGroup::new("mobile-radios", choices)
                .horizontal()
                .on_change(move |value, _, cx| {
                    host.update(cx, |host, cx| {
                        host.selected = Some(value.to_string());
                        cx.notify();
                    });
                });
            if let Some(value) = &self.selected {
                group = group.selected(value.clone());
            }
            div()
                .w(self.width)
                .debug_selector(|| "radio-wrap-host".into())
                .child(group)
        }
    }

    #[gpui::test]
    fn horizontal_touch_radios_wrap_and_remain_selectable(cx: &mut TestAppContext) {
        cx.update(|cx| {
            Theme::init(cx);
            Theme::update(cx, |theme| {
                theme.touch_mode = true;
                theme.reduced_motion = true;
            });
        });
        let (view, cx) = cx.add_window_view(|window, _| {
            window.set_rem_size(px(8.));
            Host {
                selected: None,
                width: px(320.),
                labels: &["0", "1", "2", "3", "4", "5", "6", "7"],
            }
        });
        cx.simulate_resize(size(px(320.), px(640.)));
        cx.run_until_parked();
        let bounds = cx.debug_bounds("radio-wrap-host").unwrap();
        let mut choices = Vec::new();
        for ix in 0usize..8 {
            let selector = format!("radio-choice-{:?}", gpui::ElementId::from(("radio", ix)));
            let choice = cx
                .debug_bounds(Box::leak(selector.into_boxed_str()))
                .expect("radio bounds");
            assert_eq!(choice.size.width, px(48.), "choice {ix} target width");
            assert_eq!(choice.size.height, px(48.), "choice {ix} target height");
            assert!(
                choice.left() >= bounds.left() && choice.right() <= bounds.right(),
                "choice {ix} is outside {bounds:?}: {choice:?}"
            );
            choices.push(choice);
        }
        assert!(
            choices[7].top() > choices[0].top(),
            "touch choices must wrap: {choices:?}"
        );
        cx.simulate_click(choices[7].center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |host, _| host.selected.clone()),
            Some("7".to_string())
        );
        cx.update(|_, cx| Theme::update(cx, |theme| theme.touch_mode = false));
        cx.run_until_parked();
        let first = format!(
            "radio-choice-{:?}",
            gpui::ElementId::from(("radio", 0usize))
        );
        let last = format!(
            "radio-choice-{:?}",
            gpui::ElementId::from(("radio", 7usize))
        );
        let first = cx.debug_bounds(Box::leak(first.into_boxed_str())).unwrap();
        let last = cx.debug_bounds(Box::leak(last.into_boxed_str())).unwrap();
        assert_eq!(first.top(), last.top(), "desktop stays on one row");
    }

    #[gpui::test]
    fn long_touch_labels_wrap_inside_a_narrow_host(cx: &mut TestAppContext) {
        cx.update(|cx| {
            Theme::init(cx);
            Theme::update(cx, |theme| {
                theme.touch_mode = true;
                theme.reduced_motion = true;
            });
        });
        let (view, cx) = cx.add_window_view(|window, _| {
            window.set_rem_size(px(8.));
            Host {
                selected: None,
                width: px(144.),
                labels: &[
                    "Send a weekly digest with product updates and account activity",
                    "Email only for urgent account and billing alerts",
                ],
            }
        });
        cx.simulate_resize(size(px(144.), px(640.)));
        cx.run_until_parked();

        let host = cx.debug_bounds("radio-wrap-host").unwrap();
        let first_selector = format!(
            "radio-choice-{:?}",
            gpui::ElementId::from(("radio", 0usize))
        );
        let second_selector = format!(
            "radio-choice-{:?}",
            gpui::ElementId::from(("radio", 1usize))
        );
        let first = cx
            .debug_bounds(Box::leak(first_selector.into_boxed_str()))
            .expect("first long radio bounds");
        let second = cx
            .debug_bounds(Box::leak(second_selector.into_boxed_str()))
            .expect("second long radio bounds");
        let first_label = cx.debug_bounds("radio-label").expect("long label bounds");
        assert!(
            first_label.left() >= host.left() && first_label.right() <= host.right(),
            "the long label is outside {host:?}: {first_label:?}"
        );
        for (ix, choice) in [first, second].into_iter().enumerate() {
            assert!(
                choice.left() >= host.left() && choice.right() <= host.right(),
                "long choice {ix} is outside {host:?}: {choice:?}"
            );
            assert!(
                choice.size.width >= px(48.) && choice.size.height >= px(48.),
                "long choice {ix} lost its touch target: {choice:?}"
            );
        }
        assert!(
            first.bottom() <= second.top(),
            "long labels must wrap the horizontal group: {first:?} {second:?}"
        );

        cx.simulate_click(second.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |host, _| host.selected.clone()),
            Some("1".to_string())
        );
    }
}
