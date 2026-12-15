use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, ElementId, Entity, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Subscription, Window, div, prelude::*,
};

use super::{Input, InputEvent, TextInput, options::Run};
use crate::{
    buttons::{Button, ButtonVariant, IconButton},
    primitives::IconName,
    theme::{ActiveTheme, ControlSize},
};

type OnRows = Rc<dyn Fn(Vec<Vec<String>>, &mut Window, &mut App)>;

/// Rows of fields: `columns` wide, each row removable, more rows on demand.
struct Rows {
    columns: usize,
    rows: Vec<Vec<(Entity<TextInput>, Subscription)>>,
    seed_indices: Vec<Option<usize>>,
    disabled: Vec<bool>,
    control_disabled: bool,
    placeholders: Vec<SharedString>,
    on_change: Option<OnRows>,
}

impl Rows {
    fn values(&self, cx: &App) -> Vec<Vec<String>> {
        self.rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|(field, _)| field.read(cx).text().to_string())
                    .collect()
            })
            .collect()
    }

    fn report(&self, window: &mut Window, cx: &mut Context<Self>) {
        let values = self.values(cx);
        if let Some(on_change) = self.on_change.clone() {
            on_change(values, window, cx);
        }
    }

    fn push(&mut self, seed: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let row = (0..self.columns)
            .map(|column| {
                let placeholder = self.placeholders[column].clone();
                let text = seed.get(column).cloned().unwrap_or_default();
                let field = cx.new(|cx| {
                    let mut input = TextInput::new(window, cx).placeholder(placeholder);
                    input.set_text(text, cx);
                    input
                });
                let events = cx.subscribe_in(&field, window, |rows, _, event, window, cx| {
                    if *event == InputEvent::Changed && !rows.control_disabled {
                        rows.report(window, cx);
                    }
                });
                (field, events)
            })
            .collect();
        self.rows.push(row);
        self.seed_indices.push(None);
        self.disabled.push(false);
    }
}

fn rows_state(
    id: &ElementId,
    seed: &[Vec<String>],
    placeholders: &[SharedString],
    window: &mut Window,
    cx: &mut App,
) -> Entity<Rows> {
    let (seed, placeholders) = (seed.to_vec(), placeholders.to_vec());
    window.use_keyed_state(id.clone(), cx, move |window, cx: &mut Context<Rows>| {
        let mut rows = Rows {
            columns: placeholders.len(),
            rows: Vec::new(),
            seed_indices: Vec::new(),
            disabled: Vec::new(),
            control_disabled: false,
            placeholders,
            on_change: None,
        };
        for (index, row) in seed.iter().enumerate() {
            rows.push(row, window, cx);
            *rows.seed_indices.last_mut().unwrap() = Some(index);
        }
        rows
    })
}

type OnRemove = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Rows the owner builds, each with a remove button, and a button that adds one.
#[derive(IntoElement)]
pub struct FieldArray {
    id: ElementId,
    rows: Vec<(AnyElement, bool)>,
    add_label: SharedString,
    on_add: Option<Run>,
    on_remove: Option<OnRemove>,
    disabled: bool,
}

