use std::{collections::HashSet, rc::Rc};

use gpui::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    Pixels, Rems, Role, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, accesskit::Toggled, div, prelude::*, transparent_black,
};

use super::{Align, Column, Row, cell::draw, model::tint, table::View};
use crate::{
    forms::{A11yDisabled, CheckState, Editing, Input, check_mark},
    layout::on_axis,
    lists::Pick,
    primitives::Disclosure,
    theme::{ActiveTheme, ControlSize, TextSize},
};

pub(super) type Select = Rc<dyn Fn(usize, Pick, &mut Window, &mut App)>;
pub(super) type Detail = Rc<dyn Fn(&SharedString, &mut Window, &mut App) -> AnyElement>;
pub(super) type OnDetailChange = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>;
pub(super) type OnEdit =
    Rc<dyn Fn(&SharedString, &SharedString, &SharedString, &mut Window, &mut App)>;

/// Gives a cell its column's width: fixed, or a share of what is left.
pub(super) fn sized<E: Styled>(cell: E, column: &Column, narrowest: Rems) -> E {
    let cell = match column.width {
        Some(width) => cell.w(width).flex_none(),
        None => cell.flex_1().min_w(narrowest),
    };
    if column.align == Align::End {
        cell.justify_end()
    } else {
        cell
    }
}

/// A box a table's columns scroll sideways in, tracked by `handle`; a plain wheel passes to the page.
pub(super) fn sideways(id: &ElementId, handle: &ScrollHandle) -> Stateful<Div> {
    on_axis(
        div()
            .id((id.clone(), "sideways"))
            .debug_selector(|| "table-sideways".into())
            .w_full()
            .min_w_0()
            .overflow_x_scroll()
            .track_scroll(handle),
    )
}

/// What the body draws, one after another.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Line {
    Group {
        name: SharedString,
        count: usize,
        folded: bool,
    },
    Row {
        ix: usize,
        position: usize,
    },
    Detail {
        ix: usize,
    },
}

/// What drawing lines needs, shared by pages and by a long table's list.
pub(super) struct Body {
    pub id: ElementId,
    pub view: Entity<View>,
    pub columns: Rc<Vec<Column>>,
    pub widths: Rc<Vec<Option<Pixels>>>,
    pub rows: Rc<Vec<Row>>,
    pub lines: Rc<Vec<Line>>,
    pub selected: Option<Rc<Vec<SharedString>>>,
    pub select: Option<Select>,
    pub detail: Option<Detail>,
    pub on_detail_change: Option<OnDetailChange>,
    pub open: Rc<HashSet<SharedString>>,
    pub editing: Option<(SharedString, SharedString)>,
    pub editor: Entity<Editing>,
    pub on_edit: Option<OnEdit>,
    pub ranges: Rc<Vec<Option<(f64, f64)>>>,
    pub height: Rems,
    pub lead: Rems,
    pub narrowest: Rems,
    pub disabled: bool,
}

impl Body {
    /// How wide the leading cells stand: a box to select, a disclosure to expand.
    pub(super) fn lead_width(&self) -> Rems {
        self.lead * (usize::from(self.select.is_some()) + usize::from(self.detail.is_some())) as f32
    }

    /// The least width columns `cols` draw in: fixed widths, the narrowest share for the rest, and the leading cells.
    pub(super) fn least(&self, cols: &[usize], lead: bool, rem: Pixels) -> Pixels {
        let start = match lead {
            true => self.lead_width().to_pixels(rem),
            false => Pixels::ZERO,
        };
        cols.iter().fold(start, |sum, col| {
            sum + match (self.widths[*col], self.columns[*col].width) {
                (Some(width), _) => width,
                (None, Some(width)) => width.to_pixels(rem),
                (None, None) => self.narrowest.to_pixels(rem),
            }
        })
    }

    /// Line `at` over columns `cols`; `lead` draws the leading cells.
    pub(super) fn line(
        &self,
        at: usize,
        cols: &[usize],
        lead: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        match self.lines[at].clone() {
            Line::Group {
                name,
                count,
                folded,
            } => self.group(name, count, folded, lead, cx),
            Line::Row { ix, position } => self.row(ix, position, cols, lead, cx),
            Line::Detail { ix } => {
                let key = self.rows[ix].key.clone();
                let detail = self
                    .detail
                    .clone()
                    .expect("a detail line comes from a detail");
                let content = detail(&key, window, cx);
                let colors = &cx.theme().colors;
                div()
                    .min_w_full()
                    .pl(self.lead_width())
                    .pr_3()
                    .py_3()
                    .bg(colors.sunken)
                    .border_b_1()
                    .border_color(colors.border)
                    .child(content)
                    .into_any_element()
            }
        }
    }

