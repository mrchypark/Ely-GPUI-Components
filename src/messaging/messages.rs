use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, ImageSource, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, prelude::*, relative, rems,
};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use smallvec::SmallVec;

use crate::{
    buttons::{ButtonVariant, IconButton},
    data_display::{Avatar, Tone},
    forms::Run,
    i18n,
    lists::{SwipeAction, SwipeableListItem},
    menus::{ContextMenu, Menu},
    primitives::IconName,
    theme::{ActiveTheme, AvatarSize, ControlSize, Radius, TextSize},
    typography::{Ellipsis, LEADING, format},
};

/// How long after one message the next by the same author joins its run.
const RUN: SignedDuration = SignedDuration::from_mins(5);

/// Whether `next` joins the run of `before`: the same sender (by `sender_id` when both carry one, else `author`), the same day in `zone`, within five minutes.
fn continues(
    before: (Option<&str>, &str, Timestamp),
    next: (Option<&str>, &str, Timestamp),
    zone: &TimeZone,
) -> bool {
    let same_sender = match (before.0, next.0) {
        (Some(a), Some(b)) => a == b,
        _ => before.1 == next.1,
    };
    let gap = next.2.duration_since(before.2);
    let day = |at: Timestamp| at.to_zoned(zone.clone()).date();
    same_sender && gap >= SignedDuration::ZERO && gap <= RUN && day(before.2) == day(next.2)
}

/// A message in a chat: the author's picture, name and time over the words. After a message by the same author within five minutes, only the words, with the time in the gutter on hover. Reactions and a thread go in the footer.
#[derive(IntoElement)]
pub struct ChatMessage {
    id: ElementId,
    sender_id: Option<SharedString>,
    author: SharedString,
    at: Timestamp,
    time_label: Option<SharedString>,
    picture: Option<ImageSource>,
    after: Option<(Option<SharedString>, SharedString, Timestamp)>,
    grouped: Option<bool>,
    zone: Option<TimeZone>,
    body: SmallVec<[AnyElement; 2]>,
    footer: Option<AnyElement>,
    menu: Option<Menu>,
    on_reply: Option<Run>,
    on_delete: Option<Run>,
    on_swipe_reply: Option<Run>,
}

impl ChatMessage {
    pub fn new(id: impl Into<ElementId>, author: impl Into<SharedString>, at: Timestamp) -> Self {
        Self {
            id: id.into(),
            sender_id: None,
            author: author.into(),
            at,
            time_label: None,
            picture: None,
            after: None,
            grouped: None,
            zone: None,
            body: SmallVec::new(),
            footer: None,
            menu: None,
            on_reply: None,
            on_delete: None,
            on_swipe_reply: None,
        }
    }

    /// Shows caller-provided time text instead of deriving it from the timestamp.
    pub fn time_label(mut self, label: impl Into<SharedString>) -> Self {
        self.time_label = Some(label.into());
        self
    }

    pub fn sender_id(mut self, sender_id: impl Into<SharedString>) -> Self {
        self.sender_id = Some(sender_id.into());
        self
    }

    pub fn picture(mut self, source: impl Into<ImageSource>) -> Self {
        self.picture = Some(source.into());
        self
    }

    /// The message before this one, by its author and time.
    pub fn after(mut self, author: impl Into<SharedString>, at: Timestamp) -> Self {
        self.after = Some((None, author.into(), at));
        self
    }

    /// The message before this one, by its sender ID, author, and time.
    pub fn after_sender(
        mut self,
        sender_id: impl Into<SharedString>,
        author: impl Into<SharedString>,
        at: Timestamp,
    ) -> Self {
        self.after = Some((Some(sender_id.into()), author.into(), at));
        self
    }

    /// Explicit override for speaker grouping (collapses avatar and author header).
    pub fn grouped(mut self, grouped: bool) -> Self {
        self.grouped = Some(grouped);
        self
    }

