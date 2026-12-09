use super::*;

#[gpui::test]
fn escape_closes_a_dialog_and_hands_focus_back(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    show(&view, Open::Plain, cx);
    press("escape", cx);
    assert!(view.read_with(cx, |stage, _| stage.open.is_none()));
    let before = view.read_with(cx, |stage, _| stage.before.clone());
    assert!(cx.update(|window, _| before.is_focused(window)));
}

#[gpui::test]
fn a_dialog_its_owner_drops_hands_focus_back(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    show(&view, Open::Plain, cx);
    assert!(!before_focused(&view, cx), "the dialog holds focus");
    view.update(cx, |stage, cx| {
        stage.open = None;
        cx.notify();
    });
    settle(cx);
    assert!(before_focused(&view, cx), "focus went back");
}

#[gpui::test]
fn nested_dialogs_dropped_together_hand_focus_back(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    show(&view, Open::Nested, cx);
    assert!(!before_focused(&view, cx), "the dialogs hold focus");
    view.update(cx, |stage, cx| {
        stage.open = None;
        cx.notify();
    });
    settle(cx);
    assert!(before_focused(&view, cx), "focus went back past both");
}

#[gpui::test]
fn the_scrim_closes_a_dialog_but_not_an_alert(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    show(&view, Open::Alert, cx);
    click(8.0, 8.0, cx);
    assert!(view.read_with(cx, |stage, _| stage.open == Some(Open::Alert)));
    view.update(cx, |stage, cx| {
        stage.open = None;
        cx.notify();
    });
    settle(cx);
    show(&view, Open::Plain, cx);
    click(8.0, 8.0, cx);
    assert!(view.read_with(cx, |stage, _| stage.open.is_none()));
}

#[gpui::test]
fn confirm_runs_from_the_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    show(&view, Open::Confirm, cx);
    press("tab", cx);
    press("tab", cx);
    press("enter", cx);
    assert_eq!(log(&view, cx), ["confirmed"]);
    assert!(view.read_with(cx, |stage, _| stage.open.is_none()));
}

#[gpui::test]
fn the_prompt_sends_only_what_passes(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    show(&view, Open::Prompt, cx);
    cx.simulate_input("a/b");
    settle(cx);
    press("enter", cx);
    assert!(log(&view, cx).is_empty(), "a slash went through");
    press("secondary-a", cx);
    cx.simulate_input("notes");
    settle(cx);
    press("enter", cx);
    assert_eq!(log(&view, cx), ["sent notes"]);
}

#[gpui::test]
fn the_prompt_opens_with_its_text_selected(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    let field = view.read_with(cx, |stage, _| stage.field.clone());
    field.update(cx, |input, cx| input.set_text("Draft", cx));
    show(&view, Open::Prompt, cx);
    cx.simulate_input("notes");
    settle(cx);
    press("enter", cx);
    assert_eq!(log(&view, cx), ["sent notes"]);
}

fn before_focused(view: &Entity<Stage>, cx: &mut VisualTestContext) -> bool {
    let before = view.read_with(cx, |stage, _| stage.before.clone());
    cx.update(|window, _| before.is_focused(window))
}

#[gpui::test]
fn every_dialog_button_hands_focus_back(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    show(&view, Open::Alert, cx);
    press("tab", cx);
    press("enter", cx);
    assert!(before_focused(&view, cx), "alert button");
    show(&view, Open::Confirm, cx);
    press("tab", cx);
    press("enter", cx);
    assert!(before_focused(&view, cx), "confirm cancel");
    show(&view, Open::Confirm, cx);
    press("tab", cx);
    press("tab", cx);
    press("enter", cx);
    assert!(before_focused(&view, cx), "confirm confirm");
    show(&view, Open::Prompt, cx);
    cx.simulate_input("notes");
    settle(cx);
    press("enter", cx);
    assert!(before_focused(&view, cx), "prompt submit");
}

