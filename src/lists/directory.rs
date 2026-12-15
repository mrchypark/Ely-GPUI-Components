use std::{cmp::Ordering, rc::Rc};

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*, rems,
};
use jiff::Timestamp;

use super::{ListItem, SelectableList};
use crate::{
    buttons::Button,
    forms::OnValue,
    layout::{on_axis, seeded::use_seeded},
    navigation::{Breadcrumb, Crumb},
    primitives::{Icon, IconName, file_icon},
    theme::{ActiveTheme, IconSize, TextSize},
    typography::{format, tabular},
};

#[cfg(all(test, feature = "test-support"))]
mod touch_tests;

#[path = "directory/model.rs"]
mod model;
pub use model::{DirEntry, DirectorySort, DirectorySortColumn, DirectorySortPolicy};
pub(crate) use model::{OnClimb, listed, natural_name, path_bar};
use model::{OnEntry, OnSort, ROW_CHROME, next_sort, ordered, path_bar_with_icons};
#[cfg(test)]
use model::{sorted, sorted_with_name};

/// A directory's entries in columns: name, size, and when each changed. Headers sort while keeping folders first; `RestoreOriginal` returns to caller order. Touch mode adds Open for the selected entry. Enter or a double press also opens; the path above climbs to an earlier level.
#[derive(IntoElement)]
pub struct DirectoryListing {
    id: ElementId,
    path: Vec<SharedString>,
    entries: Vec<DirEntry>,
    selected: Option<SharedString>,
    path_icons: Option<Vec<Option<SharedString>>>,
    open_on_click: bool,
    natural_name_sort: bool,
    sort: DirectorySort,
    sort_policy: DirectorySortPolicy,
    on_select: Option<OnValue>,
    on_sort: Option<OnSort>,
    on_open: Option<OnEntry>,
    on_climb: Option<OnClimb>,
    disabled: bool,
}

impl DirectoryListing {
    /// `path` names each level from the root down to this directory. An empty path omits the breadcrumb.
    pub fn new(
        id: impl Into<ElementId>,
        path: impl IntoIterator<Item = impl Into<SharedString>>,
        entries: impl IntoIterator<Item = DirEntry>,
    ) -> Self {
        let path: Vec<SharedString> = path.into_iter().map(Into::into).collect();
        Self {
            id: id.into(),
            path,
            entries: entries.into_iter().collect(),
            selected: None,
            path_icons: None,
            open_on_click: false,
            natural_name_sort: false,
            sort: DirectorySort::Ascending(DirectorySortColumn::Name),
            sort_policy: DirectorySortPolicy::Toggle,
            on_select: None,
            on_sort: None,
            on_open: None,
            on_climb: None,
            disabled: false,
        }
    }

    /// The entry picked, by caller key; one no longer listed marks none, yet still replaces a local pick.
    pub fn selected(mut self, key: impl Into<SharedString>) -> Self {
        let key = key.into();
        if !self.entries.iter().any(|entry| entry.key() == &key) {
            log::error!(
                "directory listing {:?}: no entry {key}; none picked",
                self.id
            );
        }
        self.selected = Some(key);
        self
    }

    /// Opens an enabled touch row on every press instead of showing the touch Open button.
    pub fn open_on_click(mut self, open_on_click: bool) -> Self {
        self.open_on_click = open_on_click;
        self
    }

    /// Prefixes path labels with caller glyph text and suppresses the default root icon.
    pub fn path_icons(mut self, path_icons: Vec<Option<SharedString>>) -> Self {
        self.path_icons = Some(path_icons);
        self
    }

    /// Sorts ASCII digit runs by numeric value; locale collation remains platform-specific.
    pub fn natural_name_sort(mut self, natural_name_sort: bool) -> Self {
        self.natural_name_sort = natural_name_sort;
        self
    }

    /// Sets the initial visible ordering. `Original` keeps the supplied entry order.
    pub fn sort(mut self, sort: DirectorySort) -> Self {
        self.sort = sort;
        self
    }

    /// Selects the two-state FileExplorer cycle or DataDirectory's original-order cycle.
    pub fn sort_policy(mut self, policy: DirectorySortPolicy) -> Self {
        self.sort_policy = policy;
        self
    }

