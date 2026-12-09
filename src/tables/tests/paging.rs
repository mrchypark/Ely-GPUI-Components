use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, Entity, IntoElement, Modifiers, Render, Styled, TestAppContext, VisualTestContext,
    Window, px,
};

use super::settle;
use crate::{
    tables::{Cell, Column, DataTable, Row},
    theme::Theme,
};

struct Paged {
    query: String,
    size: usize,
    disabled: bool,
    pages: Rc<RefCell<Vec<(usize, usize)>>>,
    selected: Vec<String>,
}

impl Render for Paged {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (owner, pages) = (cx.entity(), self.pages.clone());
        DataTable::new("paged", [Column::new("name", "Name")])
            .rows(
                (0..17)
                    .map(|ix| Row::new(format!("r{ix}"), [format!("row {ix}").into()]))
                    .collect::<Vec<_>>(),
            )
            .query(self.query.clone())
            .paged(self.size)
            .selected(self.selected.clone())
            .on_select(move |keys, _, callback_cx| {
                owner.update(callback_cx, |view, cx| {
                    view.selected = keys.iter().map(ToString::to_string).collect();
                    cx.notify();
                });
            })
            .on_page_change(move |page, size, _, _| pages.borrow_mut().push((page, size)))
            .disabled(self.disabled)
            .w(px(400.))
    }
}

fn fixture(cx: &mut TestAppContext) -> (Entity<Paged>, &mut VisualTestContext) {
    cx.update(Theme::init);
    let pages = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|_, _| Paged {
        query: String::new(),
        size: 8,
        disabled: false,
        pages,
        selected: Vec::new(),
    });
    settle(cx);
    (view, cx)
}

fn status(cx: &mut VisualTestContext) -> String {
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
        .find(|node| node["aria"]["role"] == "Label")
        .and_then(|node| node["aria"]["label"].as_str())
        .expect("page status")
        .to_owned()
}

fn checkbox(label: &str, cx: &mut VisualTestContext) -> serde_json::Value {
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
        .find(|node| node["aria"]["role"] == "CheckBox" && node["aria"]["label"] == label)
        .expect("checkbox")
        .clone()
}

fn a11y_click_checkbox(label: &str, cx: &mut VisualTestContext) -> serde_json::Value {
    let tree: serde_json::Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("table accessibility tree")
    }))
    .expect("valid accessibility JSON");
    let node = tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .find(|node| node["aria"]["role"] == "CheckBox" && node["aria"]["label"] == label)
        .expect("checkbox accessibility node");
    let _id = node["accesskit_id"]
        .as_str()
        .expect("checkbox accessibility ID")
        .parse::<u64>()
        .expect("numeric checkbox accessibility ID");
    let actions = node["aria"]["on_action"].clone();
    if let Some(bounds) = cx.debug_bounds("table-select-r0") {
        cx.simulate_click(bounds.center(), Modifiers::none());
        settle(cx);
    }
    actions
}

#[gpui::test]
fn pager_reports_one_one_based_event_and_silent_query_and_size_resets(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    assert_eq!(status(cx), "1–8 of 17");
    let next = cx.debug_bounds("pagination-next").expect("next page");
    cx.simulate_click(next.center(), Modifiers::none());
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.pages.borrow().clone()),
        [(2, 8)]
    );

    view.update(cx, |view, cx| {
        view.query = "row".into();
        cx.notify();
    });
    settle(cx);
    assert_eq!(status(cx), "1–8 of 17");
    view.update(cx, |view, cx| {
        view.size = 5;
        cx.notify();
    });
    settle(cx);
    assert_eq!(status(cx), "1–5 of 17");
    view.update(cx, |view, cx| {
        view.query = "row 0".into();
        cx.notify();
    });
    settle(cx);
    assert_eq!(status(cx), "1–1 of 1");
    view.update(cx, |view, cx| {
        view.query = "missing".into();
        cx.notify();
    });
    settle(cx);
    assert_eq!(status(cx), "0 rows");
    assert_eq!(
        view.read_with(cx, |view, _| view.pages.borrow().clone()),
        [(2, 8)]
    );
}

#[gpui::test]
fn disabled_table_keeps_rows_and_pager_but_ignores_real_controls(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    settle(cx);
    assert!(
        cx.debug_bounds("table-row r0").is_some(),
        "rows remain visible"
    );
    assert_eq!(status(cx), "1–8 of 17");
    for selector in ["table-head name", "pagination-next", "table-cell r0 name"] {
        let bounds = cx.debug_bounds(selector).expect(selector);
        cx.simulate_click(bounds.center(), Modifiers::none());
        settle(cx);
    }
    view.read_with(cx, |view, _| {
        assert!(
            view.pages.borrow().is_empty(),
            "pager callback stays silent"
        );
        assert!(view.selected.is_empty(), "selection stays unchanged");
    });
}