impl FieldArray {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            rows: Vec::new(),
            add_label: SharedString::from("Add"),
            on_add: None,
            on_remove: None,
            disabled: false,
        }
    }

    pub fn row(mut self, row: impl IntoElement) -> Self {
        self.rows.push((row.into_any_element(), false));
        self
    }

    fn row_disabled(mut self, row: impl IntoElement, disabled: bool) -> Self {
        self.rows.push((row.into_any_element(), disabled));
        self
    }

    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn add_label(mut self, text: impl Into<SharedString>) -> Self {
        self.add_label = text.into();
        self
    }

    pub fn on_add(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }

    /// Runs with the index of the row to remove.
    pub fn on_remove(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for FieldArray {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let control_disabled = self.disabled;
        let touch = cx.theme().touch_mode;
        let lines = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(ix, (row, disabled))| {
                let (id, remove) = (id.clone(), self.on_remove.clone());
                let disabled = disabled || control_disabled;
                div()
                    .w_full()
                    .min_w_0()
                    .max_w_full()
                    .flex()
                    .when(!touch, |line| line.flex_wrap())
                    .items_start()
                    .gap_2()
                    .when(touch, |line| line.gap(gpui::px(6.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(row),
                    )
                    .child(
                        div()
                            .flex_none()
                            .child(
                                IconButton::new(("remove-row", ix), IconName::Minus)
                                    .debug_selector(move || format!("pairs-remove-{ix}"))
                                    .disabled(disabled)
                                    .size(ControlSize::Sm)
                                    .tooltip("Remove")
                                    .on_click(move |_, window, cx| {
                                        if disabled {
                                            return;
                                        }
                                        log::info!("field array {id:?}: removed row {ix}");
                                        if let Some(remove) = &remove {
                                            remove(ix, window, cx);
                                        }
                                    }),
                            ),
                    )
            });
        let (add, disabled) = (self.on_add, self.disabled);
        div()
            .id(self.id)
            .w_full()
            .min_w_0()
            .max_w_full()
            .flex()
            .flex_col()
            .gap_2()
            .children(lines)
            .child(
                div().flex().child(
                    Button::new(("add-row", 0usize), self.add_label)
                        .debug_selector(|| "pairs-add".to_owned())
                        .disabled(disabled)
                        .size(ControlSize::Sm)
                        .variant(ButtonVariant::Ghost)
                        .icon(IconName::Plus)
                        .on_click(move |_, window, cx| {
                            if disabled {
                                return;
                            }
                            log::info!("field array {id:?}: added a row");
                            if let Some(add) = &add {
                                add(window, cx);
                            }
                        }),
                ),
            )
    }
}

fn render_rows(id: &ElementId, state: Entity<Rows>, add: &'static str, cx: &App) -> FieldArray {
    let (grow, remove) = (state.clone(), state.clone());
    let array = FieldArray::new(id.clone())
        .disabled(state.read(cx).control_disabled)
        .add_label(add)
        .on_add(move |window, cx| {
            let pending = grow.clone();
            grow.update(cx, |rows, cx| {
                if rows.control_disabled {
                    return;
                }
                rows.push(&[], window, cx);
                let last = rows.rows.last().expect("just pushed");
                let field = last[0].0.clone();
                window.on_next_frame(move |window, cx| {
                    pending.update(cx, |rows, cx| {
                        let Some(index) = rows.rows.iter().position(|row| row[0].0 == field) else {
                            return;
                        };
                        if rows.control_disabled || rows.disabled[index] {
                            return;
                        }
                        window.focus(&field.read(cx).focus().clone(), cx);
                    });
                });
                rows.report(window, cx);
                cx.notify();
            })
        })
        .on_remove(move |ix, window, cx| {
            remove.update(cx, |rows, cx| {
                if rows.control_disabled || rows.disabled.get(ix).copied().unwrap_or(true) {
                    return;
                }
                rows.rows.remove(ix);
                rows.seed_indices.remove(ix);
                rows.disabled.remove(ix);
                rows.report(window, cx);
                cx.notify();
            })
        });
    let field_width = cx.theme().control_height(ControlSize::Md) * 4.0;
    let touch = cx.theme().touch_mode;
    state
        .read(cx)
        .rows
        .iter()
        .enumerate()
        .fold(array, |array, (ix, row)| {
            array.row_disabled(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(touch, |fields| fields.flex_col())
                    .children(row.iter().enumerate().map(|(column, (field, _))| {
                        div()
                            .flex_1()
                            .flex_basis(field_width)
                            .min_w_0()
                            .max_w_full()
                            .when(touch, |field| field.flex_none().w_full())
                            .debug_selector(move || format!("pairs-field-{ix}-{column}"))
                            .child(Input::new(field).size(ControlSize::Sm))
                    })),
                state.read(cx).disabled[ix],
            )
        })
}

/// Rows of key and value fields; add and remove rows.
#[derive(IntoElement)]
pub struct KeyValueInput {
    id: ElementId,
    seed: Vec<Vec<String>>,
    disabled_rows: Vec<usize>,
    disabled: bool,
    on_change: Option<OnRows>,
}

impl KeyValueInput {
    /// `seed` fills the rows on first render.
    pub fn new(id: impl Into<ElementId>, seed: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            id: id.into(),
            seed: seed
                .into_iter()
                .map(|(key, value)| vec![key, value])
                .collect(),
            disabled_rows: Vec::new(),
            disabled: false,
            on_change: None,
        }
    }

    /// Disable rows by original seed index; new rows are enabled and repeated calls replace the set.
    pub fn disabled_rows(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        self.disabled_rows = indices.into_iter().collect();
        self
    }

    /// Disable adding, editing, and removing pairs.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Reports every pair after each change.
    pub fn on_change(
        mut self,
        handler: impl Fn(Vec<(String, String)>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(
            move |rows: Vec<Vec<String>>, window: &mut Window, cx: &mut App| {
                let pairs = rows
                    .into_iter()
                    .map(|mut row| {
                        let value = row.pop().expect("two columns");
                        (row.pop().expect("two columns"), value)
                    })
                    .collect();
                handler(pairs, window, cx)
            },
        ));
        self
    }
}

