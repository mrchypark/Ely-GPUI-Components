use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, SharedString, Styled, Window, canvas, div, prelude::*,
};

use super::TextInput;
use crate::{
    buttons::IconButton,
    primitives::{Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize, Radius, TextSize},
    typography::Ellipsis,
};

/// A text field's frame: border, focus, and room for things before and after.
#[derive(IntoElement)]
pub struct Input {
    state: Entity<TextInput>,
    size: ControlSize,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    clearable: bool,
    invalid: bool,
    least: Option<SharedString>,
    unfocused_preview: Option<SharedString>,
    reveal: bool,
    secure: bool,
}

impl Input {
    pub fn new(state: &Entity<TextInput>) -> Self {
        Self {
            state: state.clone(),
            size: ControlSize::default(),
            prefix: None,
            suffix: None,
            clearable: false,
            invalid: false,
            least: None,
            unfocused_preview: None,
            reveal: true,
            secure: false,
        }
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    /// Holds room to show `text` whole.
    pub fn least(mut self, text: impl Into<SharedString>) -> Self {
        self.least = Some(text.into());
        self
    }

    /// Paints `text` as a static, elided value until this input receives focus.
    pub(crate) fn unfocused_preview(mut self, text: impl Into<SharedString>) -> Self {
        self.unfocused_preview = Some(text.into());
        self
    }

    /// Adds a clear button while there is text.
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
        self
    }

    /// Draws the frame in the danger tone.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub(crate) fn without_reveal(mut self) -> Self {
        self.reveal = false;
        self
    }

    fn secure(mut self) -> Self {
        self.secure = true;
        self
    }
}

fn should_request_keyboard(focused: bool, disabled: bool, prevented: bool) -> bool {
    focused && !disabled && !prevented
}

pub(crate) fn text_size(size: ControlSize) -> TextSize {
    match size {
        ControlSize::Sm => TextSize::Sm,
        ControlSize::Md => TextSize::Base,
        ControlSize::Lg => TextSize::Md,
    }
}

impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.reveal {
            self.state
                .update(cx, |input, _| input.clear_reveal_bounds());
        }
        self.state.update(cx, |input, cx| {
            if self.secure {
                input.enter_secure(cx);
            } else {
                input.leave_secure(cx);
            }
        });
        let input = self.state.read(cx);
        let focus = input.focus().clone();
        let (focused, empty, multi, disabled) = (
            focus.is_focused(window),
            input.is_empty(),
            input.is_multi_line(),
            input.is_disabled(),
        );
        let theme = cx.theme();
        let colors = &theme.colors;
        let border = if self.invalid {
            colors.danger
        } else if focused {
            colors.focus
        } else {
            colors.border_strong
        };
        let (state, clear_id) = (self.state.clone(), self.state.entity_id());
        let text = state.clone();
        let preview = self
            .unfocused_preview
            .or_else(|| {
                (!focused && !input.is_empty() && !input.is_multi_line())
                    .then(|| SharedString::from(input.display_text()))
            })
            .filter(|_| !focused);
        let focus_state = self.state.clone();
        let disabled_state = self.state.clone();
        let text_slot = div()
            .debug_selector(|| "input-text".into())
            .flex_1()
            .min_w_0();
        let text_slot = if let Some(preview) = preview {
            text_slot
                .relative()
                // The entity stays laid out, focused, and exposed to assistive technology.
                .child(div().opacity(0.0).child(text))
                // Ellipsis paints through a canvas with anonymous text and no mouse listener.
                .child(
                    div()
                        .debug_selector(|| "input-unfocused-preview".into())
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .child(Ellipsis::new(preview)),
                )
        } else {
            text_slot.child(text)
        };
        let content = div()
            .debug_selector(|| "input-root".into())
            .w_full()
            .min_w_0()
            .max_w_full()
            .flex()
            .gap_2()
            .px(theme.control_padding(self.size))
            .map(|frame| {
                if multi {
                    frame.items_start().py_1p5()
                } else {
                    frame.items_center().h(theme.control_height(self.size))
                }
            })
            .map(|frame| theme.touch_target(frame))
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(border)
            .bg(if disabled {
                colors.sunken
            } else {
                colors.surface
            })
            .text_size(theme.text_size(text_size(self.size)))
            .text_color(if disabled {
                colors.fg_disabled
            } else {
                colors.fg
            })
            .capture_any_mouse_down(move |_, window, cx| {
                if disabled_state.read(cx).is_disabled() {
                    window.prevent_default();
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let disabled = focus_state.read(cx).is_disabled();
                if window.default_prevented() || disabled {
                    return;
                }
                if should_request_keyboard(focus.is_focused(window), disabled, false) {
                    window.request_virtual_keyboard();
                }
                window.focus(&focus, cx);
            })
            .children(self.prefix)
            .child(
                text_slot
                    // A strut keeps the frame's inset to type in.
                    .child(
                        div()
                            .px(theme.control_padding(self.size))
                            .border_x_1()
                            .min_w_0()
                            .h_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .children(self.least),
                    ),
            )
            .when(self.clearable && !empty && !disabled, |frame| {
                frame.child(
                    IconButton::new(("input-clear", clear_id), IconName::CircleX)
                        .size(ControlSize::Sm)
                        .tooltip("Clear")
                        .on_click(move |_, window, cx| {
                            state.update(cx, |input, cx| input.set_text("", cx));
                            window.focus(&state.read(cx).focus().clone(), cx);
                        }),
                )
            })
            .children(self.suffix);
        let reveal = self.state.clone();
        let track_reveal = self.reveal;
        div().relative().w_full().child(content).child(
            canvas(
                move |bounds, _, cx| {
                    if track_reveal {
                        reveal.update(cx, |input, _| input.set_reveal_bounds(bounds));
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }
}

/// A masked field with a lock before it and an eye that shows the text.
#[derive(IntoElement)]
pub struct PasswordInput {
    state: Entity<TextInput>,
    size: ControlSize,
}

impl PasswordInput {
    /// Masks ordinary text state on its first render.
    pub fn new(state: &Entity<TextInput>) -> Self {
        Self {
            state: state.clone(),
            size: ControlSize::default(),
        }
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for PasswordInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let secured =
            window.use_keyed_state(("password-secured", self.state.entity_id()), cx, |_, _| {
                false
            });
        if !*secured.read(cx) {
            self.state.update(cx, |input, cx| input.remask_secure(cx));
            secured.update(cx, |secured, _| *secured = true);
        }
        let masked = self.state.read(cx).is_masked();
        let disabled = self.state.read(cx).is_disabled();
        let (toggle, subtle) = (self.state.clone(), cx.theme().colors.fg_subtle);
        Input::new(&self.state)
            .size(self.size)
            .secure()
            .prefix(Icon::new(IconName::Lock).size(IconSize::Sm).color(subtle))
            .suffix(
                IconButton::new(
                    ("password-eye", self.state.entity_id()),
                    if masked {
                        IconName::Eye
                    } else {
                        IconName::EyeOff
                    },
                )
                .debug_selector(|| "password-visibility".into())
                .size(ControlSize::Sm)
                .disabled(disabled)
                .tooltip(if masked {
                    "Show password"
                } else {
                    "Hide password"
                })
                .on_click(move |_, _, cx| {
                    toggle.update(cx, |input, cx| {
                        if input.is_disabled() {
                            return;
                        }
                        let masked = input.is_masked();
                        log::info!(
                            "password input: {}",
                            if masked { "shown" } else { "hidden" }
                        );
                        input.set_revealed(masked, cx);
                    })
                }),
            )
    }
}

#[cfg(all(test, feature = "test-support"))]
#[path = "input_tests.rs"]
mod password_tests;
