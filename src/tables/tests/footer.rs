use gpui::{Context, IntoElement, Render, Styled, TestAppContext, Window, px};

use super::settle;
use crate::{
    tables::{Cell, Column, DataTable, Row},
    theme::Theme,
};

struct FooterTable;

impl Render for FooterTable {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        DataTable::new(
            "footer",
            [
                Column::new("name", "Name").width(gpui::rems(10.)),
                Column::new("hidden", "Hidden").width(gpui::rems(10.)),
                Column::new("total", "Total").width(gpui::rems(10.)),
            ],
        )
        .rows(vec![Row::new(
            "r0",
            ["Ada".into(), "secret".into(), "4".into()],
        )])
        .selected(Vec::<String>::new())
        .hidden(["hidden"])
        .footer_cells(vec![Cell::Empty, "Total".into(), "4".into()])
        .w(px(400.))
    }
}

#[gpui::test]
fn caller_footer_cells_follow_visible_body_columns_and_selection_spacer(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|_, _| FooterTable);
    settle(cx);

    for (key, body_selector, footer_selector) in [
        ("name", "table-cell r0 name", "table-footer name"),
        ("total", "table-cell r0 total", "table-footer total"),
    ] {
        let body = cx.debug_bounds(body_selector).expect("visible body cell");
        let footer = cx
            .debug_bounds(footer_selector)
            .expect("visible footer cell");
        assert_eq!(
            body.origin.x, footer.origin.x,
            "{key} starts with its body column"
        );
        assert_eq!(
            body.size.width, footer.size.width,
            "{key} keeps its body width"
        );
    }
    assert!(cx.debug_bounds("table-footer hidden").is_none());
}