    fn group(
        &self,
        name: SharedString,
        count: usize,
        folded: bool,
        lead: bool,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let row = div()
            .id((self.id.clone(), format!("group-{name}-{lead}")))
            .min_w_full()
            .h(self.height)
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .bg(colors.sunken)
            .border_b_1()
            .border_color(colors.border)
            .text_size(theme.text_size(TextSize::Sm));
        if !lead {
            return row.into_any_element();
        }
        let view = self.view.clone();
        let title = if name.is_empty() {
            SharedString::from("—")
        } else {
            name.clone()
        };
        let row = row
            .child(Disclosure::new(
                (self.id.clone(), format!("fold-{title}")),
                !folded,
            ))
            .child(
                div()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(colors.fg)
                    .child(title),
            )
            .child(div().text_color(colors.fg_subtle).child(count.to_string()));
        if self.disabled {
            return row.into_any_element();
        }
        row.cursor_pointer()
            .on_click(move |_, _, cx| {
                view.update(cx, |view, cx| {
                    if !view.folded.remove(&name) {
                        view.folded.insert(name.clone());
                    }
                    cx.notify();
                })
            })
            .into_any_element()
    }

    fn row(&self, ix: usize, position: usize, cols: &[usize], lead: bool, cx: &App) -> AnyElement {
        let key = self.rows[ix].key.clone();
        let on = self
            .selected
            .as_ref()
            .is_some_and(|selected| selected.contains(&key));
        let theme = cx.theme();
        let colors = &theme.colors;
        let press = self.select.clone().filter(|_| !self.disabled);
        let open = self.open.contains(&key);
        let named = key.clone();
        let checkbox_label = self.rows[ix]
            .cells
            .first()
            .map(|cell| format!("Select {}", cell.accessible_text()))
            .unwrap_or_else(|| "Select row".to_string());
        div()
            .id((self.id.clone(), format!("row-{key}-{lead}")))
            .debug_selector(move || format!("table-row {named}"))
            .role(Role::Row)
            .flex()
            .items_center()
            .min_w_full()
            .h(self.height)
            .border_b_1()
            .border_color(colors.border)
            .text_size(theme.text_size(TextSize::Sm))
            .text_color(colors.fg)
            .when(on, |row| row.bg(colors.active))
            .when(!on, |row| {
                row.hover(|style| style.bg(colors.hover))
                    // A phone never hovers, so the press itself shows the row pressed.
                    .active(|style| style.bg(colors.hover))
            })
            .when(self.selected.is_some() && lead, |row| {
                let check = div()
                    .id((self.id.clone(), format!("select-{key}")))
                    .debug_selector({
                        let key = key.clone();
                        move || format!("table-select-{key}")
                    })
                    .flex_none()
                    .w(self.lead)
                    .role(Role::CheckBox)
                    .aria_label(checkbox_label)
                    .aria_toggled(match on {
                        true => Toggled::True,
                        false => Toggled::False,
                    })
                    .flex()
                    .justify_center()
                    .child(check_mark(
                        if on { CheckState::On } else { CheckState::Off },
                        false,
                        false,
                        0,
                        cx,
                    ));
                let check = check.when_some(
                    self.select.clone().filter(|_| !self.disabled),
                    |check, select| {
                        check.cursor_pointer().on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            select(position, Pick::Toggle, window, cx);
                        })
                    },
                );
                row.child(if self.disabled {
                    A11yDisabled::new(check).into_any_element()
                } else {
                    check.into_any_element()
                })
            })
            .when(self.detail.is_some() && lead, |row| {
                let (view, key, name, on_detail_change) = (
                    self.view.clone(),
                    key.clone(),
                    key.clone(),
                    self.on_detail_change.clone(),
                );
                let detail_name = if key.is_empty() {
                    self.rows[ix]
                        .cells
                        .first()
                        .map(|cell| cell.accessible_text())
                        .unwrap_or_else(|| "row".into())
                } else {
                    key.clone()
                };
                let debug_name = name.clone();
                let control = div()
                    .id((self.id.clone(), format!("expand-{name}")))
                    .flex_none()
                    .w(self.lead)
                    .when(theme.touch_mode, |cell| cell.h_full())
                    .debug_selector(move || format!("table-expand {debug_name}"))
                    .role(Role::Button)
                    .aria_label(format!("Expand details for {detail_name}"))
                    .aria_expanded(open)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!self.disabled, |control| {
                        control.cursor_pointer().on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            let opened = !view.read(cx).open.contains(&key);
                            view.update(cx, |view, cx| {
                                if opened {
                                    view.open.insert(key.clone());
                                } else {
                                    view.open.remove(&key);
                                }
                                cx.notify();
                            });
                            if let Some(on_detail_change) = &on_detail_change {
                                on_detail_change(&key, opened, window, cx);
                            }
                        })
                    })
                    .child(Disclosure::new(
                        (self.id.clone(), format!("open-{name}")),
                        open,
                    ));
                row.child(if self.disabled {
                    A11yDisabled::new(control).into_any_element()
                } else {
                    control.into_any_element()
                })
            })
            .when_some(press, |row, press| {
                row.cursor_pointer().on_click(move |event, window, cx| {
                    let held = event.modifiers();
                    let how = match (held.shift, held.platform) {
                        (true, _) => Pick::Range,
                        (false, true) => Pick::Toggle,
                        _ => Pick::One,
                    };
                    press(position, how, window, cx);
                })
            })
            .children(cols.iter().map(|col| self.cell(ix, *col, cx)))
            .into_any_element()
    }

    fn cell(&self, ix: usize, col: usize, cx: &App) -> AnyElement {
        let (row, column) = (&self.rows[ix], &self.columns[col]);
        let cell = &row.cells[col];
        let colors = &cx.theme().colors;
        let editing = self
            .editing
            .as_ref()
            .is_some_and(|(key, at)| *key == row.key && *at == column.key);
        let tinted = self.ranges[col]
            .zip(cell.number())
            .map(|(range, value)| tint(value, range, colors));
        let frame = div()
            .id((self.id.clone(), format!("cell-{}-{col}", row.key)))
            .debug_selector({
                let key = row.key.clone();
                let at = column.key.clone();
                move || format!("table-cell {key} {at}")
            })
            .role(Role::Cell)
            .aria_label(format!("{}: {}", column.title, cell.accessible_text()))
            .h_full()
            .flex()
            .min_w_0()
            .items_center()
            .px_3()
            .border_x_1()
            .border_color(transparent_black());
        let frame = match self.widths[col] {
            Some(width) => frame
                .w(width)
                .flex_none()
                .when(column.align == Align::End, |cell| cell.justify_end()),
            None => sized(frame, column, self.narrowest),
        };
        let content = match editing.then(|| self.editor.read(cx).field()).flatten() {
            Some(field) => {
                let editor = self.editor.clone();
                div()
                    .w_full()
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            editor.update(cx, |editing, cx| editing.finish(true, window, cx));
                        }
                    })
                    .child(Input::new(&field).size(ControlSize::Sm))
                    .into_any_element()
            }
            None => draw(
                cell,
                column,
                (self.id.clone(), format!("draw-{}-{col}", row.key)).into(),
                cx,
            ),
        };
        frame
            .when(
                cx.theme().touch_mode
                    && self.view.read(cx).touch_target.as_ref()
                        == Some(&(row.key.clone(), column.key.clone())),
                |frame| frame.border_color(colors.accent),
            )
            .when_some(tinted, |cell, bg| cell.bg(bg))
            .when(
                !self.disabled && column.editable && !editing && self.on_edit.is_some(),
                |frame| {
                    let (view, editor, on_edit) = (
                        self.view.clone(),
                        self.editor.clone(),
                        self.on_edit.clone().expect("checked"),
                    );
                    let (key, at, words) = (row.key.clone(), column.key.clone(), cell.words());
                    let touch = cx.theme().touch_mode;
                    frame.cursor_text().on_click(move |event, window, cx| {
                        if touch {
                            view.update(cx, |view, cx| {
                                view.touch_target = Some((key.clone(), at.clone()));
                                cx.notify();
                            });
                            return;
                        }
                        if event.click_count() != 2 {
                            return;
                        }
                        cx.stop_propagation();
                        super::table::touch::begin(
                            &view,
                            &editor,
                            (key.clone(), at.clone(), words.clone()),
                            on_edit.clone(),
                            window,
                            cx,
                        );
                    })
                },
            )
            .child(content)
            .into_any_element()
    }
}
