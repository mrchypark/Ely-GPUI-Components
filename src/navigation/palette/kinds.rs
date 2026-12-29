use std::{iter, ops::Range, rc::Rc};

use gpui::{App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, SharedString, Window};

use super::{Fit, Group, Palette, Row, fuzzy, marked, query_field};
use crate::{
    forms::{Choice, OnValue, Run},
    i18n,
    primitives::IconName,
    typography::KbdCombo,
};

pub(crate) use super::search::Search;
pub use super::search::{SearchFilter, SearchPalette};

/// Items that fit `query`, best first; ties go to the shorter text, then the given order.
fn ranked<T>(
    items: impl IntoIterator<Item = T>,
    query: &str,
    text: impl Fn(&T) -> &str,
) -> Vec<(T, Fit)> {
    let mut fits: Vec<(T, Fit)> = items
        .into_iter()
        .filter_map(|item| fuzzy(query, text(&item)).map(|fit| (item, fit)))
        .collect();
    fits.sort_by(|(a, fa), (b, fb)| {
        fb.score
            .cmp(&fa.score)
            .then(text(a).len().cmp(&text(b).len()))
    });
    fits
}

/// A command a palette runs.
#[derive(Clone, Debug)]
pub struct Command {
    pub value: SharedString,
    pub label: SharedString,
    pub icon: Option<IconName>,
    pub keys: Option<SharedString>,
    pub disabled: bool,
    pub selected: bool,
}

impl Command {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            icon: None,
            keys: None,
            disabled: false,
            selected: false,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Its chord in gpui key syntax, such as `"secondary-shift-p"`.
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    pub fn selected(mut self) -> Self {
        self.selected = true;
        self
    }

    fn row(&self, hits: Vec<Range<usize>>, cx: &App) -> Row {
        Row {
            value: self.value.clone(),
            name: self.label.clone(),
            icon: self.icon,
            label: marked(self.label.clone(), hits, cx),
            detail: None,
            end: self
                .keys
                .as_ref()
                .map(|keys| KbdCombo::new(keys).into_any_element()),
        }
    }
}

/// Commands in groups. Recent ones lead while the query is empty; a query ranks fuzzy matches and marks the letters that matched.
#[derive(IntoElement)]
pub struct CommandPalette {
    id: ElementId,
    usable_bounds: Option<Bounds<Pixels>>,
    groups: Vec<(SharedString, Vec<Command>)>,
    recent: Vec<SharedString>,
    selected: Option<SharedString>,
    disabled: bool,
    on_run: Option<OnValue>,
    on_close: Run,
}

impl CommandPalette {
    /// Render it while open; `on_close` runs on Escape, a click outside, or a run.
    pub fn new(
        id: impl Into<ElementId>,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            usable_bounds: None,
            groups: Vec::new(),
            recent: Vec::new(),
            selected: None,
            disabled: false,
            on_run: None,
            on_close: Rc::new(on_close),
        }
    }

    pub fn group(
        mut self,
        title: impl Into<SharedString>,
        commands: impl IntoIterator<Item = Command>,
    ) -> Self {
        self.groups
            .push((title.into(), commands.into_iter().collect()));
        self
    }

    /// Current usable rectangle in logical window coordinates.
    pub fn usable_bounds(mut self, bounds: Bounds<Pixels>) -> Self {
        self.usable_bounds = Some(bounds);
        self
    }

    /// Values of recent commands, newest first.
    pub fn recent(mut self, values: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.recent = values.into_iter().map(Into::into).collect();
        self
    }

    pub fn selected(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_run(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_run = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CommandPalette {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let placeholder = i18n::text(cx, "palette.command.placeholder", &[]);
        let input = query_field(&self.id, placeholder, window, cx);
        let query = input.read(cx).text().trim().to_string();
        let groups = if query.is_empty() {
            let find = |value: &SharedString| {
                let found = self
                    .groups
                    .iter()
                    .flat_map(|(_, commands)| commands)
                    .find(|command| command.value == *value);
                if found.is_none() {
                    log::error!("command palette {:?}: recent {value} is gone", self.id);
                }
                found
            };
            let recent = Group {
                title: Some(i18n::text(cx, "palette.recent", &[])),
                rows: self
                    .recent
                    .iter()
                    .filter_map(|value| Some(find(value)?.row(Vec::new(), cx)))
                    .collect(),
            };
            iter::once(recent)
                .chain(self.groups.iter().map(|(title, commands)| {
                    Group {
                        title: Some(title.clone()),
                        rows: commands
                            .iter()
                            .filter(|command| !self.recent.contains(&command.value))
                            .map(|command| command.row(Vec::new(), cx))
                            .collect(),
                    }
                }))
                .filter(|group| !group.rows.is_empty())
                .collect()
        } else {
            let mut found: Vec<(i32, Group)> = self
                .groups
                .iter()
                .filter_map(|(title, commands)| {
                    let fits = ranked(commands.iter(), &query, |command| &command.label[..]);
                    let best = fits.first()?.1.score;
                    let rows = fits
                        .into_iter()
                        .map(|(command, fit)| command.row(fit.hits, cx))
                        .collect();
                    Some((
                        best,
                        Group {
                            title: Some(title.clone()),
                            rows,
                        },
                    ))
                })
                .collect();
            found.sort_by(|(a, _), (b, _)| b.cmp(a));
            found.into_iter().map(|(_, group)| group).collect()
        };
        let selected = self.selected.or_else(|| {
            self.groups
                .iter()
                .flat_map(|(_, commands)| commands)
                .find(|command| command.selected)
                .map(|command| command.value.clone())
        });
        let disabled = self
            .groups
            .iter()
            .flat_map(|(_, commands)| commands)
            .filter(|command| command.disabled)
            .map(|command| command.value.clone())
            .collect();
        Palette {
            id: self.id,
            usable_bounds: self.usable_bounds,
            input,
            groups,
            start: 0,
            selected,
            disabled,
            enabled: !self.disabled,
            empty: i18n::text(cx, "palette.command.empty", &[]),
            on_pick: self.on_run,
            on_close: self.on_close,
        }
        .overlay(window, cx)
    }
}

// ponytail: the best 50; a longer query reaches the rest.
const SHOWN: usize = 50;

/// Files by path. A query ranks fuzzy matches over the whole path; recent files lead while it is empty.
#[path = "quick.rs"]
mod quick;
pub use quick::{QuickOpen, QuickSwitcher};