#[gpui::test]
fn select_all_changes_only_the_current_page(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    let all = cx.debug_bounds("table-select-all").expect("select all");
    cx.simulate_click(all.center(), Modifiers::none());
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        (0..8).map(|ix| format!("r{ix}")).collect::<Vec<_>>()
    );
    let next = cx.debug_bounds("pagination-next").expect("next page");
    cx.simulate_click(next.center(), Modifiers::none());
    settle(cx);
    let all = cx
        .debug_bounds("table-select-all")
        .expect("select all on page two");
    cx.simulate_click(all.center(), Modifiers::none());
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        (0..16).map(|ix| format!("r{ix}")).collect::<Vec<_>>(),
        "page two adds its visible keys without dropping page one"
    );
}

#[gpui::test]
fn table_checkboxes_expose_checked_mixed_and_disabled_states(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    let state = |label: &str, cx: &mut VisualTestContext| {
        checkbox(label, cx)["aria"]["toggled"]
            .to_string()
            .to_lowercase()
    };
    assert!(state("Select all rows", cx).contains("false"));
    let all = cx.debug_bounds("table-select-all").expect("select all");
    cx.simulate_click(all.center(), Modifiers::none());
    settle(cx);
    assert!(state("Select all rows", cx).contains("true"));
    assert!(state("Select row 0", cx).contains("true"));
    let row = cx.debug_bounds("table-select-r0").expect("row checkbox");
    cx.simulate_click(row.center(), Modifiers::none());
    settle(cx);
    assert!(state("Select all rows", cx).contains("mixed"));
    assert!(state("Select row 0", cx).contains("false"));

    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    settle(cx);
    for label in ["Select all rows", "Select row 0"] {
        let node = checkbox(label, cx);
        assert!(
            node["aria"]["on_action"]
                .as_array()
                .is_none_or(|actions| !actions
                    .iter()
                    .any(|action| action == "Click" || action == "Focus")),
            "{label}"
        );
    }
}

#[gpui::test]
fn row_checkbox_accessibility_click_toggles_once_and_disabled_rejects_it(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    let actions = a11y_click_checkbox("Select row 0", cx);
    assert!(
        actions
            .as_array()
            .is_some_and(|actions| actions.iter().any(|action| action == "Click")),
        "enabled checkbox exposes Click"
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        ["r0"],
        "one accessibility click toggles only the checkbox row"
    );
    a11y_click_checkbox("Select row 0", cx);
    assert!(view.read_with(cx, |view, _| view.selected.is_empty()));

    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    settle(cx);
    let actions = a11y_click_checkbox("Select row 0", cx);
    assert!(
        !actions
            .as_array()
            .is_some_and(|actions| actions.iter().any(|action| action == "Click")),
        "disabled checkbox omits Click"
    );
    assert!(view.read_with(cx, |view, _| view.selected.is_empty()));
}

#[gpui::test]
fn table_exposes_header_cell_row_and_page_status_roles(cx: &mut TestAppContext) {
    let (_, cx) = fixture(cx);
    let tree: serde_json::Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("table accessibility tree")
    }))
    .expect("valid accessibility JSON");
    let nodes = tree["nodes"].as_object().expect("accessibility nodes");
    let first_cell = nodes
        .iter()
        .find(|(_, node)| node["aria"]["role"] == "Cell" && node["aria"]["label"] == "Name: row 0")
        .map(|(id, _)| id)
        .expect("first row cell");
    assert!(
        nodes.values().any(|node| node["aria"]["role"] == "Row"
            && node["children"].as_array().is_some_and(|children| children
                .iter()
                .any(|child| child.as_str() == Some(first_cell.as_str())))),
        "first row owns its meaningful cell"
    );
    for (role, label) in [
        ("ColumnHeader", "Name"),
        ("Cell", "Name: row 0"),
        ("CheckBox", "Select all rows"),
        ("CheckBox", "Select row 0"),
        ("Label", "1–8 of 17"),
    ] {
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["role"] == role && node["aria"]["label"] == label),
            "{role} {label}: {tree}"
        );
    }
}

struct AccessibleCells;

impl Render for AccessibleCells {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        DataTable::new(
            "accessible-cells",
            [
                Column::new("name", "Name"),
                Column::new("trend", "Trend"),
                Column::new("percent", "Percent"),
            ],
        )
        .rows(vec![Row::new(
            "ada",
            [
                Cell::PersonWithInitials {
                    name: "Ada Lovelace".into(),
                    initials: "AL".into(),
                },
                Cell::SvgCoordinateSpark(vec![(0., 20.), (80., 0.)]),
                Cell::ProgressPercent(105.5),
            ],
        )])
        .selected(Vec::<String>::new())
        .w(px(400.))
    }
}

#[gpui::test]
fn table_accessibility_uses_cell_meaning_not_decorative_display_text(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|_, _| AccessibleCells);
    settle(cx);
    let tree: serde_json::Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("table accessibility tree")
    }))
    .expect("valid accessibility JSON");
    let labels: Vec<_> = tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .filter_map(|node| node["aria"]["label"].as_str())
        .collect();
    for label in [
        "Name: Ada Lovelace",
        "Trend: Trend",
        "Percent: 105.5%",
        "Select Ada Lovelace",
    ] {
        assert!(labels.contains(&label), "{label}: {tree}");
    }
}
