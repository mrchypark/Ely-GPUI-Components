use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

mod columns;
pub(super) mod touch;

use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, UniformListScrollHandle, Window,
    accesskit::Toggled, div, prelude::*, uniform_list,
};

use super::{
    Cell, Column, FilterRule,
    body::{Body, Detail, Line, OnDetailChange, OnEdit, Select, sideways, sized},
    header::header,
    model::{filtered, page, range},
    rules::{groups, kept, sorted_by},
};
use crate::{
    forms::{A11yDisabled, CheckState, Editing, check_mark},
    layout::{on_axis, seeded::use_seeded},
    lists::{Pick, picked},
    navigation::Pagination,
    primitives::tab_stop,
    theme::{ActiveTheme, ControlSize, Density, TextSize},
    typography::Caption,
};

#[path = "table/grid.rs"]
mod grid;
#[path = "table/model.rs"]
mod model;
pub use model::{DataTable, Row};
pub(super) use model::{OnSortRequest, View};

impl RenderOnce for DataTable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let count = self.columns.len();
        for row in self.rows.iter() {
            assert_eq!(
                row.cells.len(),
                count,
                "row {} needs a cell per column",
                row.key
            );
        }
        if let Some(cells) = &self.footer_cells {
            assert_eq!(cells.len(), count, "footer needs a cell per column");
        }
        assert!(
            !(self.detail.is_some() && self.virtualized),
            "a virtualized table draws rows of one height, so rows cannot open"
        );
        assert!(
            !(self.group_by.is_some() && self.page_size.is_some()),
            "a grouped table is not paged"
        );
        let pinned_any = self.columns.iter().any(|column| column.pinned);
        assert!(
            !(pinned_any && (self.virtualized || self.detail.is_some())),
            "pinned columns need rows of one height in one list"
        );
        assert!(
            self.columns
                .iter()
                .all(|column| !column.pinned || column.width.is_some()),
            "a pinned column needs a width"
        );
        let view: Entity<View> =
            window.use_keyed_state((id.clone(), "view"), cx, |_, _| View::default());
        let paging = (
            self.query.clone(),
            self.filters.clone(),
            self.any,
            self.page_size,
        );
        view.update(cx, |view, _| {
            if view.paging.as_ref() != Some(&paging) {
                view.paging = Some(paging);
                view.page = 0;
            }
        });
        let sorting = use_seeded((id.clone(), "sort"), self.sorts.clone(), window, cx);
        let editor = window.use_keyed_state((id.clone(), "editor"), cx, |_, _| Editing::default());
        let focuses: Vec<Option<FocusHandle>> = (self.columns.iter())
            .map(|column| {
                let key = (id.clone(), format!("head-{}", column.key)).into();
                (column.sortable && !self.disabled).then(|| tab_stop(key, true, window, cx))
            })
            .collect();
        let narrowest = cx.theme().label_width() * 0.5;
        let rem = window.rem_size();
        let keys_now: Vec<SharedString> = self
            .columns
            .iter()
            .map(|column| column.key.clone())
            .collect();
        view.update(cx, |view, _| {
            view.narrowest = narrowest.to_pixels(rem);
            view.order.retain(|key| keys_now.contains(key));
            for key in &keys_now {
                if !view.order.contains(key) {
                    view.order.push(key.clone());
                }
            }
        });
        if view.read(cx).editing.is_some() && editor.read(cx).field().is_none() {
            view.update(cx, |view, _| view.editing = None);
        }
        let rows = self.rows;
        let columns = Rc::new(self.columns);
        let index = |key: &SharedString| columns.iter().position(|column| column.key == *key);
        let shown_columns: Vec<usize> = view
            .read(cx)
            .order
            .iter()
            .filter(|key| !self.hidden.contains(key))
            .filter_map(index)
            .collect();
        let sort: Vec<(usize, bool)> = sorting
            .read(cx)
            .value
            .iter()
            .filter_map(|(key, rising)| index(key).map(|col| (col, *rising)))
            .collect();
        let mut order = kept(
            &rows,
            &columns,
            filtered(&rows, &self.query),
            &self.filters,
            self.any,
        );
        if !sort.is_empty() {
            order = sorted_by(&rows, order, &sort, self.natural_text_sort);
        }
        let total = order.len();
        let (page_at, open, folded) = {
            let view = view.read(cx);
            (view.page, view.open.clone(), view.folded.clone())
        };
        let pages = self.page_size.map(|size| total.div_ceil(size).max(1));
        let page_at = pages.map_or(0, |pages| page_at.min(pages - 1));
        if view.read(cx).page != page_at {
            view.update(cx, |view, _| view.page = page_at);
        }
        let opens = self.detail.is_some();
        let mut lines = Vec::new();
        let mut ordered: Vec<SharedString> = Vec::new();
        let push_row = |ix: usize, position: usize, lines: &mut Vec<Line>| {
            lines.push(Line::Row { ix, position });
            if opens && open.contains(&rows[ix].key) {
                lines.push(Line::Detail { ix });
            }
        };
        match self.group_by.as_ref().and_then(|key| {
            let col = index(key);
            if col.is_none() {
                log::error!("data table {id:?}: no column {key} to group by; ungrouped");
            }
            col
        }) {
            Some(col) => {
                for (name, members) in groups(&rows, &order, col) {
                    let shut = folded.contains(&name);
                    lines.push(Line::Group {
                        name: name.clone(),
                        count: members.len(),
                        folded: shut,
                    });
                    if !shut {
                        for ix in members {
                            push_row(ix, ordered.len(), &mut lines);
                            ordered.push(rows[ix].key.clone());
                        }
                    }
                }
            }
            None => {
                ordered.extend(order.iter().map(|ix| rows[*ix].key.clone()));
                let offset = self.page_size.map_or(0, |size| page_at * size);
                let visible = match self.page_size {
                    Some(size) => page(&order, page_at, size).to_vec(),
                    None => order.clone(),
                };
                for (at, ix) in visible.into_iter().enumerate() {
                    push_row(ix, offset + at, &mut lines);
                }
            }
        }
        let visible: Rc<Vec<SharedString>> = Rc::new(
            lines
                .iter()
                .filter_map(|line| match line {
                    Line::Row { ix, .. } => Some(rows[*ix].key.clone()),
                    Line::Group { .. } | Line::Detail { .. } => None,
                })
                .collect(),
        );
        let ordered = Rc::new(ordered);
        let selected = self.selected.map(Rc::new);
        let disabled = self.disabled;
        let select: Option<Select> = selected.clone().map(|selected| {
            let (view, ordered, on_select, id) = (
                view.clone(),
                ordered.clone(),
                self.on_select.clone(),
                id.clone(),
            );
            Rc::new(
                move |position: usize, how: Pick, window: &mut Window, cx: &mut App| {
                    if disabled {
                        return;
                    }
                    let next = picked(&ordered, &selected, view.read(cx).anchor, position, how);
                    view.update(cx, |view, _| {
                        if how != Pick::Range {
                            view.anchor = position;
                        }
                    });
                    log::info!("data table {id:?}: {} selected", next.len());
                    if let Some(on_select) = &on_select {
                        on_select(&next, window, cx);
                    }
                },
            ) as Select
        });
        let theme = cx.theme();
        let height =
            gpui::rems(theme.touch_minimum(theme.table_row(self.density).to_pixels(rem)) / rem);
        let fitted = self.fit_content.then(|| {
            super::cell::fit_widths(
                &columns,
                &rows,
                self.footer_cells.as_deref().map(Vec::as_slice),
                window,
                cx,
            )
        });
        let widths: Rc<Vec<Option<Pixels>>> = Rc::new(
            columns
                .iter()
                .enumerate()
                .map(|(ix, column)| {
                    view.read(cx)
                        .widths
                        .get(&column.key)
                        .copied()
                        .or_else(|| column.width.map(|width| width.to_pixels(rem)))
                        .or_else(|| fitted.as_ref().map(|widths| widths[ix]))
                })
                .collect(),
        );
        let on_sort_request = self.on_sort_request.clone();
        let mut body = Body {
            id: id.clone(),
            view: view.clone(),
            columns: columns.clone(),
            widths: widths.clone(),
            rows: rows.clone(),
            lines: Rc::new(lines),
            selected: selected.clone(),
            select,
            detail: self.detail,
            on_detail_change: self.on_detail_change,
            open: Rc::new(open),
            editing: view.read(cx).editing.clone(),
            editor,
            on_edit: self.on_edit,
            disabled: self.disabled,
            ranges: Rc::new(
                columns
                    .iter()
                    .enumerate()
                    .map(|(col, column)| column.scale.then(|| range(&rows, col)).flatten())
                    .collect(),
            ),
            height,
            lead: gpui::rems(
                theme.touch_minimum(theme.control_height(ControlSize::Md).to_pixels(rem)) / rem,
            ),
            narrowest,
        };
        let tools = (!self.disabled)
            .then(|| touch::controls(&mut body, &shown_columns, window, cx))
            .flatten();
        let column_tools =
            columns::controls(&id, &view, &columns, &shown_columns, self.disabled, cx);
        let body = Rc::new(body);
        let all = selected.as_ref().map(|selected| {
            match visible.iter().filter(|key| selected.contains(key)).count() {
                0 => CheckState::Off,
                on if on == visible.len() => CheckState::On,
                _ => CheckState::Mixed,
            }
        });
        let on_select = self.on_select;
        let heads = |cols: &[usize], lead: bool, cx: &App| {
            let theme = cx.theme();
            let measured = view.clone();
            let names: Vec<_> = cols.iter().map(|col| columns[*col].key.clone()).collect();
            div()
                .on_children_prepainted(move |bounds, window, cx| {
                    columns::measure(&measured, &names, bounds, window, cx)
                })
                .flex()
                .items_center()
                .h(height)
                .border_b_1()
                .border_color(theme.colors.border)
                .when(lead, |row| {
                    row.when_some(all.zip(selected.clone()), |row, (state, selected)| {
                        let (visible, on_select) = (visible.clone(), on_select.clone());
                        row.child(
                            div()
                                .id((id.clone(), "all"))
                                .debug_selector(|| "table-select-all".into())
                                .role(Role::CheckBox)
                                .aria_label("Select all rows")
                                .aria_toggled(match state {
                                    CheckState::Off => Toggled::False,
                                    CheckState::On => Toggled::True,
                                    CheckState::Mixed => Toggled::Mixed,
                                })
                                .flex_none()
                                .w(body.lead)
                                .flex()
                                .justify_center()
                                .when(!disabled, |box_| {
                                    box_.cursor_pointer().on_click(move |_, window, cx| {
                                        let next: Vec<SharedString> = if state == CheckState::On {
                                            selected
                                                .iter()
                                                .filter(|key| !visible.contains(key))
                                                .cloned()
                                                .collect()
                                        } else {
                                            let mut next = (*selected).clone();
                                            next.extend(
                                                visible
                                                    .iter()
                                                    .filter(|key| !selected.contains(key))
                                                    .cloned(),
                                            );
                                            next
                                        };
                                        if let Some(on_select) = &on_select {
                                            on_select(&next, window, cx);
                                        }
                                    })
                                })
                                .child(check_mark(state, false, false, 0, cx))
                                .map(|control| {
                                    if disabled {
                                        A11yDisabled::new(control).into_any_element()
                                    } else {
                                        control.into_any_element()
                                    }
                                }),
                        )
                    })
                    .when(body.detail.is_some(), |row| {
                        row.child(div().flex_none().w(body.lead))
                    })
                })
                .children(cols.iter().map(|col| {
                    let head = header(
                        &id,
                        &view,
                        &sorting,
                        &columns[*col],
                        focuses[*col].clone(),
                        on_sort_request.clone(),
                        self.disabled,
                        cx,
                    );
                    let head = match widths[*col] {
                        Some(width) => head.w(width).flex_none(),
                        None => sized(head, &columns[*col], narrowest),
                    };
                    if disabled {
                        A11yDisabled::new(head).into_any_element()
                    } else {
                        head.into_any_element()
                    }
                }))
        };
        let footer_cells = self.footer_cells.clone();
        let figures = |cols: &[usize], lead: bool, cx: &App| {
            footer_cells
                .as_deref()
                .map(|cells| body.footer_cells(cells, cols, lead, cx))
                .or_else(|| body.figures(&order, cols, lead, cx))
        };
        let slide = view.read(cx).sideways.clone();
        let scroll = view.read(cx).scroll.clone();
        let table = grid::table_grid(
            &id,
            &slide,
            total,
            self.virtualized,
            pinned_any,
            &columns,
            &shown_columns,
            body.clone(),
            &scroll,
            rem,
            heads,
            figures,
            window,
            cx,
        );
        let pager = pages.map(|pages| {
            let size = self.page_size.expect("pages come from a page size");
            let status = match total {
                0 => "0 rows".to_string(),
                _ => {
                    let (first, last) = (page_at * size + 1, ((page_at + 1) * size).min(total));
                    format!("{first}–{last} of {total}")
                }
            };
            let (view, id, on_page_change) =
                (view.clone(), id.clone(), self.on_page_change.clone());
            div()
                .debug_selector(|| "table-pager".into())
                .flex()
                .flex_wrap()
                .min_w_0()
                .max_w_full()
                .gap_2()
                .items_center()
                .justify_between()
                .pt_3()
                .child(
                    div()
                        .id((id.clone(), "page-status"))
                        .role(Role::Label)
                        .aria_label(status.clone())
                        .child(Caption::new(status)),
                )
                .child(
                    Pagination::new((id.clone(), "pages"), page_at + 1, pages)
                        .disabled(self.disabled)
                        .on_change(move |page, window, cx| {
                            view.update(cx, |view, cx| {
                                view.page = page - 1;
                                log::info!("data table {id:?}: page {page}");
                                cx.notify();
                            });
                            if let Some(on_page_change) = &on_page_change {
                                on_page_change(page, size, window, cx);
                            }
                        }),
                )
        });
        self.base
            .id(id)
            .role(Role::Table)
            .aria_label("Data table")
            .flex()
            .flex_col()
            .children(column_tools)
            .children(tools)
            .child(table)
            .children(pager)
    }
}
