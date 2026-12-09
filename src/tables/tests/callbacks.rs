use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, Entity, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, px,
};

use super::settle;
use crate::{
    tables::{Cell, Column, DataTable, FilterRule, Row, SortKey, Test},
    theme::Theme,
};

struct CallbackTable {
    controlled: bool,
    disabled: bool,
    sorts: Rc<RefCell<Vec<(String, bool)>>>,
    details: Rc<RefCell<Vec<(String, bool)>>>,
}

impl Render for CallbackTable {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (sorts, details) = (self.sorts.clone(), self.details.clone());
        let mut table = DataTable::new("callbacks", [Column::new("name", "Name")])
            .rows(vec![
                Row::new("z", [Cell::Text("Zulu".into())]),
                Row::new("a", [Cell::Text("Alpha".into())]),
                Row::new("m", [Cell::Text("Mike".into())]),
                Row::new("n", [Cell::Text("November".into())]),
            ])
            .paged(2)
            .detail(|key, _, _| gpui::div().child(key.clone()).into_any_element())
            .on_detail_change(move |key, open, _, _| {
                details.borrow_mut().push((key.to_string(), open));
            })
            .disabled(self.disabled)
            .w(px(400.));
        if self.controlled {
            table = table.on_sort_request(move |key, shift, _, _| {
                sorts.borrow_mut().push((key.to_string(), shift));
            });
        }
        table
    }
}

fn fixture(
    cx: &mut TestAppContext,
    controlled: bool,
    disabled: bool,
) -> (
    Entity<CallbackTable>,
    &mut VisualTestContext,
    Rc<RefCell<Vec<(String, bool)>>>,
    Rc<RefCell<Vec<(String, bool)>>>,
) {
    cx.update(Theme::init);
    let sorts = Rc::new(RefCell::new(Vec::new()));
    let details = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|_, _| CallbackTable {
        controlled,
        disabled,
        sorts: sorts.clone(),
        details: details.clone(),
    });
    settle(cx);
    (view, cx, sorts, details)
}

fn disclosure(label: &str, cx: &mut VisualTestContext) -> serde_json::Value {
    let tree: serde_json::Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("table accessibility tree")
    }))
    .expect("valid accessibility JSON");
    tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .find(|node| node["aria"]["role"] == "Button" && node["aria"]["label"] == label)
        .expect("detail disclosure button")
        .clone()
}

#[gpui::test]
fn no_sort_request_keeps_the_existing_local_header_sort(cx: &mut TestAppContext) {
    let (_, cx, sorts, _) = fixture(cx, false, false);
    let header = cx.debug_bounds("table-head name").expect("header");
    cx.simulate_click(header.center(), Modifiers::none());
    settle(cx);
    let alpha = cx.debug_bounds("table-row a").expect("sorted Alpha");
    let mike = cx.debug_bounds("table-row m").expect("sorted Mike");
    assert!(
        alpha.top() < mike.top(),
        "no callback keeps local ascending sort"
    );
    assert!(
        sorts.borrow().is_empty(),
        "no controlled callback is installed"
    );
}

#[gpui::test]
fn sort_request_reports_raw_key_and_shift_once_and_resets_the_page(cx: &mut TestAppContext) {
    let (_, cx, sorts, _) = fixture(cx, true, false);
    let next = cx.debug_bounds("pagination-next").expect("next page");
    cx.simulate_click(next.center(), Modifiers::none());
    settle(cx);
    assert!(
        cx.debug_bounds("table-row m").is_some(),
        "page two is visible"
    );

    let header = cx.debug_bounds("table-head name").expect("header");
    cx.simulate_click(
        header.center(),
        Modifiers {
            shift: true,
            ..Modifiers::none()
        },
    );
    settle(cx);
    assert_eq!(*sorts.borrow(), [("name".to_string(), true)]);
    assert!(
        cx.debug_bounds("table-row z").is_some(),
        "a controlled header request resets page zero"
    );
    assert!(
        cx.debug_bounds("table-row m").is_none(),
        "the prior page is no longer drawn"
    );
}

