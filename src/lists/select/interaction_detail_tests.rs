use gpui::{
    Context, Entity, IntoElement, Modifiers, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, px,
};

use super::super::{ListItem, SelectableList};
use crate::theme::Theme;

const KEYS: [&str; 4] = ["a", "b", "c", "d"];

struct RenderHost {
    selected: Vec<SharedString>,
    detail: Vec<(Option<SharedString>, Vec<SharedString>)>,
    activated: Vec<SharedString>,
    root_disabled: bool,
    row_disabled: Option<&'static str>,
    activate_on_click: bool,
}

impl Render for RenderHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (selection_owner, detail_owner, activation_owner) =
            (cx.entity(), cx.entity(), cx.entity());
        let list = KEYS.into_iter().fold(
            SelectableList::new("interaction-detail")
                .multiple()
                .disabled(self.root_disabled),
            |list, key| {
                list.row(
                    key,
                    ListItem::new(key, key).disabled(self.row_disabled == Some(key)),
                )
            },
        );
        let list = if self.activate_on_click {
            list.activate_on_click()
        } else {
            list
        };
        list.selected(self.selected.clone())
            .on_change(move |selected, _, cx| {
                selection_owner.update(cx, |host, cx| {
                    host.selected = selected.to_vec();
                    cx.notify();
                });
            })
            .on_change_detail(move |key, selected, _, cx| {
                detail_owner.update(cx, |host, _| {
                    host.detail.push((key.cloned(), selected.to_vec()));
                });
            })
            .on_activate(move |key, _, cx| {
                activation_owner.update(cx, |host, _| host.activated.push(key.clone()));
            })
            .w(px(240.))
            .h(px(240.))
    }
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
    }
    cx.run_until_parked();
}

fn host_with_activation<'a>(
    cx: &'a mut TestAppContext,
    root_disabled: bool,
    row_disabled: Option<&'static str>,
    touch: bool,
    activate_on_click: bool,
) -> (Entity<RenderHost>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        crate::init_for_tests(cx);
        Theme::update(cx, |theme| theme.touch_mode = touch);
    });
    let (host, cx) = cx.add_window_view(|_, _| RenderHost {
        selected: Vec::new(),
        detail: Vec::new(),
        activated: Vec::new(),
        root_disabled,
        row_disabled,
        activate_on_click,
    });
    settle(cx);
    (host, cx)
}

fn host<'a>(
    cx: &'a mut TestAppContext,
    root_disabled: bool,
    row_disabled: Option<&'static str>,
) -> (Entity<RenderHost>, &'a mut VisualTestContext) {
    host_with_activation(cx, root_disabled, row_disabled, false, false)
}

fn click(key: &str, modifiers: Modifiers, cx: &mut VisualTestContext) {
    let (plain, selected) = match key {
        "a" => ("list-item-a", "item-selected-a"),
        "b" => ("list-item-b", "item-selected-b"),
        "c" => ("list-item-c", "item-selected-c"),
        "d" => ("list-item-d", "item-selected-d"),
        _ => panic!("unknown test row {key}"),
    };
    let target = cx
        .debug_bounds(plain)
        .or_else(|| cx.debug_bounds(selected))
        .expect("list item target in either selection state");
    cx.simulate_click(target.center(), modifiers);
    settle(cx);
}

fn detail(
    host: &Entity<RenderHost>,
    cx: &mut VisualTestContext,
) -> Vec<(Option<String>, Vec<String>)> {
    host.read_with(cx, |host, _| {
        host.detail
            .iter()
            .map(|(key, selected)| {
                (
                    key.as_ref().map(ToString::to_string),
                    selected.iter().map(ToString::to_string).collect(),
                )
            })
            .collect()
    })
}

fn selected(host: &Entity<RenderHost>, cx: &mut VisualTestContext) -> Vec<String> {
    host.read_with(cx, |host, _| {
        host.selected.iter().map(ToString::to_string).collect()
    })
}

