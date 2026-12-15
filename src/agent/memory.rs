use std::rc::Rc;

use gpui::{
    App, ElementId, Entity, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, prelude::*,
};
use jiff::Timestamp;

use super::line::OnText;
use crate::{
    buttons::{Button, ButtonVariant, IconButton},
    data_display::{Timeline, TimelineItem, Tone},
    forms::{Enter, Input, Pick, TextInput},
    primitives::IconName,
    theme::{ActiveTheme, ControlSize, TextSize},
    typography::{RelativeTime, format::plural},
};

/// Something an agent keeps between conversations: its key and words, where it came from, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Memory {
    pub key: SharedString,
    pub text: SharedString,
    pub source: Option<SharedString>,
    pub at: Timestamp,
}

type OnForget = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

fn send_memory(field: &Entity<TextInput>, on_send: &OnText, window: &mut Window, cx: &mut App) {
    let text = field.read(cx).text().trim().to_string();
    if text.is_empty() {
        return;
    }
    log::info!("memory: sent {} characters", text.len());
    on_send(&text, window, cx);
    field.update(cx, |input, cx| input.set_text("", cx));
}

/// A memory field and its visible add control. Disabled panels keep both readable but inert.
fn memory_line(
    field: &Entity<TextInput>,
    id: ElementId,
    on_send: OnText,
    disabled: bool,
    cx: &App,
) -> gpui::Div {
    let ready = !disabled && !field.read(cx).text().trim().is_empty();
    let (typed, pressed, enter) = (field.clone(), field.clone(), on_send.clone());
    let input = div()
        .flex_1()
        .min_w(cx.theme().control_height(ControlSize::Md) * 3.0)
        .child(Input::new(field));
    let input = if disabled {
        input
    } else {
        input.capture_action(move |_: &Enter, window, cx| {
            cx.stop_propagation();
            send_memory(&typed, &enter, window, cx)
        })
    };
    let button = Button::new((id, "add"), "Remember")
        .variant(ButtonVariant::Secondary)
        .disabled(!ready);
    let button = if disabled {
        button
    } else {
        button.on_click(move |_, window, cx| send_memory(&pressed, &on_send, window, cx))
    };
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(input)
        .child(button)
}

/// What an agent keeps between conversations: a field to add a memory, then each one with where it came from, when, and a way to forget it.
#[derive(IntoElement)]
pub struct MemoryPanel {
    id: ElementId,
    field: Entity<TextInput>,
    memories: Vec<Memory>,
    time_labels: Option<Vec<Option<SharedString>>>,
    on_add: Option<OnText>,
    on_forget: Option<OnForget>,
    disabled: Option<bool>,
}

impl MemoryPanel {
    /// `field` is the owner's line for a new memory.
    pub fn new(
        id: impl Into<ElementId>,
        field: &Entity<TextInput>,
        memories: impl IntoIterator<Item = Memory>,
    ) -> Self {
        Self {
            id: id.into(),
            field: field.clone(),
            memories: memories.into_iter().collect(),
            time_labels: None,
            on_add: None,
            on_forget: None,
            disabled: None,
        }
    }

    /// Gets the words to keep; the field empties after.
    pub fn on_add(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }

    /// Uses caller-provided memory times instead of deriving relative time from a timestamp.
    pub fn time_labels(mut self, labels: impl IntoIterator<Item = Option<SharedString>>) -> Self {
        self.time_labels = Some(labels.into_iter().collect());
        self
    }

    /// Gets the key of the memory to forget.
    pub fn on_forget(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_forget = Some(Rc::new(handler));
        self
    }

    /// Keeps the memory text visible while preventing additions and removals.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = Some(disabled);
        self
    }
}

impl RenderOnce for MemoryPanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.memories.len();
        let disabled = self
            .disabled
            .unwrap_or_else(|| self.field.read(cx).is_disabled());
        if let Some(disabled) = self.disabled
            && self.field.read(cx).is_disabled() != disabled
        {
            self.field
                .update(cx, |input, cx| input.set_disabled(disabled, cx));
        }
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let adding = self
            .on_add
            .map(|add| memory_line(&self.field, self.id.clone(), add, disabled, cx));
        let time_labels = self.time_labels;
        let memory_id = self.id.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .text_size(theme.text_size(TextSize::Sm))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_weight(FontWeight::MEDIUM).child("Memory"))
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(colors.fg_subtle)
                            .child(plural(count as u64, "memory", "memories")),
                    ),
            )
            .children(adding)
            .when(count == 0, |panel| {
                panel.child(div().text_color(colors.fg_subtle).child("Nothing kept yet"))
            })
            .children(self.memories.into_iter().enumerate().map(|(ix, memory)| {
                let time = time_labels
                    .as_ref()
                    .map(|labels| labels.get(ix).cloned().flatten());
                let forget = self.on_forget.clone().map(|forget| {
                    let key = memory.key.clone();
                    let button = IconButton::new(
                        (memory_id.clone(), format!("forget-{}", memory.key)),
                        IconName::Trash2,
                    )
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .tooltip("Forget")
                    .disabled(disabled);
                    if disabled {
                        button
                    } else {
                        button.on_click(move |_, window, cx| {
                            log::info!("memory: forget {key}");
                            forget(&key, window, cx)
                        })
                    }
                });
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .py_2()
                    .border_t_1()
                    .border_color(colors.border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_color(colors.fg).child(memory.text))
                            .child(
                                div()
                                    .mt_0p5()
                                    .flex()
                                    .flex_wrap()
                                    .gap_x_1()
                                    .text_size(theme.text_size(TextSize::Xs))
                                    .text_color(colors.fg_subtle)
                                    .children(memory.source.map(|source| match time {
                                        Some(None) => source.to_string(),
                                        _ => format!("{source} ·"),
                                    }))
                                    .children(match time {
                                        Some(Some(label)) => {
                                            Some(div().child(label).into_any_element())
                                        }
                                        Some(None) => None,
                                        None => Some(
                                            RelativeTime::new(
                                                (memory_id.clone(), format!("when-{}", memory.key)),
                                                memory.at,
                                            )
                                            .into_any_element(),
                                        ),
                                    }),
                            ),
                    )
                    .children(forget.map(|button| div().flex_none().child(button)))
            }))
    }
}