#[gpui::test]
fn detail_change_is_an_accessible_button_and_reports_each_toggle_once(cx: &mut TestAppContext) {
    let (_, cx, _, details) = fixture(cx, false, false);
    let label = "Expand details for z";
    let node = disclosure(label, cx);
    let _id = node["accesskit_id"]
        .as_str()
        .expect("disclosure accessibility ID")
        .parse::<u64>()
        .expect("numeric accessibility ID");
    assert!(
        node["aria"]["on_action"]
            .as_array()
            .is_some_and(|actions| actions.iter().any(|action| action == "Click"))
    );
    let expand = cx
        .debug_bounds("table-expand z")
        .expect("closed disclosure");
    cx.simulate_click(expand.center(), Modifiers::none());
    settle(cx);
    assert_eq!(*details.borrow(), [("z".to_string(), true)]);
    let expand = cx.debug_bounds("table-expand z").expect("open disclosure");
    cx.simulate_click(expand.center(), Modifiers::none());
    settle(cx);
    assert_eq!(
        *details.borrow(),
        [("z".to_string(), true), ("z".to_string(), false)]
    );
}

#[gpui::test]
fn disabled_detail_button_keeps_its_slot_and_rejects_callbacks(cx: &mut TestAppContext) {
    let (_, cx, sorts, details) = fixture(cx, true, true);
    let expand = cx
        .debug_bounds("table-expand z")
        .expect("disabled disclosure layout");
    let header = cx.debug_bounds("table-head name").expect("disabled header");
    let node = disclosure("Expand details for z", cx);
    assert!(node["aria"]["on_action"].as_array().is_none_or(|actions| {
        !actions
            .iter()
            .any(|action| action == "Click" || action == "Focus")
    }));
    cx.simulate_click(expand.center(), Modifiers::none());
    cx.simulate_click(header.center(), Modifiers::none());
    settle(cx);
    assert!(details.borrow().is_empty(), "disabled detail stays inert");
    assert!(sorts.borrow().is_empty(), "disabled header stays inert");
}

#[test]
fn sorted_row_keys_keeps_supplied_order_without_configured_sorts() {
    let keys = DataTable::new("sorted-keys-stable", [Column::new("name", "Name")])
        .rows(vec![
            Row::new("third", [Cell::Text("Gamma".into())]),
            Row::new("first", [Cell::Text("Alpha".into())]),
            Row::new("second", [Cell::Text("Beta".into())]),
        ])
        .sorted_row_keys();
    assert_eq!(keys, ["third", "first", "second"]);
}

#[test]
fn sorted_row_keys_uses_configured_natural_numeric_sort() {
    let keys = DataTable::new("sorted-keys-natural", [Column::new("name", "Name")])
        .rows(vec![
            Row::new("ten", [Cell::Text("Owner 10".into())]),
            Row::new("two", [Cell::Text("Owner 2".into())]),
        ])
        .sorts([SortKey {
            column: "name".into(),
            rising: true,
        }])
        .natural_text_sort(true)
        .sorted_row_keys();
    assert_eq!(keys, ["two", "ten"]);
}

#[test]
fn sorted_row_keys_ignores_query_filters_page_and_selection() {
    let keys = DataTable::new("sorted-keys-all", [Column::new("name", "Name")])
        .rows(vec![
            Row::new("visible", [Cell::Text("Visible".into())]),
            Row::new("hidden", [Cell::Text("Hidden".into())]),
        ])
        .query("Visible")
        .filters(
            [FilterRule {
                column: "name".into(),
                test: Test::Contains,
                value: "Visible".into(),
            }],
            false,
        )
        .paged(1)
        .selected(["visible"])
        .sorted_row_keys();
    assert_eq!(keys, ["visible", "hidden"]);
}
