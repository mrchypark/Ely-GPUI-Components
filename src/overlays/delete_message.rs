use std::rc::Rc;

use gpui::{
    App, Bounds, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Role, SharedString,
    Styled, Window, div, prelude::*,
};

use super::{Dialog, dialogs::said};
use crate::{
    buttons::{Button, ButtonVariant},
    forms::Run,
    i18n,
    theme::{ActiveTheme, TextSize},
};

/// Two-tier message deletion dialog: Cancel, Delete for me, and optional Delete for everyone.
#[derive(IntoElement)]
pub struct DeleteMessageDialog {
    id: ElementId,
    usable_bounds: Option<Bounds<Pixels>>,
    title: Option<SharedString>,
    message: Option<SharedString>,
    status: Option<SharedString>,
    busy: bool,
    on_delete_for_me: Option<Run>,
    on_delete_for_everyone: Option<Run>,
    on_close: Run,
}

impl DeleteMessageDialog {
    pub fn new(
        id: impl Into<ElementId>,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            usable_bounds: None,
            title: None,
            message: None,
            status: None,
            busy: false,
            on_delete_for_me: None,
            on_delete_for_everyone: None,
            on_close: Rc::new(on_close),
        }
    }

    pub fn usable_bounds(mut self, bounds: Bounds<Pixels>) -> Self {
        self.usable_bounds = Some(bounds);
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn status(mut self, status: impl Into<SharedString>) -> Self {
        self.status = Some(status.into());
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn on_delete_for_me(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_delete_for_me = Some(Rc::new(handler));
        self
    }

    pub fn on_delete_for_everyone(
        mut self,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_delete_for_everyone = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for DeleteMessageDialog {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let title = self
            .title
            .unwrap_or_else(|| i18n::text(cx, "messaging.delete_title", &[]));
        let cancel = i18n::text(cx, "dialog.cancel", &[]);
        let for_me = i18n::text(cx, "messaging.delete_for_me", &[]);
        let for_everyone = i18n::text(cx, "messaging.delete_for_everyone", &[]);
        let (id, busy, on_close) = (self.id.clone(), self.busy, self.on_close);
        let (cancel_id, me_id, all_id) = (
            (id.clone(), "cancel"),
            (id.clone(), "for-me"),
            (id.clone(), "for-everyone"),
        );
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .when_some(self.message, |body, message| {
                body.child(said(&id, None, message, cx))
            })
            .when_some(self.status, |body, status| {
                body.child(
                    div()
                        .id((id.clone(), "status"))
                        .role(Role::Label)
                        .aria_label(status.clone())
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.danger)
                        .child(status),
                )
            });
        Dialog::new(self.id, title, move |window, cx| on_close(window, cx))
            .when_some(self.usable_bounds, |dialog, bounds| {
                dialog.usable_bounds(bounds)
            })
            .when(busy, |dialog| dialog.held())
            .child(body)
            .action(move |close| {
                Button::new(cancel_id, cancel)
                    .variant(ButtonVariant::Ghost)
                    .disabled(busy)
                    .on_click(move |_, window, cx| close(window, cx))
            })
            .when_some(self.on_delete_for_me, |dialog, on_me| {
                let id = id.clone();
                dialog.action(move |close| {
                    Button::new(me_id, for_me)
                        .variant(ButtonVariant::Secondary)
                        .disabled(busy)
                        .debug_selector(|| "delete-message-for-me".into())
                        .on_click(move |_, window, cx| {
                            log::info!("delete message dialog {id:?}: for me");
                            close(window, cx);
                            on_me(window, cx);
                        })
                })
            })
            .when_some(self.on_delete_for_everyone, |dialog, on_all| {
                dialog.action(move |close| {
                    Button::new(all_id, for_everyone)
                        .variant(ButtonVariant::Danger)
                        .disabled(busy)
                        .debug_selector(|| "delete-message-for-everyone".into())
                        .on_click(move |_, window, cx| {
                            log::info!("delete message dialog {id:?}: for everyone");
                            close(window, cx);
                            on_all(window, cx);
                        })
                })
            })
    }
}
