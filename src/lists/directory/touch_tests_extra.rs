use super::*;

#[gpui::test]
fn touch_listing_uses_caller_keys_for_duplicate_labels_across_sort_and_open(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx, true);
    view.update(cx, |host, cx| {
        host.entries = vec![
            DirEntry::file("Draft", 20, jiff::Timestamp::from_second(20).unwrap())
                .value("draft-alpha"),
            DirEntry::file("Draft", 10, jiff::Timestamp::from_second(10).unwrap())
                .value("draft-beta"),
        ];
        cx.notify();
    });
    settle(cx);

    tap("directory-entry-draft-beta", false, cx);
    tap("directory-sort-Modified", true, cx);
    tap("directory-open", true, cx);

    view.read_with(cx, |host, _| {
        assert_eq!(host.selected_calls, [SharedString::from("draft-beta")]);
        assert_eq!(host.opened.len(), 1);
        assert_eq!(host.opened[0].name().as_ref(), "Draft");
        assert_eq!(host.opened[0].key().as_ref(), "draft-beta");
    });
}

fn assert_row_order(cx: &mut VisualTestContext, names: &[&str]) {
    for pair in names.windows(2) {
        let selector = |key: &str| match key {
            "a" => "directory-entry-a",
            "b" => "directory-entry-b",
            "z" => "directory-entry-z",
            _ => panic!("unknown test row {key}"),
        };
        let first = cx.debug_bounds(selector(pair[0])).unwrap();
        let second = cx.debug_bounds(selector(pair[1])).unwrap();
        assert!(
            first.top() < second.top(),
            "expected {names:?}: {first:?}, {second:?}"
        );
    }
}

#[gpui::test]
fn file_explorer_sort_keeps_the_default_two_state_cycle_and_reports_each_change(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx, true);
    view.update(cx, |host, cx| {
        host.entries = vec![
            DirEntry::file("b", 1, jiff::Timestamp::from_second(1).unwrap()),
            DirEntry::file("a", 2, jiff::Timestamp::from_second(2).unwrap()),
        ];
        cx.notify();
    });
    settle(cx);

    tap("directory-sort-Name", true, cx);
    assert_row_order(cx, &["b", "a"]);
    tap("directory-sort-Name", true, cx);
    assert_row_order(cx, &["a", "b"]);
    view.read_with(cx, |host, _| {
        assert_eq!(
            host.sort_calls,
            [
                (
                    DirectorySortColumn::Name,
                    DirectorySort::Descending(DirectorySortColumn::Name),
                ),
                (
                    DirectorySortColumn::Name,
                    DirectorySort::Ascending(DirectorySortColumn::Name),
                ),
            ]
        );
    });
}

#[gpui::test]
fn data_directory_restores_original_order_after_descending_and_keeps_selected_identity(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture_with_sort(
        cx,
        true,
        DirectorySort::Original,
        DirectorySortPolicy::RestoreOriginal,
    );
    view.update(cx, |host, cx| {
        host.entries = vec![
            DirEntry::file("b", 1, jiff::Timestamp::from_second(1).unwrap()),
            DirEntry::folder("z", jiff::Timestamp::from_second(2).unwrap()),
            DirEntry::file("a", 2, jiff::Timestamp::from_second(3).unwrap()),
        ];
        cx.notify();
    });
    settle(cx);
    assert_row_order(cx, &["b", "z", "a"]);
    tap("directory-entry-b", false, cx);

    tap("directory-sort-Modified", true, cx);
    assert_row_order(cx, &["z", "b", "a"]);
    tap("directory-sort-Modified", true, cx);
    assert_row_order(cx, &["z", "a", "b"]);
    tap("directory-sort-Modified", true, cx);
    assert_row_order(cx, &["b", "z", "a"]);
    tap("directory-open", true, cx);

    view.read_with(cx, |host, _| {
        assert_eq!(host.selected_calls, [SharedString::from("b")]);
        assert_eq!(host.opened.len(), 1);
        assert_eq!(host.opened[0].key().as_ref(), "b");
        assert_eq!(
            host.sort_calls,
            [
                (
                    DirectorySortColumn::Modified,
                    DirectorySort::Ascending(DirectorySortColumn::Modified),
                ),
                (
                    DirectorySortColumn::Modified,
                    DirectorySort::Descending(DirectorySortColumn::Modified),
                ),
                (DirectorySortColumn::Modified, DirectorySort::Original),
            ]
        );
    });
}

