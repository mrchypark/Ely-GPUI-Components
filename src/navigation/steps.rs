use std::rc::Rc;

use gpui::{
    Animation, AnimationExt, AnyElement, App, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    Window, div, prelude::*, relative,
};

use crate::{
    buttons::{Button, ButtonVariant},
    forms::{Choice, Run},
    motion,
    primitives::{FocusRing, Icon, IconName, tab_stop},
    theme::{ActiveTheme, ControlSize, IconSize, TextSize},
};

type OnStep = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Numbered steps joined by lines. Finished steps carry a check and can be revisited.
#[derive(IntoElement)]
pub struct Steps {
    id: ElementId,
    steps: Vec<Choice>,
    current: usize,
    completed: Vec<bool>,
    markers: Vec<Option<gpui::SharedString>>,
    debug_prefix: Option<SharedString>,
    vertical: bool,
    disabled: bool,
    on_select: Option<OnStep>,
}

impl Steps {
    /// Each step's label is its title, its note a line of detail.
    pub fn new(
        id: impl Into<ElementId>,
        steps: impl IntoIterator<Item = Choice>,
        current: usize,
    ) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().collect(),
            current,
            completed: Vec::new(),
            markers: Vec::new(),
            debug_prefix: None,
            vertical: false,
            disabled: false,
            on_select: None,
        }
    }

    /// Marks completed stages independently of the selected stage.
    pub fn completed(mut self, completed: impl IntoIterator<Item = bool>) -> Self {
        self.completed = completed.into_iter().collect();
        self
    }

    /// Uses source-provided stage numbers or ordinals instead of generated numbers.
    pub fn markers(mut self, markers: impl IntoIterator<Item = Option<SharedString>>) -> Self {
        self.markers = markers.into_iter().collect();
        self
    }

    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Names stage hit areas for the host's rendered interaction checks.
    pub fn debug_prefix(mut self, prefix: impl Into<SharedString>) -> Self {
        self.debug_prefix = Some(prefix.into());
        self
    }

    /// Runs when a finished step is clicked.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Steps {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let turn = motion::changes((id.clone(), "current"), self.current, window, cx);
        let (current, vertical, count) = (self.current, self.vertical, self.steps.len());
        let valid = current < count;
        if !valid {
            log::error!("steps {id:?}: step {current} of {count}; none marked");
        }
        let duration = motion::duration(motion::SLOW, cx);
        let theme = cx.theme();
        let colors = &theme.colors;
        let mark = theme.control_height(ControlSize::Sm);
        let line = |ix: usize| {
            let filled = valid && ix < current;
            let fill = div().bg(colors.accent).map(|fill| {
                if vertical {
                    fill.w_full()
                } else {
                    fill.h_full()
                }
            });
            let fill = if filled && ix + 1 == current && turn > 0 {
                fill.with_animation(
                    (id.clone(), format!("fill-{turn}")),
                    Animation::new(duration).with_easing(motion::ease_out_cubic),
                    move |fill, t| {
                        if vertical {
                            fill.h(relative(t))
                        } else {
                            fill.w(relative(t))
                        }
                    },
                )
                .into_any_element()
            } else {
                let size = relative(if filled { 1.0 } else { 0.0 });
                (if vertical { fill.h(size) } else { fill.w(size) }).into_any_element()
            };
            div()
                .flex_1()
                .bg(colors.border)
                .map(|track| if vertical { track.w_px() } else { track.h_px() })
                .child(fill)
        };
        let completed = self.completed;
        let markers = self.markers;
        let debug_prefix = self.debug_prefix;
        let disabled = self.disabled;
        let steps = self.steps.into_iter().enumerate().map(|(ix, step)| {
            let done = completed.get(ix).copied().unwrap_or(false) || (valid && ix < current);
            let now = valid && ix == current;
            let circle = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(mark)
                .rounded_full()
                .text_size(theme.text_size(TextSize::Xs))
                .font_weight(FontWeight::SEMIBOLD)
                .map(|circle| {
                    if done {
                        circle.bg(colors.accent).child(
                            Icon::new(IconName::Check)
                                .size(IconSize::Xs)
                                .color(colors.on_accent),
                        )
                    } else if now {
                        circle
                            .border_2()
                            .border_color(colors.accent)
                            .text_color(colors.fg)
                            .child(
                                markers
                                    .get(ix)
                                    .and_then(Option::as_ref)
                                    .cloned()
                                    .unwrap_or_else(|| (ix + 1).to_string().into()),
                            )
                    } else {
                        circle
                            .border_1()
                            .border_color(colors.border_strong)
                            .text_color(colors.fg_subtle)
                            .child(
                                markers
                                    .get(ix)
                                    .and_then(Option::as_ref)
                                    .cloned()
                                    .unwrap_or_else(|| (ix + 1).to_string().into()),
                            )
                    }
                });
            let words = div()
                .flex()
                .flex_col()
                .gap_0p5()
                .text_size(theme.text_size(TextSize::Sm))
                .text_color(if done || now {
                    colors.fg
                } else {
                    colors.fg_muted
                })
                .when(now, |words| words.font_weight(FontWeight::MEDIUM))
                .child(step.label)
                .when_some(step.note, |words, note| {
                    words.child(
                        div()
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(colors.fg_subtle)
                            .font_weight(FontWeight::NORMAL)
                            .child(note),
                    )
                });
            let select = self
                .on_select
                .clone()
                .filter(|_| !disabled && !step.disabled);
            let head = div()
                .id((id.clone(), format!("step-{ix}")))
                .debug_selector({
                    let prefix = debug_prefix
                        .clone()
                        .unwrap_or_else(|| id.to_string().into());
                    move || format!("steps-step-{prefix}-{ix}")
                })
                .flex()
                .items_center()
                .gap_2()
                .rounded_full()
                .border_1()
                .border_color(gpui::transparent_black())
                .when(select.is_some(), |head| theme.touch_target(head))
                .when_some(select, |head, select| {
                    head.cursor_pointer().tab_index(0).focus_ring(cx).on_click(
                        move |_, window, cx| {
                            log::info!("steps: back to {ix}");
                            select(ix, window, cx)
                        },
                    )
                });
            let after = (ix + 1 < count).then(|| line(ix));
            if vertical {
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(head.child(circle))
                            .children(after),
                    )
                    .child(div().pb_5().child(words))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap_3()
                    .when(ix + 1 == count, |step| step.flex_grow_0().flex_shrink_0())
                    .child(head.child(circle).child(words))
                    .children(after)
                    .into_any_element()
            }
        });
        div()
            .debug_selector(|| "steps-root".into())
            .id(self.id)
            .flex()
            .when(vertical, |steps| steps.flex_col())
            .children(steps)
    }
}

/// Steps, the current step's content, then Back and Next. Next becomes Finish on the last step, keeping its focus; focus moves to it when Back reaches the first step or a finished step is picked.
#[path = "wizard.rs"]
mod wizard;
pub use wizard::Wizard;
