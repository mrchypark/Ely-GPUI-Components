use std::rc::Rc;

use gpui::{
    App, Context, ElementId, Entity, FontWeight, IntoElement, MouseButton, ParentElement,
    RenderOnce, SharedString, Styled, Subscription, Window, div, prelude::*,
};

use super::{InputEvent, TextInput};
use crate::{
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
    typography::text_width,
};

type OnCode = Rc<dyn Fn(&str, &mut Window, &mut App)>;

struct Pin {
    input: Entity<TextInput>,
    length: usize,
    attempt: usize,
    seed: SharedString,
    suppressed_change: Option<SharedString>,
    required: bool,
    on_change: Option<OnCode>,
    on_complete: Option<OnCode>,
    _events: Subscription,
}

/// Boxes for a one-time code. Typing moves along; a paste fills them all.
#[derive(IntoElement)]
pub struct PinInput {
    id: ElementId,
    length: usize,
    letters: bool,
    masked: bool,
    attempt: usize,
    disabled: bool,
    required: bool,
    label: SharedString,
    initial_value: SharedString,
    on_change: Option<OnCode>,
    on_complete: Option<OnCode>,
}

impl PinInput {
    pub fn new(id: impl Into<ElementId>, length: usize) -> Self {
        assert!(length > 0, "a pin needs at least one box");
        Self {
            id: id.into(),
            length,
            letters: false,
            masked: false,
            attempt: 0,
            disabled: false,
            required: false,
            label: "Authentication code".into(),
            initial_value: SharedString::default(),
            on_change: None,
            on_complete: None,
        }
    }

    /// Clears the boxes whenever `attempt` changes, so a code that failed makes way for the next.
    pub fn attempt(mut self, attempt: usize) -> Self {
        self.attempt = attempt;
        self
    }

    /// Accepts letters as well as digits.
    pub fn letters(mut self) -> Self {
        self.letters = true;
        self
    }

    /// Shows bullets in filled boxes.
    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// The name assistive technology reads for the underlying code field.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Shows the code cells but blocks focus, text edits, and completion.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Seeds the code without treating the initial value as a user edit.
    pub fn initial_value(mut self, value: impl Into<SharedString>) -> Self {
        self.initial_value = value.into();
        self
    }