fn activated(host: &Entity<RenderHost>, cx: &mut VisualTestContext) -> Vec<String> {
    host.read_with(cx, |host, _| {
        host.activated.iter().map(ToString::to_string).collect()
    })
}

fn enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").expect("enter key"),
    });
    settle(cx);
}

fn double_press(key: &str, cx: &mut VisualTestContext) {
    let (plain, selected) = match key {
        "a" => ("list-item-a", "item-selected-a"),
        "b" => ("list-item-b", "item-selected-b"),
        "c" => ("list-item-c", "item-selected-c"),
        "d" => ("list-item-d", "item-selected-d"),
        _ => panic!("unknown test row {key}"),
    };
    let target = cx
        .debug_bounds(plain)
        .or_else(|| cx.debug_bounds(selected))
        .expect("list item target")
        .center();
    cx.simulate_event(gpui::MouseDownEvent {
        button: gpui::MouseButton::Left,
        position: target,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        button: gpui::MouseButton::Left,
        position: target,
        modifiers: Modifiers::none(),
        click_count: 2,
    });
    settle(cx);
}

#[gpui::test]
fn detail_reports_the_actual_trigger_for_pointer_range_and_select_all(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, false, None);
    click("a", Modifiers::none(), cx);
    click(
        "c",
        Modifiers {
            shift: true,
            ..Modifiers::none()
        },
        cx,
    );
    click(
        "b",
        Modifiers {
            platform: true,
            ..Modifiers::none()
        },
        cx,
    );
    click(
        "b",
        Modifiers {
            platform: true,
            ..Modifiers::none()
        },
        cx,
    );
    cx.simulate_keystrokes("cmd-a");
    settle(cx);
    cx.simulate_keystrokes("down");
    settle(cx);

    assert_eq!(
        detail(&host, cx),
        [
            (Some("a".into()), vec!["a".into()]),
            (Some("c".into()), vec!["a".into(), "b".into(), "c".into()]),
            (Some("b".into()), vec!["a".into(), "c".into()]),
            (Some("b".into()), vec!["a".into(), "b".into(), "c".into()]),
            (None, vec!["a".into(), "b".into(), "c".into(), "d".into()]),
            (Some("c".into()), vec!["c".into()]),
        ]
    );
    assert_eq!(selected(&host, cx), ["c"]);
}

#[gpui::test]
fn detail_stays_inert_for_a_root_disabled_list(cx: &mut TestAppContext) {
    let (root_disabled, cx) = host(cx, true, None);
    click("a", Modifiers::none(), cx);
    cx.simulate_keystrokes("cmd-a");
    settle(cx);
    assert!(detail(&root_disabled, cx).is_empty());
    assert!(selected(&root_disabled, cx).is_empty());
}

#[gpui::test]
fn detail_stays_inert_for_a_disabled_row(cx: &mut TestAppContext) {
    let (row_disabled, cx) = host(cx, false, Some("b"));
    click("b", Modifiers::none(), cx);
    assert!(detail(&row_disabled, cx).is_empty());
    assert!(selected(&row_disabled, cx).is_empty());
}

#[gpui::test]
fn activate_on_click_activates_once_in_touch_and_desktop_modes(cx: &mut TestAppContext) {
    for touch in [false, true] {
        let (host, cx) = host_with_activation(cx, false, None, touch, true);
        click("a", Modifiers::none(), cx);
        assert_eq!(activated(&host, cx), ["a"]);
        enter(cx);
        assert_eq!(activated(&host, cx), ["a", "a"]);
    }
}

#[gpui::test]
fn default_desktop_activation_keeps_double_press_and_enter_only(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, false, None);
    click("a", Modifiers::none(), cx);
    assert!(activated(&host, cx).is_empty());
    double_press("a", cx);
    enter(cx);
    assert_eq!(activated(&host, cx), ["a", "a"]);
}
