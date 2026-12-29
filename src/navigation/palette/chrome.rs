use gpui::{
    AnyElement, App, ElementId, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window,
    div, prelude::*, rems,
};

use super::SearchFilter;
use crate::{
    forms::{OnValue, Run},
    i18n,
    primitives::{Icon, IconName},
    theme::{ActiveTheme, IconSize, Radius, TextSize},
    typography::Kbd,
};

/// Optional search-palette chrome layered around the shared `Palette` surface.
#[derive(Default)]
pub(crate) struct PaletteChrome {
    pub filters: Vec<SearchFilter>,
    pub active_filter: Option<SharedString>,
    pub on_filter: Option<OnValue>,
    pub footer: bool,
    pub polished_rows: bool,
}

pub(crate) fn group_heading(
    title: SharedString,
    polished: bool,
    first_group: bool,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let divider = polished && !first_group;
    div()
        .px_2()
        .when(divider, |heading| {
            heading
                .mt_1()
                .pt_2()
                .border_t_1()
                .border_color(colors.border)
        })
        .when(!divider, |heading| {
            if polished {
                heading.pt_2()
            } else {
                heading.pt_3()
            }
        })
        .pb_1()
        .text_size(theme.text_size(TextSize::Xs))
        .font_weight(FontWeight::MEDIUM)
        .text_color(colors.fg_subtle)
        .child(title)
        .into_any_element()
}

pub(crate) fn active_accent_bar(cx: &App) -> AnyElement {
    div()
        .absolute()
        .left(rems(0.25))
        .top(rems(0.375))
        .bottom(rems(0.375))
        .w(rems(0.1875))
        .rounded_full()
        .bg(cx.theme().colors.accent)
        .into_any_element()
}

pub(crate) fn row_icon(icon: IconName, active: bool, polished: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    if !polished {
        return Icon::new(icon)
            .size(IconSize::Sm)
            .color(colors.fg_muted)
            .into_any_element();
    }
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(rems(1.75))
        .rounded(theme.radius(Radius::Md))
        .bg(if active {
            colors.accent.opacity(0.14)
        } else {
            colors.sunken
        })
        .child(Icon::new(icon).size(IconSize::Sm).color(if active {
            colors.accent
        } else {
            colors.fg_muted
        }))
        .into_any_element()
}

pub(crate) fn filter_bar(
    id: &ElementId,
    filters: Vec<SearchFilter>,
    active_filter: Option<SharedString>,
    on_filter: Option<OnValue>,
    input_focus: FocusHandle,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    if filters.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let touch = theme.touch_mode;
    let colors = &theme.colors;
    let filter_label = i18n::text(cx, "palette.filter", &[]);
    let chip_height = theme.touch_minimum(rems(1.625).to_pixels(window.rem_size()));
    let chips = filters.into_iter().enumerate().map(|(chip_ix, chip)| {
        let is_active = active_filter
            .as_ref()
            .is_some_and(|active| active == &chip.value)
            || (active_filter.is_none() && chip_ix == 0);
        let value = chip.value.clone();
        let on_filter_down = on_filter.clone();
        let on_filter_click = on_filter.clone();
        let focus_down = input_focus.clone();
        let focus_click = input_focus.clone();
        let value_click = value.clone();
        div()
            .id(("palette-filter", chip_ix))
            .debug_selector(move || format!("palette-filter-{chip_ix}"))
            .role(Role::Tab)
            .aria_selected(is_active)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .min_h(chip_height)
            .px_2p5()
            .py_0p5()
            .rounded_full()
            .border_1()
            .text_size(theme.text_size(TextSize::Xs))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .when(is_active, |el| {
                el.bg(colors.accent.opacity(0.14))
                    .border_color(colors.accent.opacity(0.45))
                    .text_color(colors.accent)
            })
            .when(!is_active, |el| {
                el.bg(colors.sunken)
                    .border_color(colors.border)
                    .text_color(colors.fg_muted)
                    .hover(|s| s.bg(colors.hover).text_color(colors.fg))
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                if !touch {
                    if let Some(handler) = &on_filter_down {
                        handler(&value, window, cx);
                    }
                    window.focus(&focus_down, cx);
                }
            })
            .when(touch, |el| {
                el.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    if let Some(handler) = &on_filter_click {
                        handler(&value_click, window, cx);
                    }
                    window.focus(&focus_click, cx);
                })
            })
            .child(chip.label)
    });
    Some(
        div()
            .id((id.clone(), "filters"))
            .role(Role::TabList)
            .aria_label(filter_label)
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(colors.border)
            .bg(colors.sunken.opacity(0.45))
            .children(chips)
            .into_any_element(),
    )
}

pub(crate) fn footer_bar(id: &ElementId, dismiss: Run, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let move_label = i18n::text(cx, "palette.move", &[]);
    let open_label = i18n::text(cx, "palette.open", &[]);
    let close_label = i18n::text(cx, "dialog.close", &[]);
    let close_button_label = close_label.clone();
    div()
        .debug_selector(|| "palette-footer".into())
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_2()
        .border_t_1()
        .border_color(colors.border)
        .bg(colors.sunken.opacity(0.45))
        .text_size(theme.text_size(TextSize::Xs))
        .text_color(colors.fg_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(hint_item("↑↓", move_label))
                .child(hint_item("↵", open_label))
                .child(hint_item("Esc", close_label)),
        )
        .child(
            div()
                .id((id.clone(), "footer-close"))
                .debug_selector(|| "palette-footer-close".into())
                .role(Role::Button)
                .px_2()
                .py_0p5()
                .rounded(theme.radius(Radius::Sm))
                .border_1()
                .border_color(colors.border)
                .bg(colors.surface)
                .font_weight(FontWeight::MEDIUM)
                .text_color(colors.fg_muted)
                .cursor_pointer()
                .hover(|s| s.bg(colors.hover).text_color(colors.fg))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    dismiss(window, cx);
                })
                .child(close_button_label),
        )
        .into_any_element()
}

fn hint_item(key: &'static str, label: SharedString) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(Kbd::literal(key))
        .child(label)
}