    /// Runs after every enabled user code change, including partial and deleted codes.
    pub fn on_change(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Marks the underlying text field as required for assistive technology.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Runs once every box is filled.
    pub fn on_complete(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_complete = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PinInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (length, letters, attempt, disabled, label, initial_value) = (
            self.length,
            self.letters,
            self.attempt,
            self.disabled,
            self.label,
            normalize(&self.initial_value, self.length, self.letters),
        );
        let state = window.use_keyed_state(
            (
                self.id.clone(),
                SharedString::from(format!("cells-{length}")),
            ),
            cx,
            |window, cx: &mut Context<Pin>| {
                let input = cx.new(|cx| {
                    let mut input = TextInput::new(window, cx)
                        .label(label.clone())
                        .max_len(length)
                        .filter(move |ch| {
                            ch.is_ascii_digit() || (letters && ch.is_ascii_alphabetic())
                        });
                    if !initial_value.is_empty() {
                        input.set_text(initial_value.to_string(), cx);
                    }
                    input
                });
                let events = cx.subscribe_in(&input, window, |pin, input, event, window, cx| {
                    let code = input.read(cx).text().to_uppercase();
                    if pin
                        .suppressed_change
                        .as_ref()
                        .is_some_and(|value| value == &code)
                    {
                        pin.suppressed_change = None;
                        return;
                    }
                    if !input.read(cx).is_disabled() && *event == InputEvent::Changed {
                        if let Some(change) = pin.on_change.clone() {
                            change(&code, window, cx);
                        }
                        if code.chars().count() == pin.length {
                            log::info!("pin input: complete");
                            if let Some(done) = pin.on_complete.clone() {
                                done(&code, window, cx);
                            }
                        }
                    }
                });
                Pin {
                    input,
                    length,
                    attempt,
                    seed: initial_value.clone(),
                    suppressed_change: None,
                    required: false,
                    on_change: None,
                    on_complete: None,
                    _events: events,
                }
            },
        );
        let input = state.read(cx).input.clone();
        if input.read(cx).label_text() != &label {
            let label = label.clone();
            input.update(cx, |field, cx| field.set_label(label, cx));
        }
        if input.read(cx).is_disabled() != disabled {
            let focus = input.read(cx).focus().clone();
            input.update(cx, |field, cx| field.set_disabled(disabled, cx));
            if disabled && focus.is_focused(window) {
                window.blur(cx);
            }
        }
        state.update(cx, |pin, cx| {
            if pin.required != self.required {
                pin.required = self.required;
                pin.input.update(cx, |field, cx| {
                    field.set_accessibility(
                        SharedString::default(),
                        SharedString::default(),
                        self.required,
                        false,
                        None,
                        0,
                        cx,
                    )
                });
            }
            pin.on_change = self.on_change.clone();
            pin.on_complete = self.on_complete.clone();
            if pin.seed != initial_value {
                pin.seed = initial_value.clone();
                pin.suppressed_change = Some(initial_value.clone());
                pin.input.update(cx, |field, cx| {
                    field.set_text(initial_value.to_string(), cx)
                });
            }
            if pin.attempt != attempt {
                pin.attempt = attempt;
                log::info!("pin input: cleared for attempt {attempt}");
                pin.suppressed_change = Some(SharedString::default());
                pin.input.update(cx, |field, cx| field.set_text("", cx));
            }
        });
        let (code, focused, caret_on) = {
            let field = input.read(cx);
            (
                field.text().to_uppercase(),
                field.focus().is_focused(window),
                field.caret_on(),
            )
        };
        let end = code.len();
        let selection = input.read(cx).selection();
        let whole = focused && end > 0 && selection == (0..end);
        if focused && !whole && selection != (end..end) {
            input.update(cx, |field, cx| field.select(end..end, cx));
        }
        let filled: Vec<char> = code.chars().collect();
        let active = filled.len().min(length - 1);
        let theme = cx.theme();
        let colors = &theme.colors;
        let side = theme.control_height(ControlSize::Lg) * 1.25;
        let glyph_size = theme.text_size(TextSize::Xl).to_pixels(window.rem_size());
        let min_cell = gpui::Pixels::from(
            ('0'..='9')
                .chain(('A'..='Z').filter(|_| letters))
                .map(|glyph| f32::from(text_width(&glyph.to_string(), glyph_size, window)))
                .fold(0., f32::max)
                .ceil()
                + 2.,
        );
        let boxes = (0..length).map(|ix| {
            let current = focused && ix == active;
            let glyph = filled.get(ix).map(|ch| if self.masked { '•' } else { *ch });
            div()
                .debug_selector(move || format!("pin-cell-{ix}"))
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .flex_1()
                .min_w(min_cell)
                .h(side)
                .max_w(side)
                .rounded(theme.radius(Radius::Md))
                .border_1()
                .border_color(if current {
                    colors.focus
                } else {
                    colors.border_strong
                })
                .bg(if whole && glyph.is_some() {
                    colors.selection
                } else {
                    colors.surface
                })
                .text_size(theme.text_size(TextSize::Xl))
                .font_weight(FontWeight::MEDIUM)
                .text_color(colors.fg)
                .when_some(glyph, |cell, glyph| {
                    cell.child(
                        div()
                            .debug_selector(move || format!("pin-glyph-{ix}"))
                            .child(SharedString::from(glyph.to_string())),
                    )
                })
                .when(current && glyph.is_none() && caret_on, |cell| {
                    cell.child(
                        div()
                            .w(theme.caret_width())
                            .h(theme.text_size(TextSize::Xl))
                            .bg(colors.focus),
                    )
                })
        });
        let focus = input.read(cx).focus().clone();
        div()
            .debug_selector(move || format!("pin-root-{:?}", self.id))
            .relative()
            .flex()
            .flex_wrap()
            .w(side.to_pixels(window.rem_size()) * length as f32
                + gpui::rems(0.5).to_pixels(window.rem_size()) * length.saturating_sub(1) as f32)
            .max_w_full()
            .gap_2()
            .when(!disabled, |root| {
                root.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    if window.default_prevented() {
                        return;
                    }
                    if focus.is_focused(window) {
                        window.request_virtual_keyboard();
                    }
                    window.focus(&focus, cx);
                })
            })
            .children(boxes)
            .child(div().absolute().inset_0().opacity(0.0).child(input))
    }
}

fn normalize(value: &str, length: usize, letters: bool) -> SharedString {
    value
        .chars()
        .filter(|ch| ch.is_ascii_digit() || (letters && ch.is_ascii_alphabetic()))
        .take(length)
        .flat_map(char::to_uppercase)
        .collect::<String>()
        .into()
}