#[gpui::test]
fn touch_sort_controls_expose_disabled_accessibility_and_keep_order_inert(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx, true);
    for disabled in [false, true] {
        view.update(cx, |host, cx| {
            host.disabled = disabled;
            cx.notify();
        });
        settle(cx);
        let tree: serde_json::Value =
            serde_json::from_str(&cx.update(|window, _| window.debug_a11y_tree_json().unwrap()))
                .unwrap();
        for label in ["Sort by Name", "Sort by Size", "Sort by Modified"] {
            let node = tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .find(|node| node["aria"]["label"] == label)
                .expect("all three native sort buttons remain visible");
            let has_click = node["aria"]["on_action"]
                .as_array()
                .is_some_and(|actions| actions.iter().any(|action| action == "Click"));
            assert_eq!(has_click, !disabled);
            assert_eq!(node["aria"]["role"], "Button");
        }
        let before = cx.debug_bounds("directory-entry-a").unwrap().top();
        tap("directory-sort-Name", true, cx);
        let after = cx.debug_bounds("directory-entry-a").unwrap().top();
        assert_eq!(before == after, disabled);
    }
}
#[gpui::test]
fn missing_callback_stale_selection_and_empty_entries_disable_open(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx, true);
    tap("directory-entry-a", false, cx);
    view.update(cx, |host, cx| {
        host.enabled = false;
        cx.notify();
    });
    settle(cx);
    tap("directory-open", true, cx);
    view.update(cx, |host, cx| {
        host.enabled = true;
        host.entries.retain(|entry| entry.name().as_ref() != "a");
        cx.notify();
    });
    settle(cx);
    tap("directory-open", true, cx);
    view.update(cx, |host, cx| {
        host.entries.clear();
        cx.notify();
    });
    settle(cx);
    tap("directory-open", true, cx);
    view.read_with(cx, |host, _| {
        assert!(host.opened.is_empty());
        assert_eq!(host.selected_calls.len(), 1);
    });
}

fn double_press(selector: &'static str, cx: &mut VisualTestContext) {
    let position = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_event(gpui::MouseDownEvent {
        button: gpui::MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        button: gpui::MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 2,
    });
    settle(cx);
}

fn enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    settle(cx);
}

fn space(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("space");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("space").unwrap(),
    });
    settle(cx);
}

#[gpui::test]
fn tabbable_list_item_uses_builtin_keyboard_clicks_and_releases_focus_when_disabled(
    cx: &mut TestAppContext,
) {
    let (view, cx) = tabbable_item(cx);
    let root = view.read_with(cx, |host, _| host.root.clone());
    cx.update(|window, cx| window.focus(&root, cx));
    settle(cx);
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert!(
        cx.update(|window, cx| window.focused(cx).is_some() && !root.is_focused(window)),
        "the opted-in row is the Tab stop"
    );

    enter(cx);
    space(cx);
    view.read_with(cx, |host, _| assert_eq!(host.activations, 2));

    view.update(cx, |host, cx| {
        host.disabled = true;
        cx.notify();
    });
    settle(cx);
    assert!(
        cx.update(|window, _| root.is_focused(window)),
        "disabling the focused row hands focus back to the scope"
    );
    enter(cx);
    space(cx);
    view.read_with(cx, |host, _| assert_eq!(host.activations, 2));
}

#[gpui::test]
fn touch_open_on_click_activates_once_per_gesture_without_the_open_button(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx, true);
    view.update(cx, |host, cx| {
        host.open_on_click = true;
        cx.notify();
    });
    settle(cx);
    assert!(cx.debug_bounds("directory-open").is_none());

    tap("directory-entry-a", false, cx);
    tap("directory-entry-a", false, cx);
    cx.simulate_keystrokes("down");
    settle(cx);
    view.read_with(cx, |host, _| assert_eq!(host.opened.len(), 2));
    enter(cx);
    double_press("directory-entry-a", cx);

    view.read_with(cx, |host, _| {
        assert_eq!(
            host.opened
                .iter()
                .map(|entry| entry.key().as_ref())
                .collect::<Vec<_>>(),
            ["a", "a", "b", "a"]
        );
        assert_eq!(host.selected, Some(SharedString::from("a")));
    });
}

#[gpui::test]
fn disabled_touch_open_on_click_keeps_selection_and_activation_inert(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx, true);
    view.update(cx, |host, cx| {
        host.disabled = true;
        host.open_on_click = true;
        cx.notify();
    });
    settle(cx);
    assert!(cx.debug_bounds("directory-open").is_none());
    tap("directory-entry-a", false, cx);
    enter(cx);

    view.read_with(cx, |host, _| {
        assert!(host.selected_calls.is_empty());
        assert!(host.opened.is_empty());
    });
}

#[gpui::test]
fn desktop_double_click_and_enter_still_activate_without_touch_button(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx, false);
    assert!(cx.debug_bounds("directory-open").is_none());
    tap("directory-entry-a", false, cx);
    view.read_with(cx, |host, _| assert!(host.opened.is_empty()));
    let position = cx.debug_bounds("directory-entry-a").unwrap().center();
    cx.simulate_event(gpui::MouseDownEvent {
        button: gpui::MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        button: gpui::MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 2,
    });
    settle(cx);
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    settle(cx);
    view.read_with(cx, |host, _| {
        assert_eq!(
            host.opened
                .iter()
                .map(|entry| entry.name().as_ref())
                .collect::<Vec<_>>(),
            ["a", "a"]
        );
    });
}
