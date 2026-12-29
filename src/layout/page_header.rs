use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, prelude::*,
};
use smallvec::SmallVec;

use crate::theme::{ActiveTheme, TextSize};

/// Page-level header with title, optional badge and metadata, actions, and tabs.
#[derive(IntoElement)]
pub struct PageHeader {
    title: SharedString,
    badges: SmallVec<[AnyElement; 2]>,
    meta: SmallVec<[AnyElement; 2]>,
    actions: SmallVec<[AnyElement; 2]>,
    tabs: SmallVec<[AnyElement; 1]>,
}

impl PageHeader {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            badges: SmallVec::new(),
            meta: SmallVec::new(),
            actions: SmallVec::new(),
            tabs: SmallVec::new(),
        }
    }

    pub fn badge(mut self, element: impl IntoElement) -> Self {
        self.badges.push(element.into_any_element());
        self
    }

    pub fn meta(mut self, element: impl IntoElement) -> Self {
        self.meta.push(element.into_any_element());
        self
    }

    pub fn action(mut self, element: impl IntoElement) -> Self {
        self.actions.push(element.into_any_element());
        self
    }

    pub fn tabs(mut self, element: impl IntoElement) -> Self {
        self.tabs.push(element.into_any_element());
        self
    }
}

impl RenderOnce for PageHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let has_badges = !self.badges.is_empty();
        let has_meta = !self.meta.is_empty();
        let has_actions = !self.actions.is_empty();
        let has_tabs = !self.tabs.is_empty();
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .pb_4()
            .border_b_1()
            .border_color(theme.colors.border)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .when(!self.title.is_empty(), |row| {
                                        row.child(
                                            div()
                                                .text_size(theme.text_size(TextSize::Xxl))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.colors.fg)
                                                .child(self.title),
                                        )
                                    })
                                    .when(has_badges, |row| row.children(self.badges)),
                            )
                            .when(has_meta, |col| {
                                col.child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_2()
                                        .text_size(theme.text_size(TextSize::Sm))
                                        .text_color(theme.colors.fg_muted)
                                        .children(self.meta),
                                )
                            }),
                    )
                    .when(has_actions, |row| {
                        row.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .children(self.actions),
                        )
                    }),
            )
            .when(has_tabs, |header| {
                header.child(div().w_full().children(self.tabs))
            })
    }
}

/// Horizontal search and filter bar with controls on the left and actions on the right.
#[derive(IntoElement, Default)]
pub struct FilterBar {
    controls: SmallVec<[AnyElement; 4]>,
    actions: SmallVec<[AnyElement; 2]>,
}

impl FilterBar {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn action(mut self, element: impl IntoElement) -> Self {
        self.actions.push(element.into_any_element());
        self
    }
}

impl ParentElement for FilterBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.controls.extend(elements);
    }
}

impl RenderOnce for FilterBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let has_actions = !self.actions.is_empty();
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(self.controls),
            )
            .when(has_actions, |bar| {
                bar.child(
                    div()
                        .flex()
                        .flex_none()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .children(self.actions),
                )
            })
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use crate::{buttons::Button, data_display::Badge, theme::Theme};
    use gpui::{Context, Render, TestAppContext};

    struct Host;

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    PageHeader::new("Deployments")
                        .badge(Badge::new("Live"))
                        .meta("Production cluster")
                        .action(Button::new("deploy", "Deploy").primary()),
                )
                .child(
                    FilterBar::new()
                        .child(Button::new("all", "All"))
                        .action(Button::new("reset", "Reset")),
                )
        }
    }

    #[gpui::test]
    fn page_header_and_filter_bar_render_slots(cx: &mut TestAppContext) {
        cx.update(Theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Host);
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
}
