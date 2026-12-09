use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window,
    div, prelude::*,
};

use crate::{
    buttons::{ButtonVariant, IconButton},
    forms::Checkbox,
    i18n,
    navigation::{Group, Palette, Row, fuzzy, marked, query_field},
    primitives::{Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize, Radius, TextSize},
    typography::{Ellipsis, ExternalLink, KbdCombo},
};

/// A project opened before: its name, where it lives, its branch, when it was last opened, and whether it is pinned.
#[path = "welcome_projects.rs"]
mod projects;
use projects::OnIndex;
pub use projects::{Project, ProjectSwitcher, RecentProjects};
#[cfg(test)]
use projects::{fit, ordered};

/// A way to start from the welcome page: its icon, words and keys.
#[derive(Clone, Debug, PartialEq)]
pub struct StartAction {
    pub icon: IconName,
    pub label: SharedString,
    pub keys: Option<SharedString>,
}

/// A task shown on a welcome page, with its command and last reported status.
#[derive(Clone, Debug, PartialEq)]
pub struct WelcomeTask {
    label: SharedString,
    command: Option<SharedString>,
    status: Option<SharedString>,
}

/// A help destination shown on a welcome page.
#[derive(Clone, Debug, PartialEq)]
pub struct WelcomeHelp {
    label: SharedString,
    url: SharedString,
}

type OnFlag = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The first page an editor shows: ways to start, recent projects, and whether to show it at startup.
#[derive(IntoElement)]
pub struct WelcomePage {
    id: ElementId,
    title: SharedString,
    tagline: SharedString,
    actions: Vec<StartAction>,
    tasks: Vec<WelcomeTask>,
    help: Vec<WelcomeHelp>,
    recent: Option<AnyElement>,
    show_at_start: bool,
    disabled: bool,
    on_action: Option<OnIndex>,
    on_task: Option<OnIndex>,
    on_show: Option<OnFlag>,
}

