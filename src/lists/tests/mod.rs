use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    Context, Entity, FocusHandle, InteractiveElement, IntoElement, Modifiers, MouseButton,
    ParentElement, Pixels, Point, Render, ScrollDelta, ScrollEvent, SharedString,
    StatefulInteractiveElement, Styled, TestAppContext, TouchPhase, VisualTestContext, Window, div,
    point, px, size,
};
use serde_json::Value;

use super::{
    DirEntry, DirectoryListing, InfiniteList, ListItem, Outline, SelectableList, SortableList,
    SwipeAction, SwipeableListItem, VirtualList,
};
use crate::{
    primitives::{FocusScope, IconName, Measure},
    theme::Theme,
};

mod keys;

fn setup(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.reduced_motion = true);
    });
}

/// Frames 2ms apart, past reduced motion's 1ms glides.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        std::thread::sleep(std::time::Duration::from_millis(2));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
}

const NAMES: [&str; 4] = ["a", "b", "c", "d"];

/// A multiple-choice list of four rows, one maybe disabled, maybe reversed, that keeps what it reports and what was opened.
struct Picks(
    Vec<SharedString>,
    Vec<SharedString>,
    Option<&'static str>,
    bool,
);

impl Render for Picks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (view, opened) = (cx.entity(), cx.entity());
        let names: Vec<&&str> = if self.3 {
            NAMES.iter().rev().collect()
        } else {
            NAMES.iter().collect()
        };
        names
            .into_iter()
            .fold(SelectableList::new("picks").multiple(), |list, name| {
                list.row(
                    *name,
                    ListItem::new(*name, *name).disabled(self.2 == Some(*name)),
                )
            })
            .selected(self.0.clone())
            .on_change(move |keys, _, cx| view.update(cx, |picks, _| picks.0 = keys.to_vec()))
            .on_activate(move |key, _, cx| opened.update(cx, |picks, _| picks.1.push(key.clone())))
            .w(px(240.0))
            .h(px(200.0))
    }
}

fn picks(view: &Entity<Picks>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |picks, _| {
        picks.0.iter().map(|key| key.to_string()).collect()
    })
}

/// Row `ix`'s left padding: rows are 32 tall with 2 between.
fn row(ix: usize) -> Point<Pixels> {
    point(px(6.0), px(16.0 + 34.0 * ix as f32))
}

#[gpui::test]
fn presses_pick_one_toggle_with_cmd_and_range_with_shift(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Picks(Vec::new(), Vec::new(), None, false));
    settle(cx);
    cx.simulate_click(row(0), Modifiers::none());
    settle(cx);
    assert_eq!(picks(&view, cx), ["a"]);
    cx.simulate_click(
        row(2),
        Modifiers {
            shift: true,
            ..Modifiers::none()
        },
    );
    settle(cx);
    assert_eq!(picks(&view, cx), ["a", "b", "c"]);
    cx.simulate_click(
        row(1),
        Modifiers {
            platform: true,
            ..Modifiers::none()
        },
    );
    settle(cx);
    assert_eq!(picks(&view, cx), ["a", "c"]);
    cx.simulate_keystrokes("down shift-down");
    settle(cx);
    assert_eq!(
        picks(&view, cx),
        ["c", "d"],
        "down picks one, shift-down extends from it"
    );
    cx.simulate_keystrokes("cmd-a");
    settle(cx);
    assert_eq!(picks(&view, cx), NAMES);
}

#[gpui::test]
fn a_finger_picks_a_row_and_the_row_keeps_a_finger_sized_target(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| Theme::update(cx, |theme| theme.touch_mode = true));
    let (view, cx) = cx.add_window_view(|_, _| Picks(Vec::new(), Vec::new(), None, false));
    settle(cx);

    // A phone has no hover, so the row must be a finger-sized target of its own.
    let bounds = cx.debug_bounds("list-item-b").expect("the second row");
    assert!(
        bounds.size.height >= px(48.),
        "a list row keeps a finger-sized target, got {:?}",
        bounds.size.height
    );

    // The press shows the row as pressed, and the release picks it.
    cx.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::none());
    settle(cx);
    assert_eq!(
        picks(&view, cx),
        Vec::<String>::new(),
        "the press has not lifted"
    );
    cx.simulate_mouse_up(bounds.center(), MouseButton::Left, Modifiers::none());
    settle(cx);
    assert_eq!(picks(&view, cx), ["b"], "the tap picked the row");
}

#[gpui::test]
fn an_outline_row_keeps_a_finger_sized_target(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| Theme::update(cx, |theme| theme.touch_mode = true));
    struct TestOutline;
    impl Render for TestOutline {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(240.0)).child(
                Outline::new("outline")
                    .item("one", "One", 1)
                    .on_select(|_, _, _| {}),
            )
        }
    }
    let (_, cx) = cx.add_window_view(|_, _| TestOutline);
    settle(cx);

    let bounds = cx
        .debug_bounds("outline-item-one")
        .expect("the outline row");
    assert!(
        bounds.size.height >= px(48.),
        "an outline row must be finger-sized, got {:?}",
        bounds.size.height
    );
}

