use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*,
};

use crate::{
    forms::A11yDisabled,
    primitives::tab_stop,
    theme::{ActiveTheme, IconSize, Radius, TextSize},
    typography::tabular,
};

type OnRatio = Rc<dyn Fn((u32, u32), &mut Window, &mut App)>;
type OnChoice = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct AspectRatioOption {
    pub value: SharedString,
    pub label: SharedString,
    pub shape: Option<(u32, u32)>,
}

/// The share of a square a `width:height` shape spans across and down; its long side spans it all.
pub(crate) fn span(width: u32, height: u32) -> (f32, f32) {
    assert!(width > 0 && height > 0, "a ratio of {width}:{height}");
    let (width, height) = (width as f32, height as f32);
    let long = width.max(height);
    (width / long, height / long)
}

/// A picture's shape: a chip per ratio, each with an outline drawn to its proportions. The chosen chip takes accent; each is a Tab stop.
#[derive(IntoElement)]
pub struct AspectRatioPicker {
    id: ElementId,
    options: Vec<AspectRatioOption>,
    selected: SharedString,
    disabled: bool,
    on_select: Option<OnRatio>,
    on_choice: Option<OnChoice>,
    rtl: bool,
}

impl AspectRatioPicker {
    /// `selected` is one of `ratios`, each `(width, height)`.
    pub fn new(
        id: impl Into<ElementId>,
        ratios: impl IntoIterator<Item = (u32, u32)>,
        selected: (u32, u32),
    ) -> Self {
        let options: Vec<_> = ratios
            .into_iter()
            .map(|(width, height)| AspectRatioOption {
                value: format!("{width}:{height}").into(),
                label: format!("{width}:{height}").into(),
                shape: Some((width, height)),
            })
            .collect();
        let selected = SharedString::from(format!("{}:{}", selected.0, selected.1));
        if !options.iter().any(|option| option.value == selected) {
            log::error!("aspect ratio: {selected} is not among the ratios; none selected");
        }
        Self {
            id: id.into(),
            options,
            selected,
            disabled: false,
            on_select: None,
            on_choice: None,
            rtl: false,
        }
    }

    pub fn choices(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = AspectRatioOption>,
        selected: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().collect(),
            selected: selected.into(),
            disabled: false,
            on_select: None,
            on_choice: None,
            rtl: false,
        }
    }

    pub fn on_select(
        mut self,
        handler: impl Fn((u32, u32), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called with the caller-owned string value for a `choices` picker.
    pub fn on_choice(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choice = Some(Rc::new(handler));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
}

impl RenderOnce for AspectRatioPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let rtl = self.rtl;
        let chips: Vec<_> = self
            .options
            .into_iter()
            .enumerate()
            .map(|(index, option)| {
                let id: ElementId =
                    (self.id.clone(), format!("ratio-{index}-{}", option.value)).into();
                let focus = tab_stop((id.clone(), "focus").into(), !disabled, window, cx);
                if disabled && focus.is_focused(window) {
                    window.blur(cx);
                }
                (id, !disabled && focus.is_focused(window), focus, option)
            })
            .collect();
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let glyph = theme.icon_size(IconSize::Md);
        div()
            .flex()
            .flex_wrap()
            .when(rtl, |picker| picker.flex_row_reverse().text_right())
            .gap_2()
            .children(chips.into_iter().map(|(id, focused, focus, option)| {
                let chosen = option.value == self.selected;
                let ink = if chosen {
                    colors.accent
                } else {
                    colors.fg_muted
                };
                let border = if focused {
                    colors.focus
                } else if chosen {
                    colors.accent
                } else {
                    colors.border
                };
                let shape = option.shape;
                let value = option.value.clone();
                let pick = self.on_select.clone();
                let choose = self.on_choice.clone();
                let chip = div()
                    .id(id)
                    .debug_selector(|| format!("generative-ratio-{}", option.value))
                    .role(Role::RadioButton)
                    .aria_toggled(chosen.into())
                    .aria_label(format!("Aspect ratio {}", option.label))
                    .when(!disabled, |chip| chip.track_focus(&focus))
                    .flex()
                    .items_center()
                    .when(rtl, |chip| chip.flex_row_reverse().text_right())
                    .gap_1p5()
                    .px_2p5()
                    .py_1()
                    .rounded(theme.radius(Radius::Md))
                    .border_1()
                    .border_color(border)
                    .text_size(theme.text_size(TextSize::Sm))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink)
                    .when(!disabled, |chip| chip.cursor_pointer())
                    .when(!disabled && !chosen && !focused, |chip| {
                        chip.hover(|style| style.border_color(colors.border_strong))
                    })
                    .when(!disabled, |chip| {
                        chip.on_mouse_down(MouseButton::Left, |_, window, _| {
                            window.prevent_default()
                        })
                    })
                    .when(!disabled, |chip| {
                        chip.on_click(move |_, window, cx| {
                            if disabled || chosen {
                                return;
                            }
                            if let Some(choose) = &choose {
                                log::info!("aspect ratio: {value}");
                                choose(&value, window, cx);
                            } else if let (Some(pick), Some(shape)) = (&pick, shape) {
                                log::info!("aspect ratio: {value}");
                                pick(shape, window, cx);
                            }
                        })
                    })
                    .when_some(shape, |chip, (width, height)| {
                        let (across, down) = span(width, height);
                        chip.child(
                            div()
                                .flex_none()
                                .size(glyph)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .w(glyph * across)
                                        .h(glyph * down)
                                        .rounded(theme.radius(Radius::Sm))
                                        .border_1()
                                        .border_color(ink),
                                ),
                        )
                    })
                    .child(tabular(div()).child(option.label));
                if disabled {
                    A11yDisabled::new(chip).into_any_element()
                } else {
                    chip.into_any_element()
                }
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::span;

    #[test]
    fn a_ratio_spans_its_long_side_whole() {
        assert_eq!(span(16, 9), (1.0, 0.5625));
        assert_eq!(span(9, 16), (0.5625, 1.0));
        assert_eq!(span(1, 1), (1.0, 1.0));
    }

    #[test]
    #[should_panic(expected = "a ratio of 0:1")]
    fn an_empty_side_fails_loud() {
        span(0, 1);
    }
}
