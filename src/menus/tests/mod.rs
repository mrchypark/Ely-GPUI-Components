use gpui::{
    App, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, KeyUpEvent, Keystroke,
    Modifiers, MouseButton, ParentElement, Pixels, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use std::time::Duration;
use std::{cell::RefCell, rc::Rc};

mod disabled_hosts;
mod more;
mod overlay;
mod scroll;

use super::{ContextMenu, DropdownMenu, Menu, MenuDismiss, MenuItem, SearchableMenu};
use crate::{primitives::FocusScope, theme::Theme};

struct DisabledMenuHost {
    disabled: bool,
    overflow: bool,
    calls: usize,
    outside: Option<FocusHandle>,
}

impl Render for DisabledMenuHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        let menu = Menu::new().item(MenuItem::new("Perform action").on_click(move |_, cx| {
            owner.update(cx, |view, _| view.calls += 1);
        }));
        let trigger = if self.overflow {
            super::OverflowMenu::new("disabled-menu", menu)
                .disabled(self.disabled)
                .into_any_element()
        } else {
            DropdownMenu::new("disabled-menu", "Run", menu)
                .disabled(self.disabled)
                .into_any_element()
        };
        div()
            .size_full()
            .child(trigger)
            .when_some(self.outside.as_ref(), |body, focus| {
                body.child(
                    crate::buttons::Button::new("outside-menu", "Outside").focus_handle(focus),
                )
            })
    }
}

#[gpui::test]
fn disabling_menu_hosts_closes_open_menus_and_removes_focus(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    for overflow in [false, true] {
        let (view, vcx) = cx.add_window_view(|_, _| DisabledMenuHost {
            disabled: false,
            overflow,
            calls: 0,
            outside: None,
        });
        vcx.update(|window, cx| {
            window.activate_window();
            window.focus_next(cx);
        });
        press("enter", vcx);
        assert!(vcx.debug_bounds("menu-row-Perform action").is_some());
        view.update(vcx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        settle(vcx);
        assert!(vcx.debug_bounds("menu-row-Perform action").is_none());
        assert!(vcx.update(|window, cx| window.focused(cx)).is_none());
        press("enter", vcx);
        assert!(vcx.debug_bounds("menu-row-Perform action").is_none());
        let tree: serde_json::Value =
            serde_json::from_str(&vcx.update(|window, _| window.debug_a11y_tree_json().unwrap()))
                .unwrap();
        let label = if overflow { "More" } else { "Run" };
        assert!(tree["nodes"].as_object().unwrap().values().any(|node| {
            node["aria"]["label"] == label
                && !node["aria"]["on_action"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|action| action == "Click" || action == "Focus")
        }));
        view.update(vcx, |view, cx| {
            view.disabled = false;
            cx.notify();
        });
        settle(vcx);
        vcx.update(|window, cx| window.focus_next(cx));
        press("enter", vcx);
        let row = vcx.debug_bounds("menu-row-Perform action").unwrap();
        vcx.simulate_click(row.center(), Modifiers::none());
        settle(vcx);
        assert_eq!(view.read_with(vcx, |view, _| view.calls), 1);
    }
}

#[gpui::test]
fn disabling_an_open_menu_preserves_focus_already_moved_outside(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    for overflow in [false, true] {
        let (view, vcx) = cx.add_window_view(|_, cx| DisabledMenuHost {
            disabled: false,
            overflow,
            calls: 0,
            outside: Some(cx.focus_handle()),
        });
        vcx.update(|window, cx| {
            window.activate_window();
            window.focus_next(cx);
        });
        press("enter", vcx);
        assert!(vcx.debug_bounds("menu-row-Perform action").is_some());
        let outside = view.read_with(vcx, |view, _| view.outside.clone().unwrap());
        vcx.update(|window, cx| {
            window.focus(&outside, cx);
            view.update(cx, |view, cx| {
                view.disabled = true;
                cx.notify();
            });
        });
        settle(vcx);
        assert!(vcx.debug_bounds("menu-row-Perform action").is_none());
        assert!(vcx.update(|window, _| outside.is_focused(window)));
    }
}

/// What the rows did, and the state the check and radio rows show.
struct Desk {
    root: FocusHandle,
    ran: Vec<SharedString>,
    wrap: bool,
    theme: SharedString,
    view_rows: bool,
    enters_above: usize,
    shift: bool,
    asked: Option<(u64, gpui::Point<gpui::Pixels>)>,
}

impl Desk {
    fn menu(&self, cx: &mut Context<Self>) -> Menu {
        let run = |name: &'static str| {
            let view = cx.entity();
            move |_: &mut Window, cx: &mut App| {
                view.update(cx, |desk, cx| {
                    desk.ran.push(name.into());
                    cx.notify();
                })
            }
        };
        let (wrap, light, dark) = (cx.entity(), cx.entity(), cx.entity());
        let theme = Menu::new()
            .item(
                MenuItem::radio("Light", self.theme == "light")
                    .on_click(move |_, cx| light.update(cx, |desk, _| desk.theme = "light".into())),
            )
            .item(
                MenuItem::radio("Dark", self.theme == "dark")
                    .on_click(move |_, cx| dark.update(cx, |desk, _| desk.theme = "dark".into())),
            );
        let edit = Menu::new()
            .item(
                MenuItem::new("Cut")
                    .keys("secondary-shift-x")
                    .on_click(run("cut")),
            )
            .item(MenuItem::new("Copy").disabled(true).on_click(run("copy")))
            .item(MenuItem::new("Paste").on_click(run("paste")));
        if !self.view_rows {
            return edit;
        }
        edit.group(
            "View",
            [
                MenuItem::check("Word wrap", self.wrap)
                    .on_click(move |_, cx| wrap.update(cx, |desk, _| desk.wrap = !desk.wrap)),
                MenuItem::submenu("Theme", theme),
            ],
        )
    }
}

