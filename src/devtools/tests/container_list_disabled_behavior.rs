use gpui::{AnyElement, App, Entity, IntoElement, TestAppContext, Window};
use serde_json::Value;

use super::{Bench, bench, said, say, tab, tap};
use crate::devtools::{Container, ContainerList, ContainerState};

fn container(key: &str) -> Container {
    Container {
        key: key.into(),
        name: key.into(),
        image: "img".into(),
        state: ContainerState::Running,
        ports: Vec::new(),
        cpu: 0.0,
        memory: 0,
    }
}

fn disabled(_: &Bench, _: &mut Window, _: &mut App, owner: Entity<Bench>) -> AnyElement {
    ContainerList::new("disabled-containers", [container("web")])
        .disabled(true)
        .on_toggle(move |key, _, cx| say(&owner, format!("toggle {key}"), cx))
        .into_any_element()
}

#[gpui::test]
fn disabled_container_controls_do_not_activate(cx: &mut TestAppContext) {
    let (host, cx) = bench(disabled, cx);
    tab(2, cx);
    tap("space", cx);
    assert!(
        said(&host, cx).is_empty(),
        "disabled control must not mutate local test state"
    );
    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("a tree was captured")),
    )
    .expect("accessibility tree JSON");
    let stop = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|node| node["aria"]["label"] == "Stop")
        .unwrap_or_else(|| panic!("disabled Stop action must remain accessible: {tree}"));
    assert!(
        !stop["aria"]["on_action"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|action| action == "Click" || action == "Focus"),
        "disabled action semantics: {stop}"
    );
}

fn enabled(_: &Bench, _: &mut Window, _: &mut App, owner: Entity<Bench>) -> AnyElement {
    ContainerList::new("enabled-containers", [container("web")])
        .on_toggle(move |key, _, cx| say(&owner, format!("toggle {key}"), cx))
        .into_any_element()
}

#[gpui::test]
fn enabled_container_control_still_activates(cx: &mut TestAppContext) {
    let (host, cx) = bench(enabled, cx);
    tab(2, cx);
    tap("space", cx);
    assert_eq!(said(&host, cx), ["toggle web"]);
}
