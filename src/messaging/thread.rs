use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, prelude::*,
};
use jiff::Timestamp;
use smallvec::SmallVec;

use crate::{
    buttons::{ButtonVariant, IconButton},
    data_display::{Avatar, AvatarGroup},
    forms::Run,
    i18n,
    layout::on_axis,
    primitives::{Divider, FocusRing, IconName},
    theme::{ActiveTheme, AvatarSize, ControlSize, Radius, TextSize},
    typography::{Ellipsis, format},
};

/// A thread's mark under its first message: who replied, how many replies, and when the last came. With a handler, a press opens the thread.
#[derive(IntoElement)]
pub struct MessageThread {
    id: ElementId,
    replies: usize,
    last: Option<Timestamp>,
    last_label: Option<SharedString>,
    repliers: Vec<Avatar>,
    on_open: Option<Run>,
    disabled: bool,
}

impl MessageThread {
    pub fn new(id: impl Into<ElementId>, replies: usize, last: Timestamp) -> Self {
        assert!(replies > 0, "a thread holds a reply");
        Self {
            id: id.into(),
            replies,
            last: Some(last),
            last_label: None,
            repliers: Vec::new(),
            on_open: None,
            disabled: false,
        }
    }

    /// Builds a thread without a timestamp when the caller has no last-reply time.
    pub fn without_last(id: impl Into<ElementId>, replies: usize) -> Self {
        assert!(replies > 0, "a thread holds a reply");
        Self {
            id: id.into(),
            replies,
            last: None,
            last_label: None,
            repliers: Vec::new(),
            on_open: None,
            disabled: false,
        }
    }

    /// Shows caller-provided formatted last-reply text without recomputing it.
    pub fn last_label(mut self, label: impl Into<SharedString>) -> Self {
        self.last_label = Some(label.into());
        self
    }

    /// Who replied; the first three show.
    pub fn repliers(mut self, repliers: impl IntoIterator<Item = Avatar>) -> Self {
        self.repliers = repliers.into_iter().collect();
        assert!(
            self.repliers.len() <= self.replies,
            "more repliers than replies"
        );
        self
    }

    pub fn on_open(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// Keeps the thread summary visible while preventing it from opening.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for MessageThread {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let compact = window.viewport_size().width < window.rem_size() * 20.;
        let one = i18n::text(cx, "messaging.reply_singular", &[]);
        let many = i18n::text(cx, "messaging.reply_plural", &[]);
        let count = format::plural(self.replies as u64, &one, &many);
        let relative = self.last_label.or_else(|| {
            self.last
                .map(|last| format::relative(last, Timestamp::now()).into())
        });
        let when = relative.map(|when| i18n::text(cx, "messaging.last_reply", &[("when", &when)]));
        let id = self.id.clone();
        div()
            .id(self.id)
            .debug_selector(|| "message-thread".into())
            .flex()
            .items_center()
            .gap_2()
            .px_1p5()
            .py_1()
            .when(compact, |row| {
                row.gap(theme.touch_spacing())
                    .px(theme.touch_spacing())
                    .py(theme.touch_spacing() * 0.5)
            })
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(gpui::transparent_black())
            .text_size(theme.text_size(TextSize::Sm))
            .when_some(self.on_open.filter(|_| !self.disabled), |row, open| {
                row.cursor_pointer()
                    .map(|row| theme.touch_target(row))
                    .tab_index(0)
                    .focus_ring(cx)
                    .hover(|style| style.bg(colors.surface))
                    .on_click(move |_, window, cx| {
                        log::info!("message thread {id}: open");
                        open(window, cx)
                    })
            })
            .when(!self.repliers.is_empty(), |row| {
                row.child(
                    div()
                        .flex_none()
                        .child(AvatarGroup::new(self.repliers).max(3).size(AvatarSize::Xs)),
                )
            })
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.link)
                    .child(count),
            )
            .children(when.map(|when| {
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(colors.fg_subtle)
                    .child(Ellipsis::new(when))
            }))
    }
}

/// A thread beside its chat: a head with the chat's name and a close, the first message, a rule counting the replies, the replies, and a composer held at the bottom. The body scrolls; the host gives the panel its size.
#[derive(IntoElement)]
pub struct ThreadPanel {
    id: ElementId,
    root: AnyElement,
    chat: Option<SharedString>,
    replies: SmallVec<[AnyElement; 4]>,
    composer: Option<AnyElement>,
    on_close: Option<Run>,
    disabled: bool,
}

impl ThreadPanel {
    pub fn new(id: impl Into<ElementId>, root: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            root: root.into_any_element(),
            chat: None,
            replies: SmallVec::new(),
            composer: None,
            on_close: None,
            disabled: false,
        }
    }

    /// The chat the thread is in, after the title.
    pub fn chat(mut self, name: impl Into<SharedString>) -> Self {
        self.chat = Some(name.into());
        self
    }

    pub fn composer(mut self, composer: impl IntoElement) -> Self {
        self.composer = Some(composer.into_any_element());
        self
    }

    /// Keeps the panel readable without permitting its close control.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for ThreadPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.replies.extend(elements);
    }
}

impl RenderOnce for ThreadPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let compact = window.viewport_size().width < window.rem_size() * 20.;
        let count = self.replies.len();
        let close_disabled = self.disabled;
        let close = self.on_close.map(|close| {
            let id = self.id.clone();
            IconButton::new((self.id.clone(), "close"), IconName::X)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .disabled(close_disabled)
                .tooltip(i18n::text(cx, "messaging.close_thread", &[]))
                .on_click(move |_, window, cx| {
                    log::info!("thread panel {id}: close");
                    close(window, cx)
                })
        });
        let head = div()
            .flex_none()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_4()
            .py_2()
            .when(compact, |head| {
                head.gap(theme.touch_spacing())
                    .px(theme.touch_spacing())
                    .py(theme.touch_spacing() * 0.5)
            })
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.fg)
                            .child(i18n::text(cx, "messaging.thread", &[])),
                    )
                    .children(self.chat.map(|chat| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg_muted)
                            .child(Ellipsis::new(chat))
                    })),
            )
            .children(close.map(|close| div().flex_none().child(close)));
        let rule = (count > 0).then(|| {
            let one = i18n::text(cx, "messaging.reply_singular", &[]);
            let many = i18n::text(cx, "messaging.reply_plural", &[]);
            div()
                .debug_selector(|| "thread-replies".into())
                .px_3()
                .py_1()
                .when(compact, |rule| {
                    rule.px(theme.touch_spacing())
                        .py(theme.touch_spacing() * 0.5)
                })
                .child(Divider::horizontal().label(format::plural(count as u64, &one, &many)))
        });
        let body = on_axis(
            div()
                .id((self.id.clone(), "body"))
                .debug_selector(|| "thread-panel-body".into())
                .flex_1()
                .w_full()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll(),
        )
        .child(
            div()
                .debug_selector(|| "thread-panel-content".into())
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .py_2()
                .when(compact, |content| {
                    content
                        .gap(theme.touch_spacing() * 0.5)
                        .py(theme.touch_spacing() * 0.5)
                })
                .child(self.root)
                .children(rule)
                .children(self.replies),
        );
        div()
            .debug_selector(|| "thread-panel".into())
            .w_full()
            .h_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(head)
            .child(body)
            .children(self.composer.map(|composer| {
                div()
                    .flex_none()
                    .w_full()
                    .min_w_0()
                    .p_3()
                    .when(compact, |composer| composer.p(theme.touch_spacing()))
                    .border_t_1()
                    .border_color(colors.border)
                    .child(composer)
            }))
    }
}