impl Render for Desk {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu(cx);
        let above = cx.entity();
        div()
            .size_full()
            .on_key_down(move |event, _, cx| {
                if event.keystroke.key == "enter" {
                    above.update(cx, |desk, _| desk.enters_above += 1);
                }
            })
            .child(
                FocusScope::new(&self.root)
                    .size_full()
                    .when(self.shift, |scope| scope.child(div().h(px(80.0))))
                    .child(DropdownMenu::new("edit", "Edit", menu.clone()))
                    .child(
                        ContextMenu::new("area", menu.clone())
                            .child(div().w(px(200.0)).h(px(120.0))),
                    )
                    .child(SearchableMenu::new("find", "Find", menu.clone()))
                    .child(
                        ContextMenu::new("late", menu).manual(self.asked).child(
                            div()
                                .debug_selector(|| "late".into())
                                .w(px(200.0))
                                .h(px(40.0)),
                        ),
                    ),
            )
    }
}

pub(super) fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// Presses and releases `key`, with a frame in between as on a real keyboard.
pub(super) fn press(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    settle(cx);
    let os = cx.update(|_, cx| cx.platform_info().os);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse_with_os(key, os).expect("a key"),
    });
    settle(cx);
}

fn desk(cx: &mut TestAppContext) -> (gpui::Entity<Desk>, &mut VisualTestContext) {
    cx.update(|cx| {
        Theme::init(cx);
        crate::forms::bind_keys(cx);
    });
    let (view, cx) = cx.add_window_view(|_, cx| Desk {
        root: cx.focus_handle(),
        ran: Vec::new(),
        wrap: false,
        theme: "light".into(),
        view_rows: true,
        enters_above: 0,
        shift: false,
        asked: None,
    });
    settle(cx);
    (view, cx)
}

/// The same desk with touch mode on, where a long press opens the context menu.
fn touch_desk(cx: &mut TestAppContext) -> (gpui::Entity<Desk>, &mut VisualTestContext) {
    cx.update(|cx| {
        Theme::init(cx);
        crate::forms::bind_keys(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (view, cx) = cx.add_window_view(|_, cx| Desk {
        root: cx.focus_handle(),
        ran: Vec::new(),
        wrap: false,
        theme: "light".into(),
        view_rows: true,
        enters_above: 0,
        shift: false,
        asked: None,
    });
    settle(cx);
    (view, cx)
}

fn ran(view: &gpui::Entity<Desk>, cx: &mut VisualTestContext) -> Vec<SharedString> {
    view.read_with(cx, |desk, _| desk.ran.clone())
}

fn click(x: f32, y: f32, cx: &mut VisualTestContext) {
    let at = point(px(x), px(y));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

#[gpui::test]
fn the_keyboard_opens_walks_past_disabled_rows_and_runs(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["paste"]);
    press("down", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["paste"], "the release left the menu shut");
}

#[gpui::test]
fn touch_menu_gives_long_key_hint_space_back_to_the_action(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.simulate_resize(size(px(220.), px(640.)));
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    assert!(cx.debug_bounds("menu-key-hint").is_some());

    cx.update(|_, cx| Theme::update(cx, |theme| theme.touch_mode = true));
    settle(cx);
    assert!(cx.debug_bounds("menu-key-hint").is_none());
    let row = cx
        .debug_bounds("menu-row-Cut")
        .expect("touch action stays visible");
    cx.simulate_click(row.center(), Modifiers::none());
    settle(cx);
    assert_eq!(ran(&view, cx), ["cut"]);
}

#[gpui::test]
fn submenus_open_right_and_close_left(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    press("up", cx);
    press("right", cx);
    press("down", cx);
    press("left", cx);
    press("right", cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(view.read_with(cx, |desk, _| desk.theme.clone()), "dark");
}

#[gpui::test]
fn a_check_row_reports_to_its_owner(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    press("up", cx);
    press("up", cx);
    press("enter", cx);
    assert!(view.read_with(cx, |desk, _| desk.wrap));
}

#[gpui::test]
fn escape_backs_out_one_level_then_closes(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    press("up", cx);
    press("right", cx);
    press("escape", cx);
    press("up", cx);
    press("enter", cx);
    assert!(
        view.read_with(cx, |desk, _| desk.wrap),
        "one escape left the root open"
    );
    press("enter", cx);
    press("escape", cx);
    press("down", cx);
    press("enter", cx);
    assert!(
        ran(&view, cx).is_empty(),
        "the second escape closed the menu"
    );
}

mod observers;

mod context_menu;