/// A point an agent can go back to: its key, what it had done, when, and how many files it had touched.
#[derive(Clone, Debug, PartialEq)]
pub struct Checkpoint {
    pub key: SharedString,
    pub label: SharedString,
    pub at: Timestamp,
    pub files: usize,
}

/// Points an agent can go back to, newest first: each with what it had done, when and how many files it had touched; the one it stands on marked, Rewind on the rest.
#[derive(IntoElement)]
pub struct CheckpointList {
    id: ElementId,
    checkpoints: Vec<Checkpoint>,
    time_labels: Option<Vec<Option<SharedString>>>,
    current: Option<usize>,
    on_rewind: Option<Pick>,
    disabled: bool,
}

impl CheckpointList {
    /// `checkpoints` oldest first; `current` indexes the one the agent stands on.
    pub fn new(
        id: impl Into<ElementId>,
        checkpoints: impl IntoIterator<Item = Checkpoint>,
        current: usize,
    ) -> Self {
        Self::with_current(id, checkpoints, Some(current))
    }

    /// `checkpoints` are oldest first; a missing current checkpoint stays unmarked.
    pub fn with_current(
        id: impl Into<ElementId>,
        checkpoints: impl IntoIterator<Item = Checkpoint>,
        current: Option<usize>,
    ) -> Self {
        let checkpoints: Vec<Checkpoint> = checkpoints.into_iter().collect();
        let held = current.filter(|current| *current < checkpoints.len());
        if current.is_some() && held.is_none() {
            log::error!(
                "checkpoints: checkpoint {:?} of {}; none current",
                current,
                checkpoints.len()
            );
        }
        Self {
            id: id.into(),
            checkpoints,
            time_labels: None,
            current: held,
            on_rewind: None,
            disabled: false,
        }
    }

    /// Uses caller-provided checkpoint times instead of deriving relative time from a timestamp.
    pub fn time_labels(mut self, labels: impl IntoIterator<Item = Option<SharedString>>) -> Self {
        self.time_labels = Some(labels.into_iter().collect());
        self
    }

    /// Keeps checkpoint history visible without allowing a rewind.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Gets the index of the checkpoint to go back to.
    pub fn on_rewind(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_rewind = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CheckpointList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let compact = window.viewport_size().width < window.rem_size() * 12.;
        let colors = cx.theme().colors.clone();
        let current = self.current;
        let disabled = self.disabled;
        let time_labels = self.time_labels;
        let items: Vec<(usize, Checkpoint)> =
            self.checkpoints.into_iter().enumerate().rev().collect();
        items
            .into_iter()
            .fold(Timeline::new(), |timeline, (ix, point)| {
                let rewind = self
                    .on_rewind
                    .clone()
                    .filter(|_| current != Some(ix))
                    .map(|rewind| {
                        Button::new((self.id.clone(), format!("rewind-{ix}")), "Rewind to here")
                            .debug_selector(move || format!("checkpoint-rewind-{ix}"))
                            .variant(ButtonVariant::Ghost)
                            .size(ControlSize::Sm)
                            .map(|button| {
                                if compact {
                                    button.full_width()
                                } else {
                                    button.icon(IconName::RotateCcw)
                                }
                            })
                            .disabled(disabled)
                            .on_click(move |_, window, cx| {
                                if disabled {
                                    return;
                                }
                                log::info!("checkpoints: rewind to {ix}");
                                rewind(ix, window, cx)
                            })
                    });
                let mut item = TimelineItem::new(point.label);
                match time_labels
                    .as_ref()
                    .map(|labels| labels.get(ix).cloned().flatten())
                {
                    Some(Some(label)) => item = item.time(div().child(label)),
                    Some(None) => {}
                    None => {
                        item = item.time(RelativeTime::new(
                            (self.id.clone(), format!("when-{ix}")),
                            point.at,
                        ));
                    }
                }
                let item = item.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x_2()
                        .child(plural(point.files as u64, "file", "files"))
                        .when(current == Some(ix), |meta| {
                            meta.child(div().text_color(colors.accent).child("Here now"))
                        })
                        .children(rewind),
                );
                timeline.item(if current == Some(ix) {
                    item.tone(Tone::Accent)
                } else {
                    item
                })
            })
    }
}
