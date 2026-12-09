use gpui::{
    Context, IntoElement, Modifiers, MouseButton, ParentElement, Render, Styled, TestAppContext,
    Window, div, px, size,
};
use jiff::{Timestamp, civil::date, tz::TimeZone};

use super::{press, settle, setup, tab_to};
use crate::{
    data_display::Avatar,
    messaging::{ChatMessage, Delivery, MentionText, MessageThread, ReadReceipt, ThreadPanel},
    theme::Theme,
};

fn at(minute: i8) -> Timestamp {
    date(2026, 9, 26)
        .at(9, minute, 0, 0)
        .to_zoned(TimeZone::UTC)
        .expect("a UTC time")
        .timestamp()
}

/// Ana twice within a minute, then Ben.
struct Run;

impl Render for Run {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let message = |id: &'static str, author: &'static str, minute| {
            ChatMessage::new(id, author, at(minute))
                .zone(TimeZone::UTC)
                .child("Words")
        };
        div()
            .w(px(360.0))
            .child(message("m1", "Ana", 0))
            .child(message("m2", "Ana", 1).after("Ana", at(0)))
            .child(message("m3", "Ben", 2).after("Ana", at(1)))
    }
}

#[gpui::test]
fn a_message_in_a_run_drops_its_head(cx: &mut TestAppContext) {
    setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| Run);
    settle(cx);
    assert!(cx.debug_bounds("message-head m1").is_some());
    assert!(
        cx.debug_bounds("message-head m2").is_none(),
        "Ana's second message joins her run"
    );
    assert!(
        cx.debug_bounds("message-head m3").is_some(),
        "Ben starts his own"
    );
}

#[gpui::test]
fn a_run_shows_its_time_on_hover(cx: &mut TestAppContext) {
    setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| Run);
    settle(cx);
    assert!(
        cx.debug_bounds("run-time m2").is_none(),
        "the time rests hidden"
    );
    let row = cx
        .debug_bounds("message m2")
        .expect("the second message draws");
    cx.simulate_mouse_move(row.center(), None, Modifiers::none());
    settle(cx);
    assert!(cx.debug_bounds("run-time m2").is_some());
}

#[gpui::test]
fn a_run_keeps_its_time_in_touch_mode(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| Theme::update(cx, |theme| theme.touch_mode = true));
    let (_, cx) = cx.add_window_view(|_, _| Run);
    settle(cx);
    assert!(
        cx.debug_bounds("run-time m2").is_some(),
        "the time does not wait for a hover"
    );
    let row = cx
        .debug_bounds("message m2")
        .expect("the second message draws");
    let at = row.center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    settle(cx);
    assert!(
        cx.debug_bounds("run-time m2").is_some(),
        "a tap on the message keeps the time in place"
    );
}

/// A thread of three replies, and how often it opened.
struct Threaded {
    opened: usize,
}

impl Render for Threaded {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        div().w(px(360.0)).child(
            MessageThread::new("thread", 3, Timestamp::now())
                .repliers([Avatar::new("r1", "Ana Lima"), Avatar::new("r2", "Ben Ito")])
                .on_open(move |_, cx| owner.update(cx, |host, _| host.opened += 1)),
        )
    }
}

#[gpui::test]
fn a_thread_opens_on_a_press_or_space(cx: &mut TestAppContext) {
    setup(cx);
    let (host, cx) = cx.add_window_view(|_, _| Threaded { opened: 0 });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    let thread = cx.debug_bounds("message-thread").expect("the thread draws");
    cx.simulate_click(thread.center(), Modifiers::none());
    settle(cx);
    tab_to(1, cx);
    press("space", cx);
    assert_eq!(host.read_with(cx, |host, _| host.opened), 2);
}

/// A thread with nothing to open.
struct Unthreaded;

impl Render for Unthreaded {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(360.0))
            .child(MessageThread::new("thread", 1, Timestamp::now()))
    }
}

#[gpui::test]
fn a_thread_without_a_handler_takes_no_tab_stop(cx: &mut TestAppContext) {
    setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| Unthreaded);
    cx.update(|window, _| window.activate_window());
    settle(cx);
    tab_to(1, cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
}

#[test]
#[should_panic(expected = "a thread holds a reply")]
fn a_thread_holds_a_reply() {
    let _ = MessageThread::new("thread", 0, Timestamp::UNIX_EPOCH);
}

#[test]
#[should_panic(expected = "more repliers than replies")]
fn repliers_fit_their_replies() {
    let _ = MessageThread::new("thread", 1, Timestamp::UNIX_EPOCH)
        .repliers([Avatar::new("a", "Ana"), Avatar::new("b", "Ben")]);
}

/// A thread panel with its replies, and whether it asked to close.
struct Paneled {
    replies: usize,
    closed: bool,
}

