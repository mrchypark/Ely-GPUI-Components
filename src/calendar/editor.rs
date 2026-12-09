use std::rc::Rc;

use gpui::{
    App, Context, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Subscription, Window, div, prelude::*,
};
use jiff::{SignedDuration, Timestamp, civil::DateTime, tz::TimeZone};

use super::{
    event::{Event, When},
    recurrence::RecurrenceEditor,
    reminders::ReminderPicker,
    repeat::{Ends, Recurrence},
};
use crate::{
    buttons::{Button, ButtonVariant},
    forms::{
        ColorPalette, DatePicker, DateTimePicker, FormError, FormField, Input, InputEvent, Switch,
        TextInput,
    },
    theme::{ActiveTheme, HUE_NAMES},
    typography::format,
};

type OnDraft = Rc<dyn Fn(&EventDraft, &mut Window, &mut App)>;
type OnChange = Rc<dyn Fn(&str, &EventDraft, &mut App)>;

/// An event's parts as an editor hands them back.
#[path = "editor_model.rs"]
mod model;
use model::{Editing, recurrence_change_name};
pub use model::{EventDraft, EventEditor};
pub(super) use model::{moved, toggled};

impl RenderOnce for EventEditor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let zone = self
            .zone
            .unwrap_or_else(|| format::system_zone("event editor"));
        let seed = self.draft.clone();
        let invalid_start = self.invalid_start;
        let invalid_end = self.invalid_end;
        let editing = window.use_keyed_state(
            (self.id.clone(), "editing"),
            cx,
            |window, cx: &mut Context<Editing>| {
                let mut field = |placeholder: &'static str, text: &SharedString, lines: bool| {
                    cx.new(|cx| {
                        let input = TextInput::new(window, cx)
                            .placeholder(placeholder)
                            .label(placeholder);
                        let mut input = match lines {
                            true => input.multi_line(3, 6),
                            false => input,
                        };
                        input.set_text(text.to_string(), cx);
                        input.set_disabled(disabled, cx);
                        input
                    })
                };
                let title = field("Title", &seed.title, false);
                let place = field("Where", &seed.place, false);
                let notes = field("Notes", &seed.notes, true);
                let mut watch =
                    |name: &'static str, input: Entity<TextInput>, on_change: Option<OnChange>| {
                        cx.subscribe(&input, move |editing, _, event: &InputEvent, cx| {
                            if *event != InputEvent::Changed {
                                return;
                            }
                            if let Some(on_change) = &on_change {
                                on_change(name, &editing.current_raw(cx), cx);
                            }
                            cx.notify();
                        })
                    };
                let inputs = vec![
                    watch("title", title.clone(), self.on_change.clone()),
                    watch("location", place.clone(), self.on_change.clone()),
                    watch("notes", notes.clone(), self.on_change.clone()),
                ];
                Editing {
                    seed: seed.clone(),
                    draft: seed.clone(),
                    title,
                    place,
                    notes,
                    invalid_start,
                    invalid_end,
                    _inputs: inputs,
                }
            },
        );
        if editing.read(cx).seed != self.draft {
            log::info!("event editor {:?}: started over", self.id);
            editing.update(cx, |editing, cx| editing.fill(self.draft.clone(), cx));
        }
        let draft = editing.read(cx).current(cx);
        let edit = {
            let editing = editing.clone();
            let on_change = self.on_change.clone();
            let disabled = self.disabled;
            move |name: &'static str, change: Rc<dyn Fn(&mut EventDraft)>| {
                let editing = editing.clone();
                let on_change = on_change.clone();
                move |cx: &mut App| {
                    if disabled {
                        return;
                    }
                    editing.update(cx, |editing, cx| {
                        change(&mut editing.draft);
                        if name == "start" {
                            editing.invalid_start = false;
                        }
                        if name == "end" {
                            editing.invalid_end = false;
                        }
                        cx.notify();
                    });
                    if let Some(on_change) = &on_change {
                        on_change(name, &editing.read(cx).current(cx), cx);
                    }
                }
            }
        };
        let civil = |at: Timestamp| at.to_zoned(zone.clone()).datetime();
        let exact = {
            let zone = zone.clone();
            move |at: DateTime| match at.to_zoned(zone.clone()) {
                Ok(at) => Some(at.timestamp()),
                Err(error) => {
                    log::error!("event editor: {at} has no moment in its zone: {error}");
                    None
                }
            }
        };
        let whole = matches!(draft.when, When::AllDay { .. });
        let invalid_start = editing.read(cx).invalid_start;
        let invalid_end = editing.read(cx).invalid_end;
        let toggle = {
            let zone = zone.clone();
            let when = draft.when;
            edit(
                "all_day",
                Rc::new(move |draft| {
                    if let Some(when) = toggled(when, &zone) {
                        draft.when = when;
                    }
                }),
            )
        };
        let span: Vec<gpui::AnyElement> = match draft.when {
            When::Timed { start, end } => {
                let (at, until) = (exact.clone(), exact.clone());
                vec![
                    DateTimePicker::new(
                        (self.id.clone(), "starts"),
                        (!invalid_start).then(|| civil(start)),
                    )
                    .disabled(disabled)
                    .on_change({
                        let edit = edit.clone();
                        move |picked, _, cx| {
                            let Some(start) = at(picked) else {
                                return;
                            };
                            edit(
                                "start",
                                Rc::new(move |draft| {
                                    if let Some(when) = moved(draft.when, start) {
                                        draft.when = when;
                                    }
                                }),
                            )(cx)
                        }
                    })
                    .into_any_element(),
                    DateTimePicker::new(
                        (self.id.clone(), "ends"),
                        (!invalid_end).then(|| civil(end)),
                    )
                    .disabled(disabled)
                    .on_change({
                        let edit = edit.clone();
                        move |picked, _, cx| {
                            let Some(end) = until(picked) else {
                                return;
                            };
                            edit(
                                "end",
                                Rc::new(move |draft| {
                                    if let When::Timed { start, .. } = draft.when {
                                        draft.when = When::Timed { start, end };
                                    }
                                }),
                            )(cx)
                        }
                    })
                    .into_any_element(),
                ]
            }
            When::AllDay { first, last } => vec![
                DatePicker::new(
                    (self.id.clone(), "first"),
                    (!invalid_start).then_some(first),
                )
                .disabled(disabled)
                .on_change({
                    let edit = edit.clone();
                    move |day, _, cx| {
                        let length = last - first;
                        let Ok(last) = day.checked_add(length) else {
                            log::error!("event editor: no day {length} after {day}");
                            return;
                        };
                        edit(
                            "start",
                            Rc::new(move |draft| {
                                draft.when = When::AllDay { first: day, last };
                            }),
                        )(cx)
                    }
                })
                .into_any_element(),
                DatePicker::new((self.id.clone(), "last"), (!invalid_end).then_some(last))
                    .disabled(disabled)
                    .on_change({
                        let edit = edit.clone();
                        move |day, _, cx| {
                            edit(
                                "end",
                                Rc::new(move |draft| {
                                    if let When::AllDay { first, .. } = draft.when {
                                        draft.when = When::AllDay { first, last: day };
                                    }
                                }),
                            )(cx)
                        }
                    })
                    .into_any_element(),
            ],
        };
        let theme = cx.theme();
        let chart = theme.colors.chart;
        let (first, _) = Event {
            key: self.id.to_string().into(),
            title: draft.title.clone(),
            when: draft.when,
            hue: draft.hue,
            place: None,
        }
        .days(&zone);
        let fault = editing
            .read(cx)
            .dates_invalid()
            .then_some("Choose a valid start and end.")
            .or_else(|| draft.fault());
        let save = {
            let (editing, on_save, on_save_raw, id) = (
                editing.clone(),
                self.on_save.clone(),
                self.on_save_raw.clone(),
                self.id.clone(),
            );
            Button::new((self.id.clone(), "save"), "Save")
                .debug_selector(|| "event-editor-save".into())
                .variant(ButtonVariant::Primary)
                .disabled(disabled || fault.is_some())
                .on_click(move |_, window, cx| {
                    let draft = editing.read(cx).current(cx);
                    log::info!("event editor {id:?}: save {}", draft.title);
                    if let Some(on_save) = &on_save_raw {
                        on_save(&editing.read(cx).current_raw(cx), window, cx);
                    } else if let Some(on_save) = &on_save {
                        on_save(&draft, window, cx);
                    }
                })
        };
        let cancel = self.on_cancel.clone().map(|on_cancel| {
            Button::new((self.id.clone(), "cancel"), "Cancel")
                .debug_selector(|| "event-editor-cancel".into())
                .variant(ButtonVariant::Ghost)
                .disabled(disabled)
                .on_click({
                    let editing = editing.clone();
                    move |_, window, cx| on_cancel(&editing.read(cx).current_raw(cx), window, cx)
                })
        });
        let delete = self.on_delete.clone().map(|on_delete| {
            Button::new((self.id.clone(), "delete"), "Delete")
                .debug_selector(|| "event-editor-delete".into())
                .variant(ButtonVariant::Ghost)
                .disabled(disabled)
                .on_click({
                    let editing = editing.clone();
                    move |_, window, cx| on_delete(&editing.read(cx).current_raw(cx), window, cx)
                })
        });
        let (title, place, notes) = {
            let editing = editing.read(cx);
            (
                editing.title.clone(),
                editing.place.clone(),
                editing.notes.clone(),
            )
        };
        div()
            .debug_selector(|| "event-editor".into())
            .flex()
            .flex_col()
            .gap_4()
            .child(
                FormField::new((self.id.clone(), "title-field"), "Title")
                    .required()
                    .child(
                        div()
                            .debug_selector(|| "event-editor-title-input".into())
                            .child(Input::new(&title)),
                    ),
            )
            .child(
                Switch::new((self.id.clone(), "all-day"), whole)
                    .label("All day")
                    .disabled(disabled)
                    .on_change(move |_, _, cx| toggle(cx)),
            )
            .child(
                div().flex().flex_wrap().gap_3().children(
                    span.into_iter()
                        .zip(["Starts", "Ends"])
                        .map(|(picker, label)| {
                            div()
                                .debug_selector({
                                    let selector = label.to_lowercase();
                                    move || format!("event-editor-{selector}")
                                })
                                .flex_1()
                                .flex_basis(theme.label_width() * 2.0)
                                .min_w_0()
                                .max_w_full()
                                .child(
                                    FormField::new((self.id.clone(), label), label).child(picker),
                                )
                        }),
                ),
            )
            .children(fault.map(|message| {
                div()
                    .debug_selector(|| "editor-fault".into())
                    .child(FormError::new((self.id.clone(), "fault"), message))
            }))
            .child(
                FormField::new((self.id.clone(), "place-field"), "Where").child(
                    div()
                        .debug_selector(|| "event-editor-location-input".into())
                        .child(Input::new(&place)),
                ),
            )
            .child(
                FormField::new((self.id.clone(), "color-field"), "Color").child(
                    ColorPalette::new(
                        (self.id.clone(), "color"),
                        HUE_NAMES
                            .iter()
                            .zip(chart)
                            .map(|(name, color)| (*name, color)),
                    )
                    .selected(chart[draft.hue])
                    .disabled(disabled)
                    .on_change({
                        let edit = edit.clone();
                        move |color, _, cx| {
                            let hue = chart
                                .iter()
                                .position(|each| *each == color)
                                .expect("a hue of the chart");
                            edit("hue", Rc::new(move |draft| draft.hue = hue))(cx)
                        }
                    }),
                ),
            )
            .child(
                FormField::new((self.id.clone(), "repeat-field"), "Repeat").child(
                    RecurrenceEditor::new((self.id.clone(), "repeat"), first, draft.repeat.clone())
                        .disabled(disabled)
                        .on_change({
                            let edit = edit.clone();
                            let before = draft.repeat.clone();
                            move |rule, _, cx| {
                                edit(
                                    recurrence_change_name(before.as_ref(), rule.as_ref()),
                                    Rc::new(move |draft| draft.repeat = rule.clone()),
                                )(cx)
                            }
                        }),
                ),
            )
            .child(
                FormField::new((self.id.clone(), "reminders-field"), "Reminders").child(
                    ReminderPicker::new((self.id.clone(), "reminders"), draft.reminders.clone())
                        .disabled(disabled)
                        .on_change({
                            let edit = edit.clone();
                            move |minutes, _, cx| {
                                let minutes = minutes.to_vec();
                                edit(
                                    "reminders",
                                    Rc::new(move |draft| draft.reminders = minutes.clone()),
                                )(cx)
                            }
                        }),
                ),
            )
            .child(
                FormField::new((self.id.clone(), "notes-field"), "Notes").child(Input::new(&notes)),
            )
            .child(
                div()
                    .debug_selector(|| "editor-actions".into())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().children(delete))
                    .child(div().flex().gap_2().children(cancel).child(save)),
            )
    }
}