    /// The zone its time and day read in; the system's otherwise.
    pub fn zone(mut self, zone: TimeZone) -> Self {
        self.zone = Some(zone);
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// A menu the message opens on a right click, or on a long press where there is no hover.
    pub fn context_menu(mut self, menu: Menu) -> Self {
        self.menu = Some(menu);
        self
    }

    pub fn on_reply(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reply = Some(Rc::new(handler));
        self
    }

    pub fn on_delete(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_delete = Some(Rc::new(handler));
        self
    }

    /// Wraps the message in a swipeable row that reveals a Reply action.
    pub fn on_swipe_reply(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_swipe_reply = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for ChatMessage {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

impl RenderOnce for ChatMessage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let compact = window.viewport_size().width < window.rem_size() * 12.;
        let theme = cx.theme();
        let colors = &theme.colors;
        let zone = self
            .zone
            .unwrap_or_else(|| format::system_zone("chat message"));
        let joined = self.grouped.unwrap_or_else(|| {
            self.after.as_ref().is_some_and(|(sid, author, then)| {
                continues(
                    (sid.as_deref(), author, *then),
                    (self.sender_id.as_deref(), &self.author, self.at),
                    &zone,
                )
            })
        });
        let time = match self.time_label.clone() {
            Some(label) => label,
            None => format::datetime(self.at, &zone, "%H:%M")
                .expect("a fixed pattern formats")
                .into(),
        };
        let group = SharedString::from(format!("chat-message-{}", self.id));
        let line = rems(theme.text_size(TextSize::Base).0 * LEADING);
        let gutter = div().flex_none().w(theme.avatar_size(AvatarSize::Md));
        let gutter = if joined {
            let named = self.id.clone();
            gutter
                .h(line)
                .flex()
                .items_center()
                .justify_center()
                .text_size(theme.text_size(TextSize::Xs))
                .text_color(colors.fg_subtle)
                .when(!theme.touch_mode, |gutter| {
                    gutter
                        .invisible()
                        .group_hover(group.clone(), |style| style.visible())
                })
                .child(
                    div()
                        .debug_selector(move || format!("run-time {named}"))
                        .child(time.clone()),
                )
        } else {
            let avatar =
                Avatar::new((self.id.clone(), "avatar"), self.author.clone()).size(AvatarSize::Md);
            gutter.child(match self.picture {
                Some(picture) => avatar.image(picture),
                None => avatar,
            })
        };
        let named = self.id.clone();
        let head = (!joined).then(|| {
            div()
                .debug_selector(move || format!("message-head {named}"))
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.fg)
                        .child(Ellipsis::new(self.author.clone())),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.fg_subtle)
                        .child(time),
                )
        });
        let named = self.id.clone();
        let actions = (self.on_reply.is_some() || self.on_delete.is_some()).then(|| {
            let reply_label = i18n::text(cx, "messaging.reply", &[]);
            let delete_label = i18n::text(cx, "messaging.delete", &[]);
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .when(!theme.touch_mode, |bar| {
                    bar.invisible()
                        .group_hover(group.clone(), |style| style.visible())
                })
                .when_some(self.on_reply, |bar, on_reply| {
                    let named = self.id.clone();
                    bar.child(
                        IconButton::new((named.clone(), "reply"), IconName::Reply)
                            .variant(ButtonVariant::Ghost)
                            .size(ControlSize::Sm)
                            .tooltip(reply_label)
                            .on_click(move |_, window, cx| on_reply(window, cx)),
                    )
                })
                .when_some(self.on_delete, |bar, on_delete| {
                    let named = self.id.clone();
                    bar.child(
                        IconButton::new((named.clone(), "delete"), IconName::Trash2)
                            .variant(ButtonVariant::Ghost)
                            .size(ControlSize::Sm)
                            .tooltip(delete_label)
                            .on_click(move |_, window, cx| on_delete(window, cx)),
                    )
                })
        });
        let content_id = self.id.clone();
        let row =
            div()
                .id(self.id.clone())
                .debug_selector(move || format!("message {named}"))
                .w_full()
                .min_w_0()
                .max_w_full()
                .group(group)
                .flex()
                .gap_3()
                .px_3()
                .when(compact, |row| {
                    row.px(theme.touch_spacing() * 0.5)
                        .gap(theme.touch_spacing())
                        .flex_col()
                })
                .map(|row| {
                    if joined {
                        row.py_0p5()
                    } else {
                        row.pt_2().pb_0p5()
                    }
                })
                .rounded(theme.radius(Radius::Md))
                .hover(|style| style.bg(colors.hover))
                .when(!compact || !joined, |row| row.child(gutter))
                .child(
                    div()
                        .flex_1()
                        .when(compact, |body| body.flex_none().w_full())
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .text_size(theme.text_size(TextSize::Base))
                        .line_height(relative(LEADING))
                        .children(head)
                        .child(
                            div()
                                .debug_selector(move || format!("message-content {content_id}"))
                                .min_w_0()
                                .whitespace_normal()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .text_color(colors.fg)
                                .children(self.body),
                        )
                        .children(self.footer.map(|footer| div().pt_1().child(footer)))
                        .children(actions.map(|actions| {
                            div().w_full().flex().justify_end().pt_1().child(actions)
                        })),
                )
                .into_any_element();
        let row = match self.on_swipe_reply {
            Some(on_swipe_reply) => SwipeableListItem::new((self.id.clone(), "swipe"), row)
                .action(
                    SwipeAction::new(
                        i18n::text(cx, "messaging.reply", &[]),
                        IconName::Reply,
                        move |window, cx| on_swipe_reply(window, cx),
                    )
                    .tone(Tone::Accent),
                )
                .into_any_element(),
            None => row,
        };
        // Open message menus by right-click or long-press when hover is unavailable.
        match self.menu {
            Some(menu) => ContextMenu::new((self.id.clone(), "context-menu"), menu)
                .child(row)
                .into_any_element(),
            None => row,
        }
    }
}

