use std::rc::Rc;

use gpui::{
    App, ClipboardItem, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Task, Window, WindowHandle, div,
};

use super::{Hosted, open_hosted};
use crate::{
    buttons::{Button, ButtonVariant},
    layout::Collapsible,
    primitives::{Icon, IconName},
    theme::{ActiveTheme, IconSize, Radius, TextSize},
    typography::{Paragraph, Title},
};

type Action = Rc<dyn Fn(&mut Window, &mut App)>;

/// After a crash: what happened, the report, and a choice to send it.
#[derive(IntoElement, Clone)]
pub struct CrashReporter {
    name: SharedString,
    title: Option<SharedString>,
    summary: SharedString,
    report: SharedString,
    details: bool,
    send_label: SharedString,
    disabled: bool,
    on_copy: Option<Action>,
    on_send: Option<Action>,
    on_dismiss: Option<Action>,
}

impl CrashReporter {
    pub fn new(
        name: impl Into<SharedString>,
        summary: impl Into<SharedString>,
        report: impl Into<SharedString>,
    ) -> Self {
        Self {
            name: name.into(),
            title: None,
            summary: summary.into(),
            report: report.into(),
            details: false,
            send_label: "Send report".into(),
            disabled: false,
            on_copy: None,
            on_send: None,
            on_dismiss: None,
        }
    }

    /// Uses the caller's complete crash title instead of deriving one from the app name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Opens the report at first.
    pub fn details(mut self, open: bool) -> Self {
        self.details = open;
        self
    }

    pub fn send_label(mut self, label: impl Into<SharedString>) -> Self {
        self.send_label = label.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_copy(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(handler));
        self
    }

    pub fn on_send(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_send = Some(Rc::new(handler));
        self
    }

    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    pub fn open(self, cx: &mut App) -> Task<anyhow::Result<WindowHandle<Hosted<CrashReporter>>>> {
        let size = cx.theme().dialog_window();
        let window_title = self
            .title
            .clone()
            .unwrap_or_else(|| format!("{} crashed", self.name).into());
        open_hosted(window_title, size, self, cx)
    }
}

impl RenderOnce for CrashReporter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let initial = self.details;
        let shown = window.use_keyed_state("crash-details", cx, |_, _| initial);
        let open = *shown.read(cx);
        let title = self
            .title
            .clone()
            .unwrap_or_else(|| format!("{} quit unexpectedly", self.name).into());
        let theme = cx.theme();
        let colors = &theme.colors;
        let disabled = self.disabled;
        let action = |button: Button, action: Option<Action>| match action {
            Some(action) => button
                .disabled(disabled)
                .on_click(move |_, window, cx| action(window, cx)),
            None => button.disabled(true),
        };
        div()
            .id("crash-scroll")
            .h_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .px_8()
            .pb_6()
            .child(
                Icon::new(IconName::TriangleAlert)
                    .size(IconSize::Xl)
                    .color(colors.fg_muted),
            )
            .child(
                div()
                    .id("crash-title")
                    .role(Role::Heading)
                    .aria_label(title.clone())
                    .debug_selector({
                        let title = title.clone();
                        move || format!("shell-crash-title-{title}")
                    })
                    .child(Title::new(title)),
            )
            .child(Paragraph::new(self.summary))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .justify_between()
                    .child(
                        Button::new(
                            "crash-details",
                            if open { "Hide report" } else { "Show report" },
                        )
                        .disabled(disabled)
                        .debug_selector(|| {
                            format!("shell-crash-details-{}", if open { "hide" } else { "show" })
                        })
                        .variant(ButtonVariant::Link)
                        .trailing_icon(if open {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        })
                        .on_click(move |_, _, cx| {
                            if disabled {
                                return;
                            }
                            shown.update(cx, |open, cx| {
                                *open = !*open;
                                cx.notify();
                            })
                        }),
                    )
                    .child({
                        let report = self.report.clone();
                        let on_copy = self.on_copy.clone();
                        Button::new("crash-copy", "Copy report")
                            .disabled(disabled)
                            .debug_selector(|| "shell-crash-copy".into())
                            .variant(ButtonVariant::Ghost)
                            .icon(IconName::Copy)
                            .on_click(move |_, window, cx| {
                                if disabled {
                                    return;
                                }
                                log::info!("crash reporter: report copied");
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    report.to_string(),
                                ));
                                if let Some(on_copy) = &on_copy {
                                    on_copy(window, cx);
                                }
                            })
                    }),
            )
            .child(
                Collapsible::new("crash-report", open).child(
                    div()
                        .min_h(theme.pane_min())
                        .rounded(theme.radius(Radius::Md))
                        .border_1()
                        .border_color(colors.border)
                        .bg(colors.sunken)
                        .font_family(theme.mono_family.clone())
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.fg_muted)
                        .child(div().p_3().child(self.report)),
                ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(action(
                        Button::new("crash-dismiss", "Don't send")
                            .debug_selector(|| "shell-crash-dismiss".into())
                            .variant(ButtonVariant::Ghost),
                        self.on_dismiss,
                    ))
                    .child(action(
                        Button::new("crash-send", self.send_label.clone())
                            .debug_selector({
                                let label = self.send_label;
                                move || format!("shell-crash-send-{label}")
                            })
                            .primary(),
                        self.on_send,
                    )),
            )
    }
}
