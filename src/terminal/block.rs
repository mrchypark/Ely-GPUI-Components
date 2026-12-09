use std::{rc::Rc, time::Duration};

use gpui::{
    App, ClipboardItem, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*,
};

use super::ansi::{AnsiText, printed};
use crate::{
    buttons::{ButtonVariant, IconButton},
    forms::A11yDisabled,
    motion::Spinner,
    primitives::{Disclosure, Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize, Radius, TextSize},
    typography::{DurationStyle, format},
};

/// Where a command stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandState {
    Running,
    Done { code: i32, took: Duration },
}

type Run = Rc<dyn Fn(&mut Window, &mut App)>;
type OnFold = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// One command and what it printed, as a block: where it ran, how it ended and how long it took. Its output folds away; the command and output copy, and it runs again.
#[derive(IntoElement)]
pub struct CommandBlock {
    id: ElementId,
    cwd: SharedString,
    command: SharedString,
    output: SharedString,
    state: CommandState,
    folded: bool,
    on_fold: Option<OnFold>,
    on_rerun: Option<Run>,
    disabled: bool,
}

impl CommandBlock {
    /// `output` as printed, escape codes and all.
    pub fn new(
        id: impl Into<ElementId>,
        cwd: impl Into<SharedString>,
        command: impl Into<SharedString>,
        output: impl Into<SharedString>,
        state: CommandState,
    ) -> Self {
        Self {
            id: id.into(),
            cwd: cwd.into(),
            command: command.into(),
            output: output.into(),
            state,
            folded: false,
            on_fold: None,
            on_rerun: None,
            disabled: false,
        }
    }

    pub fn folded(mut self, folded: bool) -> Self {
        self.folded = folded;
        self
    }

    /// Shows the command and output but makes its controls inert.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_fold(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_fold = Some(Rc::new(handler));
        self
    }

    pub fn on_rerun(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_rerun = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CommandBlock {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let (mark, outcome): (gpui::AnyElement, SharedString) = match self.state {
            CommandState::Running => (
                Spinner::new((self.id.clone(), "spinner"))
                    .size(IconSize::Sm)
                    .into_any_element(),
                "Running".into(),
            ),
            CommandState::Done { code: 0, took } => (
                Icon::new(IconName::CircleCheck)
                    .size(IconSize::Sm)
                    .color(colors.success)
                    .into_any_element(),
                format::duration(took.as_secs().max(1), DurationStyle::Compact).into(),
            ),
            CommandState::Done { code, took } => (
                Icon::new(IconName::CircleX)
                    .size(IconSize::Sm)
                    .color(colors.danger)
                    .into_any_element(),
                format!(
                    "Exit {code} · {}",
                    format::duration(took.as_secs().max(1), DurationStyle::Compact)
                )
                .into(),
            ),
        };
        let disabled = self.disabled;
        let copy = |key: &'static str, icon, words: &'static str, text: String| {
            IconButton::new((self.id.clone(), key), icon)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .disabled(disabled)
                .tooltip(words)
                .on_click(move |_, _, cx| {
                    log::info!("command block: {words}");
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                })
        };
        let plain = printed(&self.output).0;
        let (fold, folded) = (self.on_fold, self.folded);
        let has_output = !plain.trim().is_empty();
        let details = div()
            .debug_selector(|| "terminal-command-details".into())
            .flex_1()
            .flex_basis(theme.label_width())
            .min_w_0()
            .max_w_full()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .debug_selector(|| "terminal-command-command".into())
                    .font_family(theme.mono_family.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.fg)
                    .child(self.command.clone()),
            )
            .child(
                div()
                    .debug_selector(|| "terminal-command-metadata".into())
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_2()
                    .text_color(colors.fg_subtle)
                    .child(self.cwd)
                    .child(outcome),
            );
        let controls = div()
            .debug_selector(|| "terminal-command-controls".into())
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(
                div()
                    .debug_selector(|| "terminal-command-copy-command".into())
                    .child(copy(
                        "copy-command",
                        IconName::Copy,
                        "Copy command",
                        self.command.to_string(),
                    )),
            )
            .child(
                div()
                    .debug_selector(|| "terminal-command-copy-output".into())
                    .child(copy(
                        "copy-output",
                        IconName::FileText,
                        "Copy output",
                        plain,
                    )),
            )
            .children(self.on_rerun.map(|rerun| {
                IconButton::new((self.id.clone(), "rerun"), IconName::RotateCcw)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .disabled(disabled)
                    .tooltip("Run again")
                    .on_click(move |_, window, cx| rerun(window, cx))
            }))
            .when(has_output, |controls| {
                controls.child({
                    let toggle = div()
                        .id((self.id.clone(), "fold"))
                        .debug_selector(|| "terminal-command-fold".into())
                        .map(|toggle| theme.touch_target(toggle))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(!disabled, |toggle| {
                            toggle.cursor_pointer().when_some(fold, |toggle, fold| {
                                toggle.on_click(move |_, window, cx| fold(!folded, window, cx))
                            })
                        })
                        .child(Disclosure::new((self.id.clone(), "chevron"), !folded));
                    if disabled {
                        A11yDisabled::new(toggle).into_any_element()
                    } else {
                        toggle.into_any_element()
                    }
                })
            });
        div()
            .id(self.id.clone())
            .debug_selector(|| "terminal-command-block".into())
            .flex()
            .flex_col()
            .gap_1()
            .py_2()
            .pl_3()
            .pr_2()
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(colors.border)
            .bg(colors.surface)
            .text_size(theme.text_size(TextSize::Sm))
            .child(
                div()
                    .debug_selector(|| "terminal-command-header".into())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(mark)
                    .child(details)
                    .child(controls),
            )
            .when(has_output && !folded, |block| {
                block.child(
                    div()
                        .debug_selector(|| "terminal-command-output".into())
                        .min_w_0()
                        .max_w_full()
                        .pl_6()
                        .child(AnsiText::new(self.output)),
                )
            })
    }
}
