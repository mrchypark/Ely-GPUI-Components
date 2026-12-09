use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
    transparent_black,
};

use crate::{
    documents::source,
    forms::{A11yDisabled, OnValue},
    primitives::{Icon, IconName, Image, tab_stop},
    theme::{ActiveTheme, IconSize, Radius, TextSize},
    typography::Ellipsis,
};

/// A style to generate in: its key, its name, and a picture of it; one with no picture draws a plain tile.
#[derive(Clone, Debug, PartialEq)]
pub struct StylePreset {
    pub key: SharedString,
    pub name: SharedString,
    pub picture: Option<SharedString>,
}

/// Styles to generate in, a tile each with its picture and name. The chosen tile takes accent; each is a Tab stop.
#[derive(IntoElement)]
pub struct StylePresetPicker {
    id: ElementId,
    presets: Vec<StylePreset>,
    selected: SharedString,
    disabled: bool,
    disabled_indices: Vec<usize>,
    on_select: Option<OnValue>,
    rtl: bool,
}

impl StylePresetPicker {
    /// `selected` names one of `presets` by key.
    pub fn new(
        id: impl Into<ElementId>,
        presets: impl IntoIterator<Item = StylePreset>,
        selected: impl Into<SharedString>,
    ) -> Self {
        let (presets, selected): (Vec<StylePreset>, SharedString) =
            (presets.into_iter().collect(), selected.into());
        if !presets.iter().any(|preset| preset.key == selected) {
            log::error!("style presets: {selected} is not among the presets; none selected");
        }
        Self {
            id: id.into(),
            presets,
            selected,
            disabled: false,
            disabled_indices: Vec::new(),
            on_select: None,
            rtl: false,
        }
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keeps selected styles visible while preventing only caller-disabled tile positions.
    pub fn disabled_indices(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        self.disabled_indices = indices.into_iter().collect();
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
}

impl RenderOnce for StylePresetPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let rtl = self.rtl;
        let tiles: Vec<_> = self
            .presets
            .into_iter()
            .enumerate()
            .map(|(index, preset)| {
                let disabled = disabled || self.disabled_indices.contains(&index);
                let id: ElementId =
                    (self.id.clone(), format!("preset-{index}-{}", preset.key)).into();
                let focus = tab_stop((id.clone(), "focus").into(), !disabled, window, cx);
                if disabled && focus.is_focused(window) {
                    window.blur(cx);
                }
                (
                    id,
                    !disabled && focus.is_focused(window),
                    focus,
                    preset,
                    disabled,
                )
            })
            .collect();
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let side = theme.generative().preset;
        div()
            .flex()
            .flex_wrap()
            .when(rtl, |picker| picker.flex_row_reverse().text_right())
            .gap_3()
            .children(
                tiles
                    .into_iter()
                    .map(|(id, focused, focus, preset, disabled)| {
                        let chosen = preset.key == self.selected;
                        let ring = if focused {
                            colors.focus
                        } else if chosen {
                            colors.accent
                        } else {
                            transparent_black()
                        };
                        let (key, pick) = (preset.key.clone(), self.on_select.clone());
                        let inner = theme.radius(Radius::Md);
                        let picture = match &preset.picture {
                            Some(path) => Image::new((id.clone(), "picture"), source(path))
                                .size_full()
                                .rounded(inner)
                                .into_any_element(),
                            None => div()
                                .size_full()
                                .rounded(inner)
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(colors.sunken)
                                .child(
                                    Icon::new(IconName::Image)
                                        .size(IconSize::Md)
                                        .color(colors.fg_subtle),
                                )
                                .into_any_element(),
                        };
                        let tile = div()
                            .id(id)
                            .debug_selector(|| format!("generative-style-{key}"))
                            .role(Role::RadioButton)
                            .aria_toggled(chosen.into())
                            .aria_label(preset.name.clone())
                            .when(!disabled, |tile| tile.track_focus(&focus))
                            .w(side)
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .when(!disabled, |tile| tile.cursor_pointer())
                            .when(!disabled, |tile| {
                                tile.on_mouse_down(MouseButton::Left, |_, window, _| {
                                    window.prevent_default()
                                })
                            })
                            .when(!disabled, |tile| {
                                tile.on_click(move |_, window, cx| {
                                    if disabled || chosen {
                                        return;
                                    }
                                    log::info!("style preset: {key}");
                                    if let Some(pick) = &pick {
                                        pick(&key, window, cx);
                                    }
                                })
                            })
                            .child(
                                div()
                                    .size(side)
                                    .p_0p5()
                                    .rounded(theme.radius(Radius::Lg))
                                    .border_1()
                                    .border_color(ring)
                                    .child(picture),
                            )
                            .child(
                                div()
                                    .px_0p5()
                                    .text_size(theme.text_size(TextSize::Xs))
                                    .text_color(if chosen { colors.fg } else { colors.fg_muted })
                                    .child(Ellipsis::new(preset.name)),
                            );
                        if disabled {
                            A11yDisabled::new(tile).into_any_element()
                        } else {
                            tile.into_any_element()
                        }
                    }),
            )
    }
}
