use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*,
};

use super::badges::GitStatusBadge;
use crate::{
    buttons::{Button, ButtonVariant, IconButton},
    forms::{Checkbox, Input, Submit, TextInput},
    i18n,
    lists::GitStatus,
    primitives::{FocusRing, IconName},
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
    typography::{Ellipsis, tabular},
};

/// A changed file: path, status, and lines changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    pub path: SharedString,
    pub status: GitStatus,
    /// Added and removed lines; None when not counted.
    pub lines: Option<(usize, usize)>,
}

/// What a changes list asks for a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeAction {
    Stage,
    Unstage,
    Discard,
    Open,
}

type OnAction = Rc<dyn Fn(&SharedString, ChangeSection, ChangeAction, &mut Window, &mut App)>;
type OnAll = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The part of the work tree listing a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeSection {
    Conflicted,
    Staged,
    Unstaged,
    Untracked,
    Ignored,
}

impl ChangeSection {
    fn key(self) -> &'static str {
        match self {
            Self::Conflicted => "git.changes.conflicted",
            Self::Staged => "git.changes.staged",
            Self::Unstaged => "git.changes.unstaged",
            Self::Untracked => "git.changes.untracked",
            Self::Ignored => "git.changes.ignored",
        }
    }
}

/// Work tree files in five sections, each with its actions.
#[derive(IntoElement)]
pub struct ChangesList {
    id: ElementId,
    conflicted: Vec<Changed>,
    staged: Vec<Changed>,
    unstaged: Vec<Changed>,
    untracked: Vec<Changed>,
    ignored: Vec<Changed>,
    on_action: Option<OnAction>,
    on_all: Option<OnAll>,
    selected: Option<(ChangeSection, SharedString)>,
    disabled: bool,
}

impl ChangesList {
    pub fn new(
        id: impl Into<ElementId>,
        staged: impl IntoIterator<Item = Changed>,
        unstaged: impl IntoIterator<Item = Changed>,
    ) -> Self {
        Self {
            id: id.into(),
            conflicted: Vec::new(),
            staged: staged.into_iter().collect(),
            unstaged: unstaged.into_iter().collect(),
            untracked: Vec::new(),
            ignored: Vec::new(),
            on_action: None,
            on_all: None,
            selected: None,
            disabled: false,
        }
    }

    /// Files both sides changed; listed first, opened only.
    pub fn conflicted(mut self, files: impl IntoIterator<Item = Changed>) -> Self {
        self.conflicted = files.into_iter().collect();
        self
    }

    /// Untracked files, staged one by one.
    pub fn untracked(mut self, files: impl IntoIterator<Item = Changed>) -> Self {
        self.untracked = files.into_iter().collect();
        self
    }

    /// Files Git ignores; listed last, opened only.
    pub fn ignored(mut self, files: impl IntoIterator<Item = Changed>) -> Self {
        self.ignored = files.into_iter().collect();
        self
    }

    /// The file shown as current, in its section.
    pub fn selected(mut self, section: ChangeSection, path: impl Into<SharedString>) -> Self {
        self.selected = Some((section, path.into()));
        self
    }

