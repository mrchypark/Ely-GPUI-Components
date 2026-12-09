use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::*,
};

use super::login::Run;
use crate::{
    buttons::{Button, ButtonVariant, ConfirmButton, ConfirmMode},
    data_display::{Badge, Tone},
    primitives::{Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize, TextSize},
};

type OnKey = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A place an account is signed in: its key, an icon for the device, the device and the app on it, where it is, when it was last seen, and whether it is this one.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub key: SharedString,
    pub icon: IconName,
    pub device: SharedString,
    pub client: SharedString,
    pub place: SharedString,
    pub seen: SharedString,
    pub current: bool,
}

/// Where an account is signed in, this device first. Each other one signs out on its own, or all of them at once after a second press.
#[derive(IntoElement)]
pub struct SessionList {
    id: ElementId,
    sessions: Vec<Session>,
    disabled: bool,
    on_sign_out: OnKey,
    on_sign_out_others: Option<Run>,
}

impl SessionList {
    pub fn new(
        id: impl Into<ElementId>,
        sessions: impl IntoIterator<Item = Session>,
        on_sign_out: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        let mut sessions: Vec<_> = sessions.into_iter().collect();
        assert!(
            sessions.iter().filter(|session| session.current).count() <= 1,
            "session list: two sessions are this device"
        );
        sessions.sort_by_key(|session| !session.current);
        Self {
            id: id.into(),
            sessions,
            disabled: false,
            on_sign_out: Rc::new(on_sign_out),
            on_sign_out_others: None,
        }
    }

    /// Shows "Sign out of all other devices" while there are others.
    pub fn on_sign_out_others(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_sign_out_others = Some(Rc::new(handler));
        self
    }

    /// Shows the sessions without allowing sign-out actions or focus.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for SessionList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let disabled = self.disabled;
        let on_sign_out = self.on_sign_out;
        let others = self.sessions.iter().any(|session| !session.current);
        let theme = cx.theme();
        let available = window.viewport_size().width;
        let compact = theme.touch_mode
            && (available < theme.touch_compact_width() || window.rem_size() * 10. > available);
        let rows = self.sessions.into_iter().enumerate().map(|(ix, session)| {
            let key = session.key.clone();
            let end = match session.current {
                true => Badge::new("This device")
                    .tone(Tone::Neutral)
                    .into_any_element(),
                false => {
                    let (key, out) = (session.key.clone(), on_sign_out.clone());
                    Button::new((id.clone(), format!("out-{}", session.key)), "Sign out")
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .full_width()
                        .debug_selector({
                            let selector = format!("session-{key}-action");
                            move || selector
                        })
                        .disabled(disabled)
                        .on_click(move |_, window, cx| {
                            log::info!("session list: sign out {key}");
                            out(&key, window, cx);
                        })
                        .into_any_element()
                }
            };
            let tag = format!("session-{}", session.key);
            let device = session.device.clone();
            let client = session.client.clone();
            let place = session.place.clone();
            let seen = session.seen.clone();
            let details = div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .debug_selector({
                            let selector = format!("session-{key}-device");
                            move || selector
                        })
                        .child(device),
                )
                .when(!client.is_empty(), |details| {
                    details.child(
                        div()
                            .debug_selector({
                                let selector = format!("session-{key}-client");
                                move || selector
                            })
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(theme.colors.fg_muted)
                            .child(client),
                    )
                })
                .when(!place.is_empty(), |details| {
                    details.child(
                        div()
                            .debug_selector({
                                let selector = format!("session-{key}-place");
                                move || selector
                            })
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(theme.colors.fg_muted)
                            .child(place),
                    )
                })
                .when(!seen.is_empty(), |details| {
                    details.child(
                        div()
                            .debug_selector({
                                let selector = format!("session-{key}-seen");
                                move || selector
                            })
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(theme.colors.fg_muted)
                            .child(seen),
                    )
                });

            div()
                .debug_selector(move || tag)
                .flex()
                .when(compact, |row| row.flex_col().items_stretch())
                .when(!compact, |row| row.items_center())
                .gap_3()
                .py_2p5()
                .when(ix > 0, |row| {
                    row.border_t_1().border_color(theme.colors.border)
                })
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .when(compact, |details| details.w_full())
                        .when(!compact, |details| details.flex_1())
                        .items_start()
                        .gap_3()
                        .child(
                            Icon::new(session.icon)
                                .size(IconSize::Md)
                                .color(theme.colors.fg_muted),
                        )
                        .child(div().flex_1().min_w_0().child(details)),
                )
                .child(
                    div()
                        .when(compact, |action| action.w_full())
                        .when(!compact, |action| action.flex_none())
                        .child(end),
                )
        });
        let everyone = self.on_sign_out_others.filter(|_| others).map(|run| {
            div()
                .pt_2()
                .w_full()
                .debug_selector(|| "session-others-action".into())
                .child(
                    ConfirmButton::new(
                        (id.clone(), "others"),
                        "Sign out of all other devices",
                        ConfirmMode::Twice,
                    )
                    .full_width()
                    .disabled(disabled)
                    .on_confirm(move |window, cx| {
                        log::info!("session list: sign out of the others");
                        run(window, cx);
                    }),
                )
        });
        div()
            .flex()
            .flex_col()
            .text_size(theme.text_size(TextSize::Sm))
            .children(rows)
            .children(everyone)
    }
}