impl Render for Paneled {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        div().w(px(320.0)).h(px(400.0)).child(
            ThreadPanel::new("panel", div().child("The first message"))
                .chat("design")
                .children((0..self.replies).map(|ix| div().child(format!("Reply {ix}"))))
                .on_close(move |_, cx| owner.update(cx, |host, _| host.closed = true)),
        )
    }
}

#[gpui::test]
fn a_panel_counts_its_replies_and_closes_on_ask(cx: &mut TestAppContext) {
    setup(cx);
    let (host, cx) = cx.add_window_view(|_, _| Paneled {
        replies: 2,
        closed: false,
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    assert!(cx.debug_bounds("thread-replies").is_some());
    tab_to(1, cx);
    press("space", cx);
    assert!(host.read_with(cx, |host, _| host.closed));
}

#[gpui::test]
fn a_panel_without_replies_draws_no_rule(cx: &mut TestAppContext) {
    setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| Paneled {
        replies: 0,
        closed: false,
    });
    settle(cx);
    assert!(cx.debug_bounds("thread-panel").is_some());
    assert!(cx.debug_bounds("thread-replies").is_none());
}

struct MaximumThreadPanel;

impl Render for MaximumThreadPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let message = |id, author, minute| {
            ChatMessage::new(id, author, at(minute))
                .zone(TimeZone::UTC)
                .child("Words should wrap at spaces in this narrow thread column.")
        };
        div().size_full().child(
            ThreadPanel::new("maximum-panel", message("root", "Ana", 0))
                .chat("design")
                .child(message("reply", "Ben", 1)),
        )
    }
}

#[gpui::test]
fn maximum_font_thread_panel_keeps_messages_inside_a_real_column(cx: &mut TestAppContext) {
    setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| MaximumThreadPanel);
    cx.update(|window, _| {
        window.set_rem_size(px(16.0 * 53.0 / 17.0));
    });
    cx.simulate_resize(size(px(402.0), px(900.0)));
    settle(cx);

    let panel = cx.debug_bounds("thread-panel").expect("thread panel");
    let body = cx.debug_bounds("thread-panel-body").expect("thread body");
    assert_eq!(panel.size.width, px(402.0), "the panel fills its host");
    assert!(
        body.left() >= panel.left()
            && body.right() <= panel.right()
            && body.top() >= panel.top()
            && body.bottom() <= panel.bottom(),
        "the scroll body stays in the panel: {panel:?} {body:?}"
    );
    for (id, message_selector, content_selector) in [
        ("root", "message root", "message-content root"),
        ("reply", "message reply", "message-content reply"),
    ] {
        let message = cx.debug_bounds(message_selector).expect("thread message");
        let content = cx
            .debug_bounds(content_selector)
            .expect("thread message content");
        assert!(
            message.left() >= panel.left() && message.right() <= panel.right(),
            "message remains inside the panel: {id} {message:?} {panel:?}"
        );
        assert!(
            content.size.width >= px(150.0),
            "message text retains a word-width column: {id} {content:?}"
        );
    }
}

#[test]
#[should_panic(expected = "only a read message has readers")]
fn only_a_read_message_has_readers() {
    let _ = ReadReceipt::new(Delivery::Delivered).readers([Avatar::new("a", "Ana")]);
}

struct InteractiveMessage {
    replied: usize,
    deleted: usize,
    mentioned: Option<String>,
}

impl Render for InteractiveMessage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_reply = cx.entity();
        let on_delete = cx.entity();
        let on_mention = cx.entity();
        div().size_full().child(
            ChatMessage::new("m1", "Jiwon", at(0))
                .sender_id("user-1")
                .zone(TimeZone::UTC)
                .grouped(false)
                .on_reply(move |_, cx| on_reply.update(cx, |host, _| host.replied += 1))
                .on_delete(move |_, cx| on_delete.update(cx, |host, _| host.deleted += 1))
                .child(
                    MentionText::new("m1-body", "Hello @지원 please check!").on_mention(
                        move |handle, _, cx| {
                            let handle = handle.to_string();
                            on_mention.update(cx, |host, _| host.mentioned = Some(handle));
                        },
                    ),
                ),
        )
    }
}

#[gpui::test]
fn chat_message_renders_mentions_and_action_buttons(cx: &mut TestAppContext) {
    setup(cx);
    let (host, cx) = cx.add_window_view(|_, _| InteractiveMessage {
        replied: 0,
        deleted: 0,
        mentioned: None,
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);

    let mention = cx
        .debug_bounds("mention-pill 지원")
        .expect("unicode mention pill");
    cx.simulate_mouse_down(mention.center(), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(mention.center(), MouseButton::Left, Modifiers::none());
    settle(cx);
    assert_eq!(
        host.read_with(cx, |host, _| host.mentioned.clone()),
        Some("지원".to_string())
    );
    assert!(cx.debug_bounds("message m1").is_some());
}