    /// Gets the caller key of the entry picked.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Reports the clicked column and resulting sort after each header action.
    pub fn on_sort(
        mut self,
        handler: impl Fn(DirectorySortColumn, DirectorySort, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort = Some(Rc::new(handler));
        self
    }

    pub fn on_open(mut self, handler: impl Fn(&DirEntry, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// Gets the level pressed in the path, zero at the root.
    pub fn on_climb(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_climb = Some(Rc::new(handler));
        self
    }

    /// Keeps entries readable while stopping sorting, navigation, selection, and opening.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for DirectoryListing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let open_on_click = self.open_on_click;
        let path_icons = self.path_icons.clone();
        let natural_name_sort = self.natural_name_sort;
        let initial_sort = self.sort;
        let sort = window.use_keyed_state((self.id.clone(), "order"), cx, move |_, _| initial_sort);
        let picked = use_seeded((self.id.clone(), "picked"), self.selected, window, cx);
        let current_sort = *sort.read(cx);
        let entries = Rc::new(ordered(self.entries, current_sort, natural_name_sort));
        let theme = cx.theme();
        let touch = theme.touch_mode;
        let colors = &theme.colors;
        let (size_width, date_width) = (theme.label_width() * 0.5, theme.label_width() * 0.75);
        let least = theme.label_width()
            + size_width
            + date_width
            + theme.icon_size(IconSize::Md)
            + rems(ROW_CHROME);
        let now = Timestamp::now();
        let header = |label: &'static str, this: DirectorySortColumn| {
            let sort = sort.clone();
            let policy = self.sort_policy;
            let on_sort = self.on_sort.clone();
            let choose = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                let next = next_sort(*sort.read(cx), this, policy);
                sort.update(cx, |sort, cx| {
                    *sort = next;
                    log::info!("directory listing: sorted by {next:?}");
                    cx.notify();
                });
                if let Some(on_sort) = &on_sort {
                    on_sort(this, next, window, cx);
                }
            };
            if touch {
                return Button::new((self.id.clone(), label), label)
                    .debug_selector(move || format!("directory-sort-{label}"))
                    .aria_label(format!("Sort by {label}"))
                    .variant(crate::buttons::ButtonVariant::Ghost)
                    .size(crate::theme::ControlSize::Sm)
                    .disabled(disabled)
                    .when(current_sort.column() == Some(this), |button| {
                        button.trailing_icon(if current_sort.ascending() == Some(true) {
                            IconName::ArrowUpNarrowWide
                        } else {
                            IconName::ArrowDownWideNarrow
                        })
                    })
                    .on_click(choose)
                    .into_any_element();
            }
            div()
                .id((self.id.clone(), label))
                .debug_selector(move || format!("directory-sort-{label}"))
                .flex()
                .items_center()
                .gap_1()
                .when(!disabled, |header| {
                    header
                        .cursor_pointer()
                        .hover(|style| style.text_color(colors.fg))
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(choose)
                })
                .child(label)
                .when(current_sort.column() == Some(this), |header| {
                    header.child(
                        Icon::new(if current_sort.ascending() == Some(true) {
                            IconName::ArrowUpNarrowWide
                        } else {
                            IconName::ArrowDownWideNarrow
                        })
                        .size(IconSize::Xs)
                        .color(colors.fg_muted),
                    )
                })
                .into_any_element()
        };
        let heading = div()
            .flex()
            .when(touch, |heading| heading.flex_wrap())
            .items_center()
            .gap_3()
            .px_3()
            .py_1p5()
            .border_b_1()
            .border_color(colors.border)
            .text_size(theme.text_size(TextSize::Xs))
            .text_color(colors.fg_muted)
            .child(
                div()
                    .debug_selector(|| "listing-name".into())
                    .when(!touch, |name| name.flex_1())
                    .when(touch, |name| name.flex_none())
                    .child(header("Name", DirectorySortColumn::Name)),
            )
            .child(
                div()
                    .when(!touch, |size| size.w(size_width))
                    .flex()
                    .justify_end()
                    .child(header("Size", DirectorySortColumn::Size)),
            )
            .child(
                div()
                    .when(!touch, |date| date.w(date_width))
                    .flex()
                    .justify_end()
                    .child(header("Modified", DirectorySortColumn::Modified)),
            );
        let list = entries.iter().enumerate().fold(
            SelectableList::new((self.id.clone(), "entries"))
                .disabled(disabled)
                .selected(picked.read(cx).value.clone()),
            |list, (ix, entry)| {
                let size = entry.formatted_size();
                let modified = entry.formatted_modified(now);
                let accessibility_description = [
                    ((entry.size.is_some()
                        || entry
                            .size_label
                            .as_ref()
                            .is_some_and(|label| !label.trim().is_empty()))
                        && !size.trim().is_empty())
                    .then_some(size.as_str()),
                    (!modified.trim().is_empty()).then_some(modified.as_str()),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
                let metadata_selector = entry.key().clone();
                let size_selector = entry.key().clone();
                let date_selector = entry.key().clone();
                let cells = div()
                    .debug_selector(move || format!("directory-metadata-{metadata_selector}"))
                    .flex()
                    .text_size(theme.text_size(TextSize::Sm))
                    .line_height(gpui::relative(crate::typography::LEADING))
                    .text_color(colors.fg_muted)
                    .when(touch, |cells| {
                        cells
                            .w_full()
                            .max_w_full()
                            .flex_col()
                            .items_start()
                            .gap_y_1()
                            .min_w_0()
                    })
                    .when(!touch, |cells| cells.gap_3())
                    .child(
                        tabular(div())
                            .debug_selector(move || format!("directory-size-{size_selector}"))
                            .min_w_0()
                            .when(!touch, |size| size.w(size_width).flex())
                            .when(touch, |size| {
                                size.w_full().max_w_full().whitespace_normal().text_left()
                            })
                            .justify_end()
                            .child(size),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("directory-modified-{date_selector}"))
                            .min_w_0()
                            .when(!touch, |date| date.w(date_width).flex())
                            .when(touch, |date| {
                                date.w_full().max_w_full().whitespace_normal().text_left()
                            })
                            .justify_end()
                            .child(modified.clone()),
                    );
                let selector = entry.key().clone();
                let glyph_selector = entry.key().clone();
                let leading = div()
                    .debug_selector(move || format!("directory-entry-{selector}"))
                    .when(touch, |icon| {
                        icon.min_h(theme.touch_minimum(gpui::Pixels::ZERO))
                    })
                    .flex()
                    .items_center();
                let leading = if let Some(glyph) = &entry.icon_glyph {
                    leading.child(
                        div()
                            .debug_selector(move || format!("directory-glyph-{glyph_selector}"))
                            .text_color(colors.fg_muted)
                            .child(glyph.clone()),
                    )
                } else {
                    leading.child(
                        Icon::new(if entry.is_folder() {
                            IconName::Folder
                        } else {
                            file_icon(&entry.name, cx)
                        })
                        .size(IconSize::Md)
                        .color(colors.fg_muted),
                    )
                };
                let item =
                    ListItem::new((self.id.clone(), format!("entry-{ix}")), entry.name.clone())
                        .leading(leading)
                        .trailing(cells)
                        .trailing_below(touch)
                        .wrap_text(true)
                        .accessibility_description(accessibility_description);
                list.row(entry.key().clone(), item)
            },
        );
        let list = if open_on_click {
            list.activate_on_click()
        } else {
            list
        };
        let open = (touch && !open_on_click).then(|| {
            let selected = picked
                .read(cx)
                .value
                .as_ref()
                .and_then(|key| entries.iter().find(|entry| entry.key() == key).cloned());
            let on_open = self.on_open.clone();
            Button::new((self.id.clone(), "open"), "Open")
                .debug_selector(|| "directory-open".into())
                .disabled(disabled || selected.is_none() || on_open.is_none())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    if let (Some(entry), Some(on_open)) = (&selected, &on_open) {
                        on_open(entry, window, cx);
                    }
                })
        });
        let (store, shown, on_open) = (picked.clone(), entries.clone(), self.on_open);
        let on_select = self.on_select;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children((!self.path.is_empty()).then(|| {
                path_bar_with_icons(
                    (self.id.clone(), "path"),
                    &self.path,
                    path_icons.as_deref(),
                    self.on_climb,
                    disabled,
                )
            }))
            .children(open.map(|button| div().flex().child(button)))
            .child(
                on_axis(div().id((self.id.clone(), "sideways")).overflow_x_scroll()).child(
                    div()
                        .flex()
                        .flex_col()
                        .when(!touch, |listing| listing.min_w(least))
                        .when(touch, |listing| listing.w_full().min_w_0())
                        .child(heading)
                        .child(
                            list.on_change(move |keys, window, cx| {
                                let Some(key) = keys.first() else {
                                    return;
                                };
                                store.update(cx, |picked, cx| {
                                    picked.value = Some(key.clone());
                                    cx.notify();
                                });
                                if let Some(on_select) = &on_select {
                                    on_select(key, window, cx);
                                }
                            })
                            .on_activate(move |key, window, cx| {
                                let entry = shown
                                    .iter()
                                    .find(|entry| entry.key() == key)
                                    .expect("a listed entry");
                                if let Some(on_open) = &on_open {
                                    on_open(entry, window, cx);
                                }
                            }),
                        ),
                ),
            )
    }
}

#[path = "directory/tests.rs"]
#[cfg(test)]
mod tests;