#[gpui::test]
fn a_press_on_the_panel_stays_off_what_lies_beneath(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    click(12.0, 12.0, cx);
    click(30.0, 94.0, cx);
    assert!(
        log(&view, cx).is_empty(),
        "the press went through the panel"
    );
    click(40.0, 127.0, cx);
    assert_eq!(log(&view, cx), ["copy"], "the panel stayed open");
}

#[gpui::test]
fn enter_on_a_prompt_button_runs_that_button_alone(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    show(&view, Open::Prompt, cx);
    cx.simulate_input("notes");
    settle(cx);
    press("tab", cx);
    press("enter", cx);
    assert!(log(&view, cx).is_empty(), "cancel submitted");
    show(&view, Open::Prompt, cx);
    cx.simulate_input("notes");
    settle(cx);
    press("tab", cx);
    press("tab", cx);
    press("enter", cx);
    assert_eq!(log(&view, cx), ["sent notes"]);
}

#[gpui::test]
fn a_tall_dialog_keeps_its_actions_in_the_window(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    cx.update(|_, cx| Theme::update(cx, |theme| theme.reduced_motion = true));
    show(&view, Open::Tall, cx);
    std::thread::sleep(Duration::from_millis(2));
    settle(cx);
    let (size, margin, width, button) = cx.update(|window, cx| {
        let (theme, rem) = (cx.theme(), window.rem_size());
        (
            window.viewport_size(),
            theme.titlebar_height().to_pixels(rem),
            theme.dialog_width().to_pixels(rem),
            theme.control_height(ControlSize::Md).to_pixels(rem),
        )
    });
    let padding = px(24.0);
    let x = size.width / 2.0 + width / 2.0 - padding - px(12.0);
    let y = size.height - margin - padding - button / 2.0;
    click(f32::from(x), f32::from(y), cx);
    assert_eq!(
        log(&view, cx),
        ["done"],
        "the button sits at the card's foot, inside the window"
    );
}

#[gpui::test]
fn a_tall_dialog_body_keeps_its_height_and_scrolls(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    cx.update(|_, cx| Theme::update(cx, |theme| theme.reduced_motion = true));
    show(&view, Open::Tall, cx);
    std::thread::sleep(Duration::from_millis(2));
    settle(cx);
    let tall = view.read_with(cx, |stage, _| stage.tall.clone());
    let before = tall.get();
    assert_eq!(before.size.height, px(2000.0), "the body keeps its height");
    let middle = cx
        .update(|window, _| window.viewport_size())
        .map(|side| side / 2.0);
    cx.simulate_event(ScrollEvent {
        position: point(middle.width, middle.height),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-300.0))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    settle(cx);
    assert_eq!(
        tall.get().top(),
        before.top() - px(300.0),
        "a scroll moves the body"
    );
}

#[test]
#[should_panic(expected = "an icon is for its own button")]
fn a_popover_opened_by_its_owner_takes_no_icon() {
    let _ = Popover::with_opener("own", |_| div(), |_, _, _| div()).icon(IconName::Clock);
}

/// A dialog open from the first frame.
struct Rising;

impl Render for Rising {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Dialog::new("rising", "Rising", |_, _| {})
                .child(div().debug_selector(|| "rising-body".into()).h(px(40.0))),
        )
    }
}

#[gpui::test]
fn an_opening_dialog_rises_in_the_box_its_scrim_centers(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|_, _| Rising);
    cx.run_until_parked();
    let top = |cx: &mut VisualTestContext| cx.debug_bounds("rising-body").expect("the body").top();
    let first = top(cx);
    cx.executor().advance_clock(Duration::from_millis(250));
    settle(cx);
    let lift = first - top(cx);
    assert!(
        lift > px(0.0) && lift < crate::motion::NUDGE * 0.75,
        "the box grows with the rise, so the card starts half a nudge low: {lift:?}"
    );
}
