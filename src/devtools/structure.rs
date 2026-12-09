use std::rc::Rc;

use gpui::{
    App, AppContext as _, ElementId, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Rems, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, canvas, div, prelude::FluentBuilder, rems,
};

use super::schema::{Field, FieldKey};
use crate::{
    buttons::{Button, ButtonVariant, IconButton},
    canvas::{OnEdit, editing},
    data_display::{Badge, Tone},
    forms::{
        A11yDisabled, Checkbox, Choice, InlineEdit, Input, MultiSelect, Select, Switch, TextInput,
    },
    primitives::IconName,
    theme::{ActiveTheme, Radius, TextSize},
    typography::Ellipsis,
};

/// The types a field's select offers; a field of any other keeps its own.
const TYPES: [&str; 10] = [
    "int",
    "bigint",
    "text",
    "varchar(255)",
    "boolean",
    "numeric",
    "date",
    "timestamptz",
    "uuid",
    "jsonb",
];

/// Each column's share of the table width (name, type, nullable, primary key, default, remove), leaving room for touch targets.
const SHARES: [f32; 6] = [0.23, 0.23, 0.13, 0.13, 0.2, 0.08];

/// A row of the table, each cell a fixed share of its measured width.
pub(super) fn cells(parts: [gpui::AnyElement; 6], width: Rems) -> gpui::Div {
    parts.into_iter().zip(SHARES).fold(
        div().flex().w(width).min_w(width).items_center(),
        |row, (part, share)| {
            row.child(
                div()
                    .flex_none()
                    .w(rems(width.0 * share))
                    .min_w_0()
                    .pr_2()
                    .child(part),
            )
        },
    )
}

/// A field stacked to fit a narrow box: its name and remove button, then its type with its flags, then its default.
pub(super) fn stacked(parts: [gpui::AnyElement; 6], cx: &App) -> gpui::Div {
    let theme = cx.theme();
    let [name, ty, empty, key, default, remove] = parts;
    let flag = |part: gpui::AnyElement| div().flex().items_center().gap_1().child(part);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_2()
        .when(theme.touch_mode, |row| row.gap_2().p_2())
        .rounded(theme.radius(Radius::Md))
        .border_1()
        .border_color(theme.colors.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(theme.touch_mode, |row| row.gap_2())
                .child(div().flex_1().min_w_0().child(name))
                .child(div().flex_none().child(remove)),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .when(theme.touch_mode, |row| row.gap_2())
                .child(
                    div()
                        .w(theme.label_width())
                        .max_w_full()
                        .min_w_0()
                        .child(ty),
                )
                .child(flag(empty))
                .child(flag(key)),
        )
        .child(default)
}

pub(super) fn disabled_inline(
    id: ElementId,
    label: &'static str,
    value: SharedString,
    placeholder: &'static str,
) -> gpui::AnyElement {
    let shown: SharedString = if !value.is_empty() {
        value
    } else {
        placeholder.into()
    };
    A11yDisabled::new(
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(format!("{label}: {shown}"))
            .flex()
            .min_w_0()
            .child(Ellipsis::new(shown)),
    )
    .into_any_element()
}

/// The editor's own measure of its width, in pixels.
#[derive(Default)]
pub(super) struct Room(f32);

/// A table's fields to edit in place, as a table where there is room for its columns and each field stacked on its own where there is not: a name and a default rewritten on a press, a type from the common ones, whether it may be empty, and the primary key. A foreign key shows where it points. Minus drops a field and Add field appends one; each edit hands the owner every field.
#[derive(IntoElement)]
pub struct TableStructureEditor {
    id: ElementId,
    fields: Vec<Field>,
    on_change: OnEdit<Vec<Field>>,
    disabled: bool,
}

