use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, prelude::*,
};

use super::{FileIcon, OnEntry, explorer::OnPath};
use crate::{
    forms::{OnValue, reveal, revealer},
    layout::on_axis,
    lists::{DirEntry, ListItem, SelectableList},
    primitives::{Icon, IconName},
    theme::{ActiveTheme, IconSize, Radius},
};

/// The columns' scroll, and the deepest column it last brought into view.
#[derive(Default)]
struct Walk {
    scroll: ScrollHandle,
    revealed: Option<usize>,
    viewport_width: Pixels,
}

/// Each folder along the path as a column, the next folder on the path lit in it and the pick lit in the last. A pick of a folder goes into it; a pick of a file closes the columns past its own and picks it; Enter or a double press opens a file. A new deepest column scrolls into view.
#[allow(clippy::too_many_arguments)]
pub(super) fn columns(
    id: ElementId,
    path: Rc<[SharedString]>,
    levels: Vec<Vec<DirEntry>>,
    selected: Option<SharedString>,
    disabled: bool,
    (go, select, open): (OnPath, OnValue, OnEntry),
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let walk = window.use_keyed_state((id.clone(), "walk"), cx, |_, _| Walk::default());
    let last = levels.len() - 1;
    let shown = reveal(&walk, |walk| &mut walk.revealed, true, last, cx);
    let scroll = walk.read(cx).scroll.clone();
    let theme = cx.theme();
    let colors = &theme.colors;
    let sizes = theme.files();
    let levels = Rc::new(levels);
    let columns: Vec<_> = levels
        .iter()
        .enumerate()
        .map(|(depth, entries)| {
            let folder = path[..=depth].join("/");
            let rows = entries.iter().enumerate().fold(
                SelectableList::new((id.clone(), format!("column-{folder}"))),
                |list, (ix, entry)| {
                    let row = ListItem::new(
                        (id.clone(), format!("row-{folder}-{ix}")),
                        entry.name().clone(),
                    )
                    .wrap_text(true)
                    .leading(FileIcon::entry(entry))
                    .when(entry.is_folder(), |row| {
                        row.trailing(
                            Icon::new(IconName::ChevronRight)
                                .size(IconSize::Xs)
                                .color(colors.fg_subtle),
                        )
                    });
                    list.row(entry.key().clone(), row)
                },
            );
            let lit = match depth < last {
                true => entries
                    .iter()
                    .find(|entry| entry.is_folder() && entry.name() == &path[depth + 1])
                    .map(|entry| entry.key().clone()),
                false => selected.clone(),
            };
            let (go, select, path, picked) =
                (go.clone(), select.clone(), path.clone(), levels.clone());
            let (open, opened) = (open.clone(), levels.clone());
            div()
                .debug_selector(move || format!("file-columns-level-{depth}"))
                .flex_none()
                .w(sizes.column)
                .when(theme.touch_mode, |column| {
                    column.w_full().min_w_0().max_w_full()
                })
                .h_full()
                .p_1()
                .border_r_1()
                .border_color(colors.border)
                .child(
                    rows.selected(lit)
                        .disabled(disabled)
                        .size_full()
                        .on_change(move |keys, window, cx| {
                            let Some(key) = keys.first() else {
                                return;
                            };
                            let entry = picked[depth]
                                .iter()
                                .find(|entry| entry.key() == key)
                                .expect("a listed entry");
                            if entry.is_folder() {
                                let inside: Vec<SharedString> = path[..=depth]
                                    .iter()
                                    .cloned()
                                    .chain([entry.name().clone()])
                                    .collect();
                                return go(&inside, window, cx);
                            }
                            if depth < last {
                                go(&path[..=depth], window, cx);
                            }
                            select(key, window, cx);
                        })
                        .on_activate(move |key, window, cx| {
                            let entry = opened[depth]
                                .iter()
                                .find(|entry| entry.key() == key)
                                .expect("a listed entry");
                            if !entry.is_folder() {
                                open(entry, window, cx);
                            }
                        }),
                )
        })
        .collect();
    let measured = walk.clone();
    on_axis(
        div()
            .id(id)
            .relative()
            .debug_selector(|| "file-columns".into())
            .h(sizes.columns)
            .flex()
            .overflow_x_scroll()
            .track_scroll(&scroll)
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(colors.border)
            .children(columns)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        if measured.read(cx).viewport_width != bounds.size.width {
                            measured.update(cx, |walk, cx| {
                                walk.viewport_width = bounds.size.width;
                                walk.revealed = None;
                                cx.notify();
                            });
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .when_some(shown, |row, (ix, done)| {
                row.child(revealer(&scroll, ix, done))
            }),
    )
}