    pub fn on_action(
        mut self,
        handler: impl Fn(&SharedString, ChangeSection, ChangeAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    /// True stages every change; false unstages every staged one.
    pub fn on_all(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_all = Some(Rc::new(handler));
        self
    }

    /// Shows changes without allowing open, stage, unstage, discard, or bulk actions.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ChangesList {
    fn row(&self, file: &Changed, section: ChangeSection, compact: bool, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let (folder, name) = match file.path.rsplit_once('/') {
            Some((folder, name)) => (folder.to_string(), name.to_string()),
            None => (String::new(), file.path.to_string()),
        };
        let group = SharedString::from(format!("change-{section:?}-{}", file.path));
        let action = |key: &str, icon, words: &str, act: ChangeAction| {
            let words = i18n::text(cx, words, &[]);
            let (on_action, path) = (self.on_action.clone(), file.path.clone());
            IconButton::new(
                (self.id.clone(), format!("{key}-{section:?}-{}", file.path)),
                icon,
            )
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .debug_selector({
                let selector = format!("changes-{key}-{section:?}-{}", file.path);
                move || selector
            })
            .disabled(self.disabled)
            .tooltip(words)
            .when_some(on_action, |button, on_action| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_action(&path, section, act, window, cx)
                })
            })
        };
        let (open, path) = (self.on_action.clone(), file.path.clone());
        let picked = self
            .selected
            .as_ref()
            .is_some_and(|(at, chosen)| *at == section && *chosen == file.path);
        let name_selector = format!("changes-name-{section:?}-{}", file.path);
        let metadata_selector = format!("changes-metadata-{section:?}-{}", file.path);
        let actions_selector = format!("changes-actions-{section:?}-{}", file.path);
        let name = if compact {
            div()
                .debug_selector(move || name_selector)
                .flex_1()
                .min_w_0()
                .text_color(colors.fg)
                .when(file.status == GitStatus::Deleted, |name| {
                    name.line_through()
                })
                .child(Ellipsis::new(name))
                .into_any_element()
        } else {
            div()
                .debug_selector(move || name_selector)
                .flex_none()
                .text_color(colors.fg)
                .when(file.status == GitStatus::Deleted, |name| {
                    name.line_through()
                })
                .child(name)
                .into_any_element()
        };
        let status = || {
            div()
                .flex_none()
                .debug_selector({
                    let selector = format!("changes-status-{section:?}-{}", file.path);
                    move || selector
                })
                .child(GitStatusBadge::new(
                    (self.id.clone(), format!("status-{section:?}-{}", file.path)),
                    file.status,
                ))
        };
        let metadata = if compact {
            div()
                .flex()
                .debug_selector(move || metadata_selector)
                .w_full()
                .min_w_0()
                .flex_col()
                .items_stretch()
                .gap(theme.touch_spacing())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(status())
                        .child(name),
                )
                .children((!folder.is_empty()).then(|| {
                    div()
                        .debug_selector({
                            let selector = format!("changes-folder-{section:?}-{}", file.path);
                            move || selector
                        })
                        .w_full()
                        .min_w_0()
                        .text_color(colors.fg_subtle)
                        .child(Ellipsis::new(folder))
                }))
                .into_any_element()
        } else {
            div()
                .flex()
                .debug_selector(move || metadata_selector)
                .flex_1()
                .min_w_0()
                .items_baseline()
                .gap_2()
                .child(name)
                .children((!folder.is_empty()).then(|| {
                    div()
                        .debug_selector({
                            let selector = format!("changes-folder-{section:?}-{}", file.path);
                            move || selector
                        })
                        .flex_1()
                        .min_w_0()
                        .text_color(colors.fg_subtle)
                        .child(Ellipsis::new(folder))
                }))
                .into_any_element()
        };
        div()
            .id((self.id.clone(), format!("row-{section:?}-{}", file.path)))
            .debug_selector({
                let selector = format!("changes-row-{section:?}-{}", file.path);
                move || selector
            })
            .group(group.clone())
            .role(Role::ListItem)
            .aria_label(file.path.clone())
            .aria_selected(picked)
            .when(!self.disabled, |row| row.tab_index(0))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_ring(cx)
            .when(picked, |row| row.bg(colors.selection))
            .flex()
            .when(compact, |row| {
                row.flex_col()
                    .items_stretch()
                    .gap(theme.touch_spacing())
                    .p_2()
            })
            .when(!compact, |row| row.items_center().gap_2().px_2().py_1())
            .rounded(theme.radius(Radius::Sm))
            .when(!self.disabled, |row| {
                row.cursor_pointer().hover(|row| row.bg(colors.hover))
            })
            .when_some(open.filter(|_| !self.disabled), |row, open| {
                row.on_click(move |_, window, cx| {
                    open(&path, section, ChangeAction::Open, window, cx)
                })
            })
            .when(!compact, |row| row.child(status()))
            .child(metadata)
            .child(
                div()
                    .flex()
                    .debug_selector(move || actions_selector)
                    .when(compact, |actions| actions.w_full().justify_end())
                    .when(!compact, |actions| actions.flex_none())
                    .child(action(
                        "open",
                        IconName::FileText,
                        "git.changes.open",
                        ChangeAction::Open,
                    ))
                    .when(
                        matches!(section, ChangeSection::Unstaged | ChangeSection::Untracked),
                        |actions| {
                            actions.child(action(
                                "discard",
                                IconName::RotateCcw,
                                "git.changes.discard",
                                ChangeAction::Discard,
                            ))
                        },
                    )
                    .when(section == ChangeSection::Staged, |actions| {
                        actions.child(action(
                            "unstage",
                            IconName::Minus,
                            "git.changes.unstage",
                            ChangeAction::Unstage,
                        ))
                    })
                    .when(
                        matches!(section, ChangeSection::Unstaged | ChangeSection::Untracked),
                        |actions| {
                            actions.child(action(
                                "stage",
                                IconName::Plus,
                                "git.changes.stage",
                                ChangeAction::Stage,
                            ))
                        },
                    ),
            )
            .children(file.lines.map(|(added, removed)| {
                tabular(div().flex_none().text_color(colors.fg_subtle))
                    .child(format!("+{added} −{removed}"))
            }))
            .into_any_element()
    }

    fn section(
        &self,
        section: ChangeSection,
        files: &[Changed],
        compact: bool,
        cx: &App,
    ) -> Option<AnyElement> {
        if files.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let colors = theme.colors.clone();
        // Only staged and changed files move all at once.
        let all = match section {
            ChangeSection::Staged => Some((IconName::Minus, "git.changes.unstage_all", false)),
            ChangeSection::Unstaged => Some((IconName::Plus, "git.changes.stage_all", true)),
            _ => None,
        };
        let on_all = self.on_all.clone();
        let button = all.map(|(icon, key, stage)| {
            IconButton::new((self.id.clone(), format!("all-{section:?}")), icon)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .debug_selector({
                    let selector = format!("changes-all-{section:?}");
                    move || selector
                })
                .disabled(self.disabled)
                .tooltip(i18n::text(cx, key, &[]))
                .when_some(on_all.filter(|_| !self.disabled), |button, on_all| {
                    button.on_click(move |_, window, cx| on_all(stage, window, cx))
                })
        });
        let heading_selector = format!("changes-heading-{section:?}");
        let count_selector = format!("changes-count-{section:?}");
        let controls_selector = format!("changes-header-controls-{section:?}");
        let header_selector = format!("changes-header-{section:?}");
        Some(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .debug_selector(move || header_selector)
                        .flex()
                        .flex_row()
                        .when(compact, |header| {
                            header
                                .flex_col()
                                .items_stretch()
                                .gap(theme.touch_spacing())
                                .p_2()
                        })
                        .when(!compact, |header| {
                            header.items_center().gap_2().px_2().py_1()
                        })
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.fg_muted)
                        .child(
                            div()
                                .debug_selector(move || heading_selector)
                                .when(compact, |heading| heading.w_full().min_w_0())
                                .when(!compact, |heading| heading.flex_1().min_w_0())
                                .font_weight(FontWeight::MEDIUM)
                                .child(i18n::text(cx, section.key(), &[])),
                        )
                        .child(
                            div()
                                .debug_selector(move || controls_selector)
                                .flex()
                                .flex_row()
                                .items_center()
                                .when(!compact, |controls| controls.flex_none().min_w_0())
                                .when(compact, |controls| controls.items_center().gap_2())
                                .when(!compact, |controls| controls.gap_2())
                                .child(
                                    tabular(div().debug_selector(move || count_selector))
                                        .child(files.len().to_string()),
                                )
                                .children(button),
                        ),
                )
                .children(
                    files
                        .iter()
                        .map(|file| self.row(file, section, compact, cx)),
                )
                .into_any_element(),
        )
    }
}

impl RenderOnce for ChangesList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let compact = theme.touch_mode
            && window.viewport_size().width
                < theme.touch_compact_width().max(window.rem_size() * 37.5);
        let sections = [
            self.section(ChangeSection::Conflicted, &self.conflicted, compact, cx),
            self.section(ChangeSection::Staged, &self.staged, compact, cx),
            self.section(ChangeSection::Unstaged, &self.unstaged, compact, cx),
            self.section(ChangeSection::Untracked, &self.untracked, compact, cx),
            self.section(ChangeSection::Ignored, &self.ignored, compact, cx),
        ];
        div()
            .flex()
            .flex_col()
            .when(compact, |list| list.w_full())
            .gap_2()
            .text_size(theme.text_size(TextSize::Sm))
            .children(sections.into_iter().flatten())
    }
}

/// A subject's comfortable length, and its most.
const SUBJECT: (usize, usize) = (50, 72);

type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// A commit message, its counted subject, body, and button.
#[path = "commit_input.rs"]
mod commit_input;
pub use commit_input::CommitInput;