impl TableStructureEditor {
    pub fn new(
        id: impl Into<ElementId>,
        fields: impl IntoIterator<Item = Field>,
        on_change: impl Fn(Vec<Field>, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            fields: fields.into_iter().collect(),
            on_change: Rc::new(on_change),
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for TableStructureEditor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let on_change = self.on_change;
        let (id, fields, on_change, disabled) = (self.id, self.fields, &on_change, self.disabled);
        let room = window.use_keyed_state((id.clone(), "room"), cx, |_, _| Room::default());
        let rem = window.rem_size();
        let theme = cx.theme();
        let least = rems(theme.label_width().0 * 3.75);
        let wide = room.read(cx).0 >= f32::from(least.to_pixels(rem));
        let table_width = rems((room.read(cx).0 / f32::from(rem)).max(least.0));
        let heading = |text: &'static str| {
            div()
                .text_size(theme.text_size(TextSize::Xs))
                .text_color(theme.colors.fg_subtle)
                .child(text)
                .into_any_element()
        };
        let head = wide.then(|| {
            cells(
                [
                    heading("Name"),
                    heading("Type"),
                    // Checkboxes carry their own labels; leave headings blank to avoid repetition.
                    heading(""),
                    heading(""),
                    heading("Default"),
                    div().into_any_element(),
                ],
                table_width,
            )
        });
        let rows = fields.iter().enumerate().map(|(ix, field)| {
            let at = |edit: fn(&mut Field, SharedString)| {
                let apply = editing(
                    "table structure",
                    &fields,
                    on_change,
                    move |all: &mut Vec<Field>, value| edit(&mut all[ix], value),
                );
                move |value, window: &mut Window, cx: &mut App| {
                    if !disabled {
                        apply(value, window, cx);
                    }
                }
            };
            let flag = |edit: fn(&mut Field, bool)| {
                let apply = editing(
                    "table structure",
                    &fields,
                    on_change,
                    move |all: &mut Vec<Field>, on: bool| edit(&mut all[ix], on),
                );
                move |on, window: &mut Window, cx: &mut App| {
                    if !disabled {
                        apply(on, window, cx);
                    }
                }
            };
            let named = at(|field, name| field.name = name);
            let typed = at(|field, ty| field.ty = ty);
            let defaulted = at(|field, value| field.default = (!value.is_empty()).then_some(value));
            let (empty, primary) = (
                flag(|field, on| field.nullable = on),
                flag(|field, on| field.key = on.then_some(FieldKey::Primary)),
            );
            let remove = editing(
                "table structure",
                &fields,
                on_change,
                move |all: &mut Vec<Field>, _: ()| {
                    all.remove(ix);
                },
            );
            let remove = move |unit, window: &mut Window, cx: &mut App| {
                if !disabled {
                    remove(unit, window, cx);
                }
            };
            let mut types: Vec<Choice> = TYPES.iter().map(|ty| Choice::new(*ty, *ty)).collect();
            if !TYPES.contains(&field.ty.as_ref()) {
                types.insert(0, Choice::new(field.ty.clone(), field.ty.clone()));
            }
            let key = match &field.key {
                Some(FieldKey::Foreign { table, field: to }) => {
                    Badge::new(format!("→ {table}.{to}"))
                        .tone(Tone::Info)
                        .into_any_element()
                }
                key => Checkbox::new(
                    (id.clone(), format!("primary-{ix}")),
                    *key == Some(FieldKey::Primary),
                )
                .label("Key")
                .disabled(disabled)
                .on_change(move |on, window, cx| primary(on, window, cx))
                .into_any_element(),
            };
            let parts = [
                if disabled {
                    disabled_inline(
                        (id.clone(), format!("name-{ix}")).into(),
                        "Name",
                        field.name.clone(),
                        "Empty",
                    )
                } else {
                    InlineEdit::new((id.clone(), format!("name-{ix}")), field.name.clone())
                        .on_commit(move |name, window, cx| named(name.clone(), window, cx))
                        .into_any_element()
                },
                Select::new((id.clone(), format!("type-{ix}")), types)
                    .label("Type")
                    .selected(field.ty.clone())
                    .disabled(disabled)
                    .on_change(move |ty, window, cx| typed(ty.clone(), window, cx))
                    .into_any_element(),
                Checkbox::new((id.clone(), format!("empty-{ix}")), field.nullable)
                    .label("Empty")
                    .disabled(disabled)
                    .on_change(move |on, window, cx| empty(on, window, cx))
                    .into_any_element(),
                key,
                if disabled {
                    disabled_inline(
                        (id.clone(), format!("default-{ix}")).into(),
                        "Default",
                        field.default.clone().unwrap_or_default(),
                        "None",
                    )
                } else {
                    InlineEdit::new(
                        (id.clone(), format!("default-{ix}")),
                        field.default.clone().unwrap_or_default(),
                    )
                    .placeholder("None")
                    .on_commit(move |value, window, cx| defaulted(value.clone(), window, cx))
                    .into_any_element()
                },
                IconButton::new((id.clone(), format!("remove-{ix}")), IconName::Minus)
                    .tooltip("Remove the field")
                    .debug_selector(move || format!("table-structure-remove-{ix}"))
                    .disabled(disabled)
                    .on_click(move |_, window, cx| remove((), window, cx))
                    .into_any_element(),
            ];
            match wide {
                true => cells(parts, table_width),
                false => stacked(parts, cx),
            }
        });
        let add = editing(
            "table structure",
            &fields,
            on_change,
            |all: &mut Vec<Field>, _: ()| {
                let name = (1..)
                    .map(|n| format!("field_{n}"))
                    .find(|name| all.iter().all(|field| field.name != name.as_str()))
                    .expect("a free name");
                all.push(Field::new(name, "text"));
            },
        );
        let add = move |unit, window: &mut Window, cx: &mut App| {
            if !disabled {
                add(unit, window, cx);
            }
        };
        div()
            .debug_selector(|| "table-structure-fields".into())
            .relative()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let now = f32::from(bounds.size.width);
                        if room.read(cx).0 != now {
                            room.update(cx, |room, cx| {
                                room.0 = now;
                                cx.notify();
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .children(head)
            .children(rows)
            .child(
                div().flex().child(
                    Button::new((id, "add"), "Add field")
                        .debug_selector(|| "table-structure-add".into())
                        .variant(ButtonVariant::Secondary)
                        .disabled(disabled)
                        .on_click(move |_, window, cx| add((), window, cx)),
                ),
            )
    }
}

/// An index on a table: its name, its fields in order, whether it keeps them unique, and its method.
#[path = "indexes.rs"]
mod indexes;
pub use indexes::{Index, IndexManager};
