use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled, Window, div,
    prelude::FluentBuilder as _,
};

use crate::{
    lists::{ListItem, SelectableList},
    primitives::{Icon, IconName},
    theme::{ActiveTheme, IconSize, TextSize},
};

type OnKey = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A settings page: its sections listed down the side with the one open beside them, the list going above the page in a narrow box. Up and Down walk the list and Enter opens a section.
#[derive(IntoElement)]
pub struct SettingsLayout {
    id: ElementId,
    sections: Vec<(SharedString, SharedString, IconName)>,
    selected: SharedString,
    page: Option<AnyElement>,
    disabled: bool,
    on_select: OnKey,
}

impl SettingsLayout {
    /// `sections` are each a key, a name and an icon; `selected` names the one open.
    pub fn new(
        id: impl Into<ElementId>,
        sections: impl IntoIterator<Item = (impl Into<SharedString>, impl Into<SharedString>, IconName)>,
        selected: impl Into<SharedString>,
        on_select: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        let sections: Vec<_> = sections
            .into_iter()
            .map(|(key, name, icon)| (key.into(), name.into(), icon))
            .collect();
        let selected = selected.into();
        if !sections.iter().any(|(key, _, _)| *key == selected) {
            log::error!("settings layout: no section {selected}; none open");
        }
        Self {
            id: id.into(),
            sections,
            selected,
            page: None,
            disabled: false,
            on_select: Rc::new(on_select),
        }
    }

    /// What the open section shows.
    pub fn page(mut self, page: impl IntoElement) -> Self {
        self.page = Some(page.into_any_element());
        self
    }

    /// Shows sections without allowing focus or selection.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for SettingsLayout {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let on_select = self.on_select;
        let theme = cx.theme();
        let muted = theme.colors.fg_muted;
        let list = self.sections.iter().fold(
            SelectableList::new((self.id.clone(), "sections")).selected([self.selected.clone()]),
            |list, (key, name, icon)| {
                list.row(
                    key.clone(),
                    ListItem::new((self.id.clone(), format!("section-{key}")), name.clone())
                        .wrap_text(true)
                        .disabled(self.disabled)
                        .leading(Icon::new(*icon).size(IconSize::Sm).color(muted)),
                )
            },
        );
        let (picked, opened) = (on_select.clone(), on_select);
        let list: AnyElement = if self.disabled {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .children(self.sections.iter().map(|(key, name, icon)| {
                    ListItem::new((self.id.clone(), format!("section-{key}")), name.clone())
                        .wrap_text(true)
                        .disabled(true)
                        .selected(*key == self.selected)
                        .leading(Icon::new(*icon).size(IconSize::Sm).color(muted))
                }))
                .into_any_element()
        } else {
            list.on_change(move |keys, window, cx| {
                if let Some(key) = keys.first() {
                    log::info!("settings: open {key}");
                    picked(key, window, cx);
                }
            })
            .on_activate(move |key, window, cx| {
                opened(key, window, cx);
            })
            .into_any_element()
        };
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .min_w_0()
            .gap_3()
            .when(theme.touch_mode, |layout| layout.gap(theme.touch_spacing()))
            .child(div().w_full().min_w_0().child(list))
            .child(div().w_full().min_w_0().children(self.page))
    }
}

/// A titled group of settings rows, with a line of context under the title.
#[derive(IntoElement)]
pub struct SettingsSection {
    title: SharedString,
    description: Option<SharedString>,
    rows: Vec<AnyElement>,
}

impl SettingsSection {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            rows: Vec::new(),
        }
    }

    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn row(mut self, row: impl IntoElement) -> Self {
        self.rows.push(row.into_any_element());
        self
    }
}

impl RenderOnce for SettingsSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .w_full()
            .min_w_0()
            .max_w_full()
            .flex()
            .flex_col()
            .gap_1()
            .when(theme.touch_mode, |section| {
                section.gap(theme.touch_spacing())
            })
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.title))
            .children(self.description.map(|text| {
                div()
                    .text_size(theme.text_size(TextSize::Sm))
                    .text_color(theme.colors.fg_muted)
                    .child(text)
            }))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .pt_2()
                    .when(theme.touch_mode, |rows| rows.pt(theme.touch_spacing()))
                    .children(self.rows),
            )
    }
}

/// One setting: its name and a line on what it does, and its control at the end of the line, or below them where the line is too narrow.
#[derive(IntoElement)]
pub struct SettingsRow {
    title: SharedString,
    description: Option<SharedString>,
    control: Option<AnyElement>,
    rtl: bool,
}

impl SettingsRow {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            control: None,
            rtl: false,
        }
    }

    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    /// Aligns the stacked label and control to the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
}

impl RenderOnce for SettingsRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        // The row names its control for assistive tech.
        let id = SharedString::from(format!("settings-row-{}", self.title));
        let label_selector = format!("settings-label-{}", self.title);
        let control_selector = format!("settings-control-{}", self.title);
        div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .role(Role::Group)
            .aria_label(self.title.clone())
            .when_some(self.description.clone(), |row, text| {
                row.aria_description(text)
            })
            .flex()
            .flex_col()
            .items_stretch()
            .gap_2()
            .py_3()
            .when(theme.touch_mode, |row| {
                row.gap(theme.touch_spacing()).py(theme.touch_spacing())
            })
            .border_b_1()
            .border_color(theme.colors.border)
            .child(
                div()
                    .debug_selector(move || label_selector)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .when(self.rtl, |label| label.items_end().text_right())
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Sm))
                            .child(self.title),
                    )
                    .children(self.description.map(|text| {
                        div()
                            .debug_selector(|| "settings-row-description".into())
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(theme.colors.fg_muted)
                            .child(text)
                    })),
            )
            .children(self.control.map(|control| {
                div()
                    .debug_selector(move || control_selector)
                    .w_full()
                    .min_w_0()
                    .max_w_full()
                    .when(self.rtl, |control| control.flex().justify_end())
                    .child(control)
            }))
    }
}
