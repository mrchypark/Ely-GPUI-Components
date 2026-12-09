use std::{cell::Cell, collections::BTreeSet, ops::Range, rc::Rc};

use gpui::{App, Bounds, ElementId, Entity, Pixels, SharedString, Window};

use crate::{
    forms::Run,
    layout::seeded::{Seeded, use_seeded},
    navigation::fuzzy,
    primitives::IconName,
};

pub(super) type PanelsChange = Rc<dyn Fn(&[Bounds<Pixels>])>;

/// What a row does when chosen.
#[derive(Clone)]
pub(super) enum Kind {
    Run,
    Check(bool),
    Radio(bool),
    Sub(Menu),
}

/// One row of a menu. Its keys are shown, not bound.
#[derive(Clone)]
pub struct MenuItem {
    pub(super) label: SharedString,
    pub(super) icon: Option<IconName>,
    pub(super) keys: Option<SharedString>,
    pub(super) kind: Kind,
    pub(super) disabled: bool,
    pub(super) on_click: Option<Run>,
    pub(super) hits: Vec<Range<usize>>,
}

/// Seeded local checks for hosts that opt into caller-owned menu selection.
#[derive(Clone)]
pub struct MenuSelection(Entity<Seeded<BTreeSet<String>>>);

impl MenuSelection {
    pub fn seeded(
        id: impl Into<ElementId>,
        seed: BTreeSet<String>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        Self(use_seeded(id, seed, window, cx))
    }

    pub fn contains(&self, key: &str, cx: &App) -> bool {
        self.0.read(cx).value.contains(key)
    }

    pub fn toggle(&self, key: String, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            if !state.value.insert(key.clone()) {
                state.value.remove(&key);
            }
            cx.notify();
        });
    }

    pub fn select(&self, scope: &str, key: String, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            state.value.retain(|value| !value.starts_with(scope));
            state.value.insert(key);
            cx.notify();
        });
    }
}

impl MenuItem {
    fn with(label: impl Into<SharedString>, kind: Kind) -> Self {
        Self {
            label: label.into(),
            icon: None,
            keys: None,
            kind,
            disabled: false,
            on_click: None,
            hits: Vec::new(),
        }
    }

    pub fn new(label: impl Into<SharedString>) -> Self {
        Self::with(label, Kind::Run)
    }

    /// A row with a check; the owner flips `checked` in `on_click`.
    pub fn check(label: impl Into<SharedString>, checked: bool) -> Self {
        Self::with(label, Kind::Check(checked))
    }

    /// One of a set; the owner moves `selected` in `on_click`.
    pub fn radio(label: impl Into<SharedString>, selected: bool) -> Self {
        Self::with(label, Kind::Radio(selected))
    }

    /// A row that opens `menu` beside it.
    pub fn submenu(label: impl Into<SharedString>, menu: Menu) -> Self {
        Self::with(label, Kind::Sub(menu))
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Its chord at the row's end, in gpui key syntax.
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

#[derive(Clone)]
pub(super) enum Entry {
    Item(MenuItem),
    Separator,
    Heading(SharedString),
}

/// Rows, separators and titled groups. A row can open a submenu.
#[derive(Clone, Default)]
pub struct Menu {
    pub(super) entries: Vec<Entry>,
    pub(super) usable_bounds: Option<Bounds<Pixels>>,
    pub(super) on_open_change: Option<Rc<dyn Fn(bool)>>,
    pub(super) on_panels_change: Option<PanelsChange>,
    pub(super) dismiss: MenuDismiss,
}

/// A handle that closes a menu from outside its host.
#[derive(Clone, Default)]
pub struct MenuDismiss {
    requested: Rc<Cell<bool>>,
}

impl MenuDismiss {
    /// Asks the open menu to close. The host closes it on its next render.
    pub fn request(&self) {
        self.requested.set(true);
    }

    /// Whether a close was asked for, clearing the request.
    pub(super) fn take(&self) -> bool {
        self.requested.replace(false)
    }

    /// Whether a close was asked for, keeping the request.
    #[cfg(test)]
    pub(super) fn is_requested(&self) -> bool {
        self.requested.get()
    }
}

impl Menu {
    /// Observe root open/close, including teardown; callback is synchronous and retained for that session.
    pub fn on_open_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Observe open panel bounds, root first; empty when closed. Callback is synchronous and must not reenter App.
    pub fn on_panels_change(mut self, handler: impl Fn(&[Bounds<Pixels>]) + 'static) -> Self {
        self.on_panels_change = Some(Rc::new(handler));
        self
    }

    /// A handle that can close this menu from outside its host.
    pub fn dismiss_handle(&self) -> MenuDismiss {
        self.dismiss.clone()
    }

    /// Window-local usable area for this menu and all its submenu panels.
    pub fn usable_bounds(mut self, bounds: Bounds<Pixels>) -> Self {
        self.usable_bounds = Some(bounds);
        self
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    /// A non-actionable heading without an implied separator.
    pub fn heading(mut self, title: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Heading(title.into()));
        self
    }

    /// A titled run of rows, set off from the rows before it.
    pub fn group(
        mut self,
        title: impl Into<SharedString>,
        items: impl IntoIterator<Item = MenuItem>,
    ) -> Self {
        if !self.entries.is_empty() {
            self.entries.push(Entry::Separator);
        }
        self.entries.push(Entry::Heading(title.into()));
        self.entries.extend(items.into_iter().map(Entry::Item));
        self
    }

    pub(super) fn item_at(&self, ix: usize) -> Option<&MenuItem> {
        match self.entries.get(ix) {
            Some(Entry::Item(item)) => Some(item),
            _ => None,
        }
    }

    /// The next enabled row from `from`, stepping by `by` and wrapping.
    pub(super) fn step(&self, from: Option<usize>, by: isize) -> Option<usize> {
        let count = self.entries.len() as isize;
        let mut at = from.map_or(if by > 0 { -1 } else { count }, |at| at as isize);
        for _ in 0..count {
            at = (at + by).rem_euclid(count);
            if self.item_at(at as usize).is_some_and(|item| !item.disabled) {
                return Some(at as usize);
            }
        }
        None
    }

    /// The rows whose labels fit `query`, best first, with the letters that matched. All of it for an empty query.
    pub(super) fn filtered(&self, query: &str) -> Menu {
        if query.is_empty() {
            return self.clone();
        }
        let mut found: Vec<(i32, MenuItem)> = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item(item) => fuzzy(query, &item.label).map(|fit| {
                    let item = MenuItem {
                        hits: fit.hits,
                        ..item.clone()
                    };
                    (fit.score, item)
                }),
                _ => None,
            })
            .collect();
        found.sort_by(|(a, _), (b, _)| b.cmp(a));
        Menu {
            usable_bounds: self.usable_bounds,
            on_open_change: self.on_open_change.clone(),
            on_panels_change: self.on_panels_change.clone(),
            dismiss: self.dismiss.clone(),
            entries: found
                .into_iter()
                .map(|(_, item)| Entry::Item(item))
                .collect(),
        }
    }
}
