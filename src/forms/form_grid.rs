use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, prelude::*,
};
use smallvec::SmallVec;

use crate::theme::ActiveTheme;

/// Structured 1- or 2-column form field grid with an optional right-aligned actions footer.
#[derive(IntoElement)]
pub struct FormGrid {
    columns: u16,
    fields: SmallVec<[AnyElement; 6]>,
    actions: SmallVec<[AnyElement; 2]>,
}

impl FormGrid {
    pub fn new() -> Self {
        Self {
            columns: 1,
            fields: SmallVec::new(),
            actions: SmallVec::new(),
        }
    }

    /// Number of field columns (`1` or `2`).
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.clamp(1, 2) as u16;
        self
    }

    pub fn action(mut self, element: impl IntoElement) -> Self {
        self.actions.push(element.into_any_element());
        self
    }
}

impl Default for FormGrid {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for FormGrid {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.fields.extend(elements);
    }
}

impl RenderOnce for FormGrid {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let has_actions = !self.actions.is_empty();
        let body = if self.columns > 1 {
            div()
                .w_full()
                .grid()
                .grid_cols(self.columns)
                .gap_4()
                .children(self.fields)
        } else {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_3()
                .children(self.fields)
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .child(body)
            .when(has_actions, |grid| {
                grid.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .pt_3()
                        .border_t_1()
                        .border_color(theme.colors.border)
                        .children(self.actions),
                )
            })
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use crate::{buttons::Button, theme::Theme};
    use gpui::{Context, Render, TestAppContext};

    struct Host;

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            FormGrid::new()
                .columns(2)
                .child("Name")
                .child("Email")
                .action(Button::new("save", "Save").primary())
        }
    }

    #[gpui::test]
    fn form_grid_renders_two_columns_and_actions(cx: &mut TestAppContext) {
        cx.update(Theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Host);
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
}
