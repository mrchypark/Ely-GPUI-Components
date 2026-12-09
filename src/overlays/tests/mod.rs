use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyBinding, KeyUpEvent, Keystroke, Modifiers, ParentElement, Pixels, Render, ScrollDelta,
    ScrollEvent, Styled, TestAppContext, TouchPhase, VisualTestContext, Window, canvas, div, point,
    px,
};

mod dialogs_bounds;
mod guides;
mod touch;

use super::{AlertDialog, ConfirmDialog, Dialog, HoverCard, Popover, PromptDialog};
use crate::{
    buttons::Button,
    forms::TextInput,
    primitives::{FocusNext, FocusScope, IconName, Severity},
    theme::{ActiveTheme, ControlSize, Theme},
};

#[derive(Clone, Copy, PartialEq)]
enum Open {
    Plain,
    Alert,
    Confirm,
    Prompt,
    Tall,
    Nested,
}

/// A popover, a hover card and one dialog at a time, recording what they do.
struct Stage {
    root: FocusHandle,
    before: FocusHandle,
    field: Entity<TextInput>,
    open: Option<Open>,
    log: Vec<String>,
    tall: Rc<Cell<Bounds<Pixels>>>,
    popover_disabled: bool,
}

impl Stage {
    fn note(
        &self,
        cx: &mut Context<Self>,
        what: &'static str,
    ) -> impl Fn(&mut Window, &mut gpui::App) + Clone + 'static {
        let view = cx.entity();
        move |_, cx| view.update(cx, |stage, _| stage.log.push(what.into()))
    }

    fn shut(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Fn(&mut Window, &mut gpui::App) + Clone + 'static {
        let view = cx.entity();
        move |_, cx| {
            view.update(cx, |stage, cx| {
                stage.open = None;
                cx.notify();
            })
        }
    }
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (copy, mail, follow) = (
            self.note(cx, "copy"),
            self.note(cx, "mail"),
            self.note(cx, "follow"),
        );
        let popover = Popover::new("share", "Share", move |_, _| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().h(px(60.0)))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("copy", "Copy link")
                                .on_click(move |_, window, cx| copy(window, cx)),
                        )
                        .child(
                            Button::new("mail", "Email")
                                .on_click(move |_, window, cx| mail(window, cx)),
                        ),
                )
        })
        .disabled(self.popover_disabled);
        let beneath = self.note(cx, "beneath");
        let card = HoverCard::new(
            "ada",
            div().id("ada-name").w(px(120.0)).h(px(24.0)).child("Ada"),
            move |_, _| {
                let follow = follow.clone();
                Button::new("follow", "Follow").on_click(move |_, window, cx| follow(window, cx))
            },
        );
        let (shut, confirmed, done) = (
            self.shut(cx),
            self.note(cx, "confirmed"),
            self.note(cx, "done"),
        );
        let sent = cx.entity();
        let overlay = self.open.map(|open| match open {
            Open::Nested => Dialog::new("outer", "Outer", shut.clone())
                .child(Dialog::new("inner", "Inner", shut.clone()))
                .into_any_element(),
            Open::Plain => Dialog::new("plain", "Plain", shut)
                .detail("A line of detail")
                .into_any_element(),
            Open::Alert => AlertDialog::new("alert", Severity::Warning, "Alert", "Look", shut)
                .into_any_element(),
            Open::Confirm => ConfirmDialog::new("confirm", "Delete", "Gone for good", shut)
                .confirm("Delete")
                .destructive()
                .on_confirm(move |window, cx| confirmed(window, cx))
                .into_any_element(),
            Open::Prompt => PromptDialog::new("prompt", "Rename", &self.field, shut)
                .check(|text| match text {
                    "" => Err("Needs a name".into()),
                    text if text.contains('/') => Err("No slashes".into()),
                    _ => Ok(()),
                })
                .on_submit(move |text, _, cx| {
                    let text = format!("sent {text}");
                    sent.update(cx, |stage, _| stage.log.push(text));
                })
                .into_any_element(),
            Open::Tall => Dialog::new("tall", "Tall", shut)
                .child(div().relative().h(px(2000.0)).child({
                    let tall = self.tall.clone();
                    canvas(move |bounds, _, _| tall.set(bounds), |_, _, _, _| {})
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                }))
                .action(move |_| {
                    Button::new("tall-done", "Done").on_click(move |_, window, cx| done(window, cx))
                })
                .into_any_element(),
        });
        FocusScope::new(&self.root)
            .root()
            .size_full()
            .child(popover)
            .child(div().h(px(52.0)))
            .child(
                Button::new("beneath", "Beneath")
                    .on_click(move |_, window, cx| beneath(window, cx)),
            )
            .child(div().h(px(80.0)))
            .child(Button::new("elsewhere", "Elsewhere"))
            .child(div().h(px(12.0)))
            .child(card)
            .child(div().id("before").track_focus(&self.before))
            .children(overlay)
    }
}

pub(super) fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

pub(super) fn press(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    settle(cx);
    let os = cx.update(|_, cx| cx.platform_info().os);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse_with_os(key, os).expect("a key"),
    });
    settle(cx);
}

pub(super) fn click(x: f32, y: f32, cx: &mut VisualTestContext) {
    let at = point(px(x), px(y));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

fn stage(cx: &mut TestAppContext) -> (Entity<Stage>, &mut VisualTestContext) {
    cx.update(|cx| {
        Theme::init(cx);
        crate::forms::bind_keys(cx);
        cx.bind_keys([KeyBinding::new("tab", FocusNext, None)]);
    });
    let (view, cx) = cx.add_window_view(|window, cx| Stage {
        root: cx.focus_handle(),
        before: cx.focus_handle(),
        field: cx.new(|cx| TextInput::new(window, cx)),
        open: None,
        log: Vec::new(),
        tall: Rc::new(Cell::new(Bounds::default())),
        popover_disabled: false,
    });
    settle(cx);
    (view, cx)
}

fn log(view: &Entity<Stage>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |stage, _| stage.log.clone())
}