impl RenderOnce for KeyValueInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let placeholders = [SharedString::from("Key"), SharedString::from("Value")];
        let state = rows_state(&self.id, &self.seed, &placeholders, window, cx);
        let mut newly_disabled = Vec::new();
        state.update(cx, |rows, cx| {
            rows.on_change = self.on_change.clone();
            rows.control_disabled = self.disabled;
            for (ix, row) in rows.rows.iter().enumerate() {
                let disabled = self.disabled
                    || rows.seed_indices[ix]
                        .is_some_and(|index| self.disabled_rows.contains(&index));
                rows.disabled[ix] = disabled;
                for (field, _) in row {
                    if field.read(cx).is_disabled() != disabled {
                        field.update(cx, |field, cx| field.set_disabled(disabled, cx));
                        if disabled {
                            newly_disabled.push(field.read(cx).focus().clone());
                        }
                    }
                }
            }
        });
        if newly_disabled.iter().any(|focus| focus.is_focused(window)) {
            window.blur(cx);
        }
        render_rows(&self.id, state, "Add pair", cx)
    }
}

/// A list of text entries; add and remove entries.
#[derive(IntoElement)]
pub struct ListInput {
    id: ElementId,
    seed: Vec<Vec<String>>,
    placeholder: SharedString,
    disabled: bool,
    on_change: Option<OnRows>,
}

impl ListInput {
    pub fn new(id: impl Into<ElementId>, seed: impl IntoIterator<Item = String>) -> Self {
        Self {
            id: id.into(),
            seed: seed.into_iter().map(|item| vec![item]).collect(),
            placeholder: "Item".into(),
            disabled: false,
            on_change: None,
        }
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Disable adding, editing, and removing entries.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(Vec<String>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(
            move |rows: Vec<Vec<String>>, window: &mut Window, cx: &mut App| {
                handler(rows.into_iter().flatten().collect(), window, cx)
            },
        ));
        self
    }
}

impl RenderOnce for ListInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let placeholders = [self.placeholder.clone()];
        let state = rows_state(&self.id, &self.seed, &placeholders, window, cx);
        let mut newly_disabled = Vec::new();
        state.update(cx, |rows, cx| {
            rows.on_change = self.on_change.clone();
            rows.control_disabled = self.disabled;
            for (ix, row) in rows.rows.iter().enumerate() {
                rows.disabled[ix] = self.disabled;
                for (field, _) in row {
                    if field.read(cx).is_disabled() != self.disabled {
                        field.update(cx, |field, cx| field.set_disabled(self.disabled, cx));
                        if self.disabled {
                            newly_disabled.push(field.read(cx).focus().clone());
                        }
                    }
                }
            }
        });
        if newly_disabled.iter().any(|focus| focus.is_focused(window)) {
            window.blur(cx);
        }
        render_rows(&self.id, state, "Add item", cx)
    }
}

#[cfg(all(test, feature = "test-support"))]
#[path = "pairs_tests.rs"]
mod tests;