impl WelcomePage {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        tagline: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            tagline: tagline.into(),
            actions: Vec::new(),
            tasks: Vec::new(),
            help: Vec::new(),
            recent: None,
            show_at_start: true,
            disabled: false,
            on_action: None,
            on_task: None,
            on_show: None,
        }
    }

    pub fn action(
        mut self,
        icon: IconName,
        label: impl Into<SharedString>,
        keys: Option<&str>,
    ) -> Self {
        self.actions.push(StartAction {
            icon,
            label: label.into(),
            keys: keys.map(|keys| keys.to_string().into()),
        });
        self
    }

    /// A task with optional command and status text.
    pub fn task(
        mut self,
        label: impl Into<SharedString>,
        command: Option<&str>,
        status: Option<&str>,
    ) -> Self {
        self.tasks.push(WelcomeTask {
            label: label.into(),
            command: command.map(Into::into),
            status: status.map(Into::into),
        });
        self
    }

    /// An external help link.
    pub fn help(mut self, label: impl Into<SharedString>, url: impl Into<SharedString>) -> Self {
        self.help.push(WelcomeHelp {
            label: label.into(),
            url: url.into(),
        });
        self
    }

    /// Recent projects, usually a `RecentProjects`.
    pub fn recent(mut self, recent: impl IntoElement) -> Self {
        self.recent = Some(recent.into_any_element());
        self
    }

    pub fn show_at_start(mut self, show: bool) -> Self {
        self.show_at_start = show;
        self
    }

    /// Makes actions, tasks, help links, and the startup preference inert.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_action(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    pub fn on_task(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_task = Some(Rc::new(handler));
        self
    }

    pub fn on_show(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_show = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for WelcomePage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let compact = window.viewport_size().width
            < theme
                .touch_compact_width()
                .max((theme.label_width() * 4.).to_pixels(window.rem_size()));
        let heading = |words: &'static str| {
            div()
                .text_size(theme.text_size(TextSize::Xs))
                .font_weight(FontWeight::MEDIUM)
                .text_color(colors.fg_subtle)
                .child(words)
        };
        let actions = self.actions.iter().enumerate().map(|(ix, action)| {
            let pick = (!self.disabled).then(|| self.on_action.clone()).flatten();
            div()
                .id((self.id.clone(), format!("action-{ix}")))
                .debug_selector(|| format!("welcome-page-action-{ix}"))
                .flex()
                .when(compact, |row| row.flex_col().items_start().gap_1())
                .when(!compact, |row| row.items_center().gap_2())
                .px_2()
                .py_1()
                .rounded(theme.radius(Radius::Md))
                .cursor_pointer()
                .text_color(colors.link)
                .hover(|row| row.bg(colors.hover))
                .when_some(pick, |row, pick| {
                    row.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(move |_, window, cx| pick(ix, window, cx))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(compact, |label| label.w_full())
                        .child(Icon::new(action.icon).size(IconSize::Sm).color(colors.link))
                        .child(
                            div()
                                .debug_selector(|| format!("welcome-page-action-label-{ix}"))
                                .flex_1()
                                .min_w_0()
                                .child(action.label.clone()),
                        ),
                )
                .children(action.keys.as_ref().map(|keys| {
                    div()
                        .debug_selector(|| format!("welcome-page-action-shortcut-{ix}"))
                        .child(KbdCombo::new(keys))
                }))
        });
        let tasks = self.tasks.iter().enumerate().map(|(ix, task)| {
            let run = (!self.disabled).then(|| self.on_task.clone()).flatten();
            div()
                .id((self.id.clone(), format!("task-{ix}")))
                .debug_selector(|| format!("welcome-page-task-{ix}"))
                .flex()
                .flex_col()
                .gap_0p5()
                .px_2()
                .py_1()
                .rounded(theme.radius(Radius::Md))
                .when(run.is_some(), |row| {
                    row.cursor_pointer().hover(|row| row.bg(colors.hover))
                })
                .when_some(run, |row, run| {
                    row.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(move |_, window, cx| run(ix, window, cx))
                })
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(task.label.clone()),
                )
                .children(task.command.as_ref().map(|command| {
                    div()
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.fg_muted)
                        .child(command.clone())
                }))
                .children(task.status.as_ref().map(|status| {
                    div()
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.fg_subtle)
                        .child(status.clone())
                }))
        });
        let help = self.help.iter().enumerate().map(|(ix, help)| {
            if self.disabled {
                div()
                    .id((self.id.clone(), format!("help-{ix}")))
                    .debug_selector(|| format!("welcome-page-help-{ix}"))
                    .text_color(colors.fg_muted)
                    .child(help.label.clone())
                    .into_any_element()
            } else {
                div()
                    .debug_selector(|| format!("welcome-page-help-{ix}"))
                    .child(ExternalLink::new(
                        (self.id.clone(), format!("help-{ix}")),
                        help.label.clone(),
                        help.url.clone(),
                    ))
                    .into_any_element()
            }
        });
        let show = Checkbox::new((self.id.clone(), "show"), self.show_at_start)
            .label("Show this page at startup")
            .disabled(self.disabled);
        let show = match self.on_show {
            Some(on_show) => show.on_change(move |on, window, cx| on_show(on, window, cx)),
            None => show,
        };
        div()
            .id((self.id.clone(), "body"))
            .debug_selector(|| "welcome-page-body".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap_8()
            .when(compact, |body| body.p_4())
            .when(!compact, |body| body.p_8())
            .text_size(theme.text_size(TextSize::Sm))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .debug_selector(|| "welcome-page-title".into())
                            .text_size(theme.text_size(TextSize::Xxl))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.fg)
                            .child(self.title),
                    )
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Md))
                            .text_color(colors.fg_muted)
                            .child(self.tagline),
                    ),
            )
            .child(
                div()
                    .flex()
                    .when(compact, |layout| layout.flex_col().gap_6())
                    .when(!compact, |layout| layout.gap_12())
                    .child(
                        div()
                            .when(compact, |column| column.w_full().min_w_0())
                            .when(!compact, |column| column.w(theme.label_width() * 2.5))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(heading("Start"))
                            .children(actions)
                            .child(heading("Tasks"))
                            .children(tasks)
                            .child(heading("Help"))
                            .children(help),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(compact, |column| column.w_full())
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(heading("Recent"))
                            .children(self.recent),
                    ),
            )
            .child(show)
    }
}

#[cfg(test)]
mod tests;
