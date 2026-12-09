use gpui::{AnyElement, App, Entity, IntoElement, TestAppContext, Window};
use serde_json::Value;

use super::{Bench, bench, said, say, tab, tap};
use crate::devtools::{Connection, ConnectionManager, Engine};

fn manager(
    disabled: bool,
    _: &Bench,
    _: &mut Window,
    _: &mut App,
    owner: Entity<Bench>,
) -> AnyElement {
    let mut connection = Connection::new("primary", "Primary", Engine::Postgres);
    connection.host = "db.example".into();
    let selected = owner.clone();
    let opened = owner.clone();
    let edited = owner.clone();
    let removed = owner.clone();
    ConnectionManager::new("connections", [connection])
        .disabled(disabled)
        .on_select(move |key, _, cx| say(&selected, format!("select {key}"), cx))
        .on_open(move |key, _, cx| say(&opened, format!("open {key}"), cx))
        .on_edit(move |key, _, cx| say(&edited, format!("edit {key}"), cx))
        .on_remove(move |key, _, cx| say(&removed, format!("remove {key}"), cx))
        .into_any_element()
}

#[gpui::test]
fn disabled_connection_manager_is_inert_and_exposes_unavailable_state(cx: &mut TestAppContext) {
    let (host, cx) = bench(|b, w, a, owner| manager(true, b, w, a, owner), cx);
    tab(2, cx);
    tap("enter", cx);
    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("a tree was captured")),
    )
    .expect("accessibility tree JSON");
    let controls: Vec<_> = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .filter(|node| {
            ["Edit", "Remove"]
                .iter()
                .any(|label| node["aria"]["label"] == *label)
        })
        .collect();
    assert!(
        !controls.is_empty(),
        "disabled connection actions remain accessible: {tree}"
    );
    assert!(
        controls.iter().all(|node| {
            !node["aria"]["on_action"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|action| action == "Click" || action == "Focus")
        }),
        "disabled connection action semantics: {controls:?}"
    );
    assert!(
        said(&host, cx).is_empty(),
        "disabled manager must not change local selection or emit actions"
    );
}

#[gpui::test]
fn enabled_connection_manager_calibrates_row_open(cx: &mut TestAppContext) {
    let (host, cx) = bench(|b, w, a, owner| manager(false, b, w, a, owner), cx);
    tab(2, cx);
    tap("enter", cx);
    assert_eq!(said(&host, cx), ["open primary"]);
}