/// Where unread messages start: a rule and "New" in the danger tone.
#[derive(IntoElement, Default)]
pub struct UnreadDivider;

impl UnreadDivider {
    pub fn new() -> Self {
        Self
    }
}

impl RenderOnce for UnreadDivider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let danger = theme.colors.danger;
        div()
            .flex()
            .items_center()
            .gap_2()
            .py_1()
            .child(div().flex_1().border_t_1().border_color(danger))
            .child(
                div()
                    .flex_none()
                    .text_size(theme.text_size(TextSize::Xs))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(danger)
                    .child(i18n::text(cx, "messaging.unread_new", &[])),
            )
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn at(hour: i8, minute: i8, second: i8) -> Timestamp {
        date(2026, 9, 26)
            .at(hour, minute, second, 0)
            .to_zoned(TimeZone::UTC)
            .expect("a UTC time")
            .timestamp()
    }

    #[test]
    fn a_run_holds_one_author_for_five_minutes_of_a_day() {
        let joins = |before: (&str, Timestamp), next: (&str, Timestamp)| {
            continues(
                (None, before.0, before.1),
                (None, next.0, next.1),
                &TimeZone::UTC,
            )
        };
        assert!(joins(("Ana", at(9, 0, 0)), ("Ana", at(9, 4, 59))));
        assert!(joins(("Ana", at(9, 0, 0)), ("Ana", at(9, 5, 0))));
        assert!(!joins(("Ana", at(9, 0, 0)), ("Ana", at(9, 5, 1))));
        assert!(!joins(("Ana", at(9, 0, 0)), ("Ben", at(9, 1, 0))));
        assert!(
            !joins(("Ana", at(9, 1, 0)), ("Ana", at(9, 0, 0))),
            "an earlier message starts its own run"
        );
        let midnight = at(0, 1, 0) + SignedDuration::from_hours(24);
        assert!(
            !joins(("Ana", at(23, 58, 0)), ("Ana", midnight)),
            "a new day starts a new run"
        );
        assert!(
            !continues(
                (Some("u1"), "Kim", at(9, 0, 0)),
                (Some("u2"), "Kim", at(9, 1, 0)),
                &TimeZone::UTC
            ),
            "different sender IDs with the same display name never merge"
        );
        assert!(continues(
            (Some("u1"), "Kim", at(9, 0, 0)),
            (Some("u1"), "Kim", at(9, 1, 0)),
            &TimeZone::UTC
        ));
    }
}