fn show(view: &Entity<Stage>, open: Open, cx: &mut VisualTestContext) {
    let before = view.read_with(cx, |stage, _| stage.before.clone());
    cx.update(|window, cx| window.focus(&before, cx));
    view.update(cx, |stage, cx| {
        stage.open = Some(open);
        cx.notify();
    });
    settle(cx);
}

#[gpui::test]
fn tab_walks_inside_an_open_popover(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    for _ in 0..3 {
        press("tab", cx);
    }
    press("enter", cx);
    assert_eq!(log(&view, cx), ["copy"]);
}

#[gpui::test]
fn disabling_an_open_popover_closes_it_without_stealing_external_focus(cx: &mut TestAppContext) {
    for external in [false, true] {
        let (view, cx) = stage(cx);
        cx.update(|window, cx| window.focus_next(cx));
        let opener_focus = cx
            .update(|window, cx| window.focused(cx))
            .expect("enabled opener focus");
        let trigger = cx.debug_bounds("popover-trigger").unwrap();
        cx.simulate_click(trigger.center(), Modifiers::none());
        settle(cx);
        assert!(cx.debug_bounds("popover-panel").is_some());
        let outside = view.read_with(cx, |stage, _| stage.before.clone());
        if external {
            cx.update(|window, cx| window.focus(&outside, cx));
            assert!(
                cx.update(|window, _| outside.is_focused(window)),
                "outside focus must exist before disabling the popover"
            );
        }
        view.update(cx, |stage, cx| {
            stage.popover_disabled = true;
            cx.notify();
        });
        settle(cx);
        assert!(cx.debug_bounds("popover-panel").is_none());
        if external {
            assert!(cx.update(|window, _| outside.is_focused(window)));
        } else {
            assert!(
                !cx.update(|window, _| opener_focus.is_focused(window)),
                "the disabled opener must not retain focus"
            );
        }
        let trigger = cx.debug_bounds("popover-trigger").unwrap();
        cx.simulate_click(trigger.center(), Modifiers::none());
        settle(cx);
        assert!(cx.debug_bounds("popover-panel").is_none());
        view.update(cx, |stage, cx| {
            stage.popover_disabled = false;
            cx.notify();
        });
        settle(cx);
        let trigger = cx.debug_bounds("popover-trigger").unwrap();
        cx.simulate_click(trigger.center(), Modifiers::none());
        settle(cx);
        assert!(cx.debug_bounds("popover-panel").is_some());
    }
}

#[gpui::test]
fn disabling_an_open_popover_blurs_a_focused_child(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    cx.update(|window, cx| window.focus_next(cx));
    let opener_focus = cx
        .update(|window, cx| window.focused(cx))
        .expect("enabled opener focus");
    let trigger = cx.debug_bounds("popover-trigger").expect("popover trigger");
    cx.simulate_click(trigger.center(), Modifiers::none());
    settle(cx);
    for _ in 0..3 {
        press("tab", cx);
    }
    let child_focus = cx
        .update(|window, cx| window.focused(cx))
        .expect("focused popover child");
    assert_ne!(
        child_focus, opener_focus,
        "Tab reaches Copy inside the panel"
    );

    view.update(cx, |stage, cx| {
        stage.popover_disabled = true;
        cx.notify();
    });
    settle(cx);
    assert!(cx.debug_bounds("popover-panel").is_none());
    assert!(
        !cx.update(|window, _| child_focus.is_focused(window)),
        "a removed popover child must not retain focus"
    );
    assert!(
        !cx.update(|window, _| opener_focus.is_focused(window)),
        "the disabled opener must not receive focus back"
    );
}

#[gpui::test]
fn focus_leaving_an_open_popover_keeps_the_external_focus(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    cx.update(|window, cx| window.focus_next(cx));
    let trigger = cx.debug_bounds("popover-trigger").expect("popover trigger");
    cx.simulate_click(trigger.center(), Modifiers::none());
    settle(cx);
    let outside = view.read_with(cx, |stage, _| stage.before.clone());
    cx.update(|window, cx| window.focus(&outside, cx));
    assert!(
        cx.update(|window, _| outside.is_focused(window)),
        "outside focus must exist before the popover observes focus leaving"
    );
    settle(cx);
    assert!(cx.debug_bounds("popover-panel").is_none());
    assert!(
        cx.update(|window, _| outside.is_focused(window)),
        "focus-leave closure must not restore the popover opener"
    );
}

#[gpui::test]
fn escape_closes_the_popover_and_hands_focus_back(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press("enter", cx);
    press("escape", cx);
    press("enter", cx);
    press("tab", cx);
    press("enter", cx);
    assert_eq!(log(&view, cx), ["copy"], "focus came back to the trigger");
}

#[gpui::test]
fn a_press_on_a_button_outside_closes_the_popover(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    click(12.0, 12.0, cx);
    click(20.0, 200.0, cx);
    click(40.0, 127.0, cx);
    assert!(log(&view, cx).is_empty());
}

#[gpui::test]
fn the_card_opens_after_a_rest_and_holds_while_on_it(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    cx.simulate_mouse_move(point(px(20.0), px(240.0)), None, Modifiers::none());
    settle(cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    settle(cx);
    click(40.0, 290.0, cx);
    assert_eq!(log(&view, cx), ["follow"]);
}

mod dialogs_extra;
