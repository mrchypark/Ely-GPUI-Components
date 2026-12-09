use super::GroupedList;
use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window,
    div, px, size,
};
use serde_json::Value;

struct Headers;

impl Render for Headers {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(320.)).h(px(240.)).child(
            GroupedList::new("groups")
                .group("Favorites", [div().child("One")])
                .group("", [div().child("Unlabelled")]),
        )
    }
}

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

#[gpui::test]
fn non_empty_group_headers_are_named_headings_without_naming_empty_headers(
    cx: &mut TestAppContext,
) {
    cx.update(crate::init_for_tests);
    let (_, cx) = cx.add_window_view(|_, _| Headers);
    cx.simulate_resize(size(px(390.), px(844.)));
    settle(cx);

    assert!(cx.debug_bounds("grouped-header-0").is_some());
    let tree: Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("grouped-list accessibility tree")
    }))
    .expect("valid accessibility JSON");
    let nodes = tree["nodes"].as_object().expect("accessibility nodes");
    assert!(
        nodes.values().any(|node| {
            node["aria"]["role"] == "Heading" && node["aria"]["label"] == "Favorites"
        })
    );
    assert!(
        !nodes.values().any(|node| {
            node["aria"]["role"] == "Heading" && node["aria"]["label"] == "Group 2"
        })
    );
}
