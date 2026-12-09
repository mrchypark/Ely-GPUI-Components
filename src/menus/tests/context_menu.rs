use super::*;

#[gpui::test]
fn a_right_click_opens_the_context_menu_where_it_lands(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    let at = point(px(60.0), px(80.0));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    settle(cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"]);
}

#[gpui::test]
fn a_long_press_opens_the_context_menu_on_touch(cx: &mut TestAppContext) {
    let (view, cx) = touch_desk(cx);
    let at = point(px(60.0), px(80.0));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(600));
    settle(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    settle(cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"]);
}

#[gpui::test]
fn a_short_press_leaves_the_context_menu_shut_on_touch(cx: &mut TestAppContext) {
    let (view, cx) = touch_desk(cx);
    let at = point(px(60.0), px(80.0));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    settle(cx);
    press("down", cx);
    press("enter", cx);
    assert!(
        ran(&view, cx).is_empty(),
        "a short press opened the context menu"
    );
}

#[gpui::test]
fn a_manual_context_menu_opens_only_from_its_owner(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    let at = cx.debug_bounds("late").expect("the host").center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    settle(cx);
    press("down", cx);
    press("enter", cx);
    assert!(ran(&view, cx).is_empty(), "a right click opens nothing");
    view.update(cx, |desk, cx| {
        desk.asked = Some((1, point(px(60.0), px(80.0))));
        cx.notify();
    });
    settle(cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"]);
}

#[gpui::test]
fn the_trigger_toggles_and_a_press_outside_closes(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    click(12.0, 12.0, cx);
    click(12.0, 12.0, cx);
    press("down", cx);
    press("enter", cx);
    assert!(
        ran(&view, cx).is_empty(),
        "the second press on the trigger closed it"
    );
    click(12.0, 12.0, cx);
    click(600.0, 400.0, cx);
    press("down", cx);
    press("enter", cx);
    assert!(ran(&view, cx).is_empty(), "the press outside closed it");
}

#[gpui::test]
fn rows_the_owner_removes_leave_the_menu_usable(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    press("up", cx);
    view.update(cx, |desk, cx| {
        desk.view_rows = false;
        cx.notify();
    });
    settle(cx);
    press("enter", cx);
    assert!(ran(&view, cx).is_empty(), "the removed row ran");
    press("down", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"]);
}

#[gpui::test]
fn closing_from_the_trigger_hands_focus_back(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    click(12.0, 12.0, cx);
    press("enter", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"], "focus came back to the trigger");
}

#[gpui::test]
fn confirm_keys_stay_inside_the_menu(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    click(12.0, 12.0, cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"]);
    assert_eq!(view.read_with(cx, |desk, _| desk.enters_above), 0);
}

#[gpui::test]
fn modified_confirm_keys_do_not_pick(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    press("ctrl-enter", cx);
    press("shift-space", cx);
    assert!(ran(&view, cx).is_empty(), "a modified key picked");
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"]);
}

#[gpui::test]
fn a_second_right_click_moves_the_context_menu(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    cx.update(|window, cx| window.focus_next(cx));
    for at in [point(px(150.0), px(120.0)), point(px(20.0), px(40.0))] {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        settle(cx);
    }
    press("down", cx);
    press("enter", cx);
    assert_eq!(
        ran(&view, cx),
        ["cut"],
        "the menu stayed open at the second click"
    );
}

#[gpui::test]
fn a_left_press_in_the_region_closes_the_context_menu(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    let at = point(px(150.0), px(120.0));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    settle(cx);
    click(20.0, 40.0, cx);
    press("down", cx);
    press("enter", cx);
    assert!(ran(&view, cx).is_empty(), "the left press closed the menu");
}

fn open_find(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.focus_next(cx);
        window.focus_next(cx);
    });
    press("enter", cx);
}

#[gpui::test]
fn the_filter_runs_the_best_fit(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    open_find(cx);
    cx.simulate_input("pa");
    settle(cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["paste"]);
}

#[gpui::test]
fn space_types_into_the_filter(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    open_find(cx);
    cx.simulate_input("pa");
    settle(cx);
    press("space", cx);
    assert!(ran(&view, cx).is_empty(), "space picked a row");
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["paste"]);
}

#[gpui::test]
fn arrows_walk_rows_from_the_filter(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    open_find(cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["paste"]);
}

#[gpui::test]
fn an_open_dropdown_follows_its_host(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    click(12.0, 12.0, cx);
    view.update(cx, |desk, cx| {
        desk.shift = true;
        cx.notify();
    });
    settle(cx);
    settle(cx);
    cx.simulate_mouse_move(point(px(40.0), px(131.0)), None, Modifiers::none());
    settle(cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"], "the panel moved with its button");
}

#[gpui::test]
fn clearing_the_filter_marks_the_first_row_again(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    open_find(cx);
    cx.simulate_input("t");
    settle(cx);
    press("down", cx);
    press("backspace", cx);
    press("enter", cx);
    assert_eq!(ran(&view, cx), ["cut"]);
}