#[gpui::test]
fn touch_outline_keeps_physical_indentation_and_copy_width_at_max_text_size(
    cx: &mut TestAppContext,
) {
    setup(cx);
    struct TouchOutline;
    impl Render for TouchOutline {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Outline::new("touch-outline")
                .item("overview", "Overview", 1)
                .item("requirements", "1.1.1 Requirements", 3)
                .current("requirements")
                .on_select(|_, _, _| {})
        }
    }

    for (width, rem) in [
        (320., px(16.)),
        (402., px(16.)),
        (320., px(16. * 53. / 17.)),
        (402., px(16. * 53. / 17.)),
    ] {
        cx.update(|cx| {
            Theme::update(cx, |theme| {
                theme.touch_mode = true;
                theme.font_scale = 1.0;
            });
        });
        let (_, vcx) = cx.add_window_view(|window, _| {
            window.set_rem_size(rem);
            TouchOutline
        });
        vcx.simulate_resize(size(px(width), px(844.)));
        settle(vcx);
        let level_one = vcx
            .debug_bounds("outline-title-overview")
            .expect("level one title");
        let level_three = vcx
            .debug_bounds("outline-title-requirements")
            .expect("level three title");
        let first_row = vcx
            .debug_bounds("outline-item-overview")
            .expect("level one row");
        let third_row = vcx
            .debug_bounds("outline-item-requirements")
            .expect("level three row");
        assert_eq!(
            level_three.left() - level_one.left(),
            px(32.),
            "level-three indentation stays 16px per level at width {width} and rem {rem:?}"
        );
        assert!(
            level_three.right() <= third_row.right(),
            "the wrapped level-three copy stays inside its row: {level_three:?} {third_row:?}"
        );
        assert!(
            first_row.bottom() <= third_row.top(),
            "rows do not overlap: {first_row:?} {third_row:?}"
        );
    }
}

struct OutlineProbe {
    root: FocusHandle,
    disabled: bool,
    selected: Vec<SharedString>,
}

impl Render for OutlineProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let probe = cx.entity();
        FocusScope::new(&self.root).root().size_full().child(
            Outline::new("outline-probe")
                .item("intro", "Introduction", 1)
                .current("intro")
                .disabled(self.disabled)
                .on_select(move |key, _, cx| {
                    probe.update(cx, |probe, _| probe.selected.push(key.clone()));
                }),
        )
    }
}

#[gpui::test]
fn outline_headings_are_button_controls_for_keyboard_and_accessibility(cx: &mut TestAppContext) {
    setup(cx);
    let (probe, cx) = cx.add_window_view(|_, cx| OutlineProbe {
        root: cx.focus_handle(),
        disabled: false,
        selected: Vec::new(),
    });
    settle(cx);
    let tree: Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("outline accessibility tree")
    }))
    .expect("valid accessibility JSON");
    assert!(tree["nodes"].as_object().unwrap().values().any(|node| {
        node["aria"]["role"] == "Button"
            && node["aria"]["label"] == "Introduction"
            && node["aria"]["selected"] == true
            && node["aria"]["on_action"].as_array().is_some_and(|actions| {
                actions.iter().any(|action| action == "Click")
                    && actions.iter().any(|action| action == "Focus")
            })
    }));
    cx.update(|window, cx| window.focus_next(cx));
    enter(cx);
    settle(cx);
    assert_eq!(
        probe.read_with(cx, |probe, _| probe.selected.clone()),
        ["intro"],
        "Enter activates the focused outline heading"
    );
}

#[gpui::test]
fn disabled_outline_headings_are_not_focusable_or_actionable(cx: &mut TestAppContext) {
    setup(cx);
    let (probe, cx) = cx.add_window_view(|_, cx| OutlineProbe {
        root: cx.focus_handle(),
        disabled: true,
        selected: Vec::new(),
    });
    settle(cx);
    let bounds = cx
        .debug_bounds("outline-item-intro")
        .expect("visible heading");
    cx.simulate_click(bounds.center(), Modifiers::none());
    enter(cx);
    settle(cx);
    assert!(probe.read_with(cx, |probe, _| probe.selected.is_empty()));
    let tree: Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("outline accessibility tree")
    }))
    .expect("valid accessibility JSON");
    assert!(tree["nodes"].as_object().unwrap().values().any(|node| {
        node["aria"]["label"] == "Introduction"
            && !node["aria"]["on_action"].as_array().is_some_and(|actions| {
                actions
                    .iter()
                    .any(|action| action == "Click" || action == "Focus")
            })
    }));
}

#[gpui::test]
fn the_cursor_starts_on_the_first_selected_row(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Picks(vec!["c".into()], Vec::new(), None, false));
    settle(cx);
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(picks(&view, cx), ["d"]);
}

#[gpui::test]
fn a_selection_from_the_owner_moves_the_cursor_and_an_echo_does_not(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| Picks(vec!["a".into()], Vec::new(), None, false));
    settle(cx);
    view.update(cx, |picks, _| picks.0 = vec!["b".into()]);
    settle(cx);
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("shift-down shift-down");
    settle(cx);
    assert_eq!(
        picks(&view, cx),
        ["b", "c", "d"],
        "the range starts where the owner put it"
    );
    cx.simulate_keystrokes("up");
    settle(cx);
    assert_eq!(
        picks(&view, cx),
        ["c"],
        "its own range left the cursor at its end"
    );
}

/// A row with two actions, 144 across; it reports where the row sits and which action ran.
struct Swiped {
    left: Rc<Cell<Pixels>>,
    ran: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Swiped {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (left, archive, delete) = (self.left.clone(), self.ran.clone(), self.ran.clone());
        div().w(px(320.0)).child(
            SwipeableListItem::new(
                "swiped",
                Measure::new("row", move |bounds, _, _| left.set(bounds.origin.x))
                    .h(px(40.0))
                    .child("Invoice 2419"),
            )
            .action(SwipeAction::new(
                "Archive",
                IconName::Archive,
                move |_, _| archive.borrow_mut().push("archive"),
            ))
            .action(SwipeAction::new("Delete", IconName::Trash2, move |_, _| {
                delete.borrow_mut().push("delete")
            })),
        )
    }
}

mod rows;

mod more;
use more::{enter, scroll};
