use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div,
};

use crate::{
    buttons::{Button, ButtonVariant, IconButton},
    forms::{Choice, Select},
    primitives::IconName,
    theme::ControlSize,
};

type OnMinutes = Rc<dyn Fn(&[i64], &mut Window, &mut App)>;

/// The standard reminders on offer, in minutes before an event, with their words.
pub(crate) const OFFSETS: [(i64, &str); 9] = [
    (0, "At the time"),
    (5, "5 minutes before"),
    (10, "10 minutes before"),
    (15, "15 minutes before"),
    (30, "30 minutes before"),
    (60, "1 hour before"),
    (120, "2 hours before"),
    (1440, "1 day before"),
    (10080, "1 week before"),
];

/// `minutes`, sorted and deduplicated.
fn checked(minutes: &[i64]) -> Vec<i64> {
    let mut sorted = minutes.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
}

fn reminder_words(minute: i64) -> String {
    match minute {
        0 => "At the time".into(),
        1 => "1 minute before".into(),
        -1 => "1 minute after".into(),
        minute if minute > 0 => format!("{minute} minutes before"),
        minute => format!("{} minutes after", minute.unsigned_abs()),
    }
}

/// Reminders before an event: each picked from a list, with a way off. Add brings the nearest one not yet set.
#[derive(IntoElement)]
pub struct ReminderPicker {
    id: ElementId,
    minutes: Vec<i64>,
    disabled: bool,
    on_change: Option<OnMinutes>,
}

impl ReminderPicker {
    /// `minutes` before or after the event.
    pub fn new(id: impl Into<ElementId>, minutes: impl IntoIterator<Item = i64>) -> Self {
        let minutes: Vec<i64> = minutes.into_iter().collect();
        Self {
            id: id.into(),
            minutes: checked(&minutes),
            disabled: false,
            on_change: None,
        }
    }

    /// Gets the minutes before or after each change, soonest first.
    pub fn on_change(mut self, handler: impl Fn(&[i64], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for ReminderPicker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let set: OnMinutes = {
            let (id, on_change, disabled) = (self.id.clone(), self.on_change, self.disabled);
            Rc::new(move |next, window, cx| {
                let next = checked(next);
                log::info!("reminder picker {id:?}: {next:?}");
                if !disabled && let Some(on_change) = &on_change {
                    on_change(&next, window, cx);
                }
            })
        };
        let disabled = self.disabled;
        let minutes = Rc::new(self.minutes);
        let rows = minutes.iter().enumerate().map(|(ix, minute)| {
            let minute = *minute;
            let choices = OFFSETS
                .iter()
                .all(|(each, _)| *each != minute)
                .then_some(Choice::new(minute.to_string(), reminder_words(minute)))
                .into_iter()
                .chain(
                    OFFSETS
                        .iter()
                        .filter(|(each, _)| *each == minute || !minutes.contains(each))
                        .map(|(each, words)| Choice::new(each.to_string(), *words)),
                );
            let (change, remove) = (set.clone(), set.clone());
            let (changing, removing) = (minutes.clone(), minutes.clone());
            div()
                .debug_selector(move || format!("calendar-reminder-{minute}"))
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().child(
                        Select::new((self.id.clone(), format!("offset-{minute}")), choices)
                            .size(ControlSize::Sm)
                            .selected(minute.to_string())
                            .disabled(disabled)
                            .on_change(move |value: &SharedString, window, cx| {
                                let picked: i64 = value.parse().expect("an offset is a count");
                                let mut next = changing.to_vec();
                                next[ix] = picked;
                                change(&next, window, cx)
                            }),
                    ),
                )
                .child(
                    IconButton::new((self.id.clone(), format!("remove-{minute}")), IconName::X)
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .tooltip("Remove reminder")
                        .disabled(disabled)
                        .on_click(move |_, window, cx| {
                            let next: Vec<i64> = removing
                                .iter()
                                .copied()
                                .filter(|each| each != &removing[ix])
                                .collect();
                            remove(&next, window, cx)
                        }),
                )
        });
        let spare = OFFSETS
            .iter()
            .map(|(minute, _)| *minute)
            .find(|minute| !minutes.contains(minute));
        let add = {
            let (set, minutes) = (set.clone(), minutes.clone());
            Button::new((self.id.clone(), "add"), "Add reminder")
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .icon(IconName::Plus)
                .disabled(disabled || spare.is_none())
                .on_click(move |_, window, cx| {
                    let mut next = minutes.to_vec();
                    next.push(spare.expect("Add waits for a reminder not yet set"));
                    set(&next, window, cx)
                })
        };
        div()
            .debug_selector(|| "reminders".into())
            .flex()
            .flex_col()
            .gap_2()
            .children(rows.collect::<Vec<_>>())
            .child(div().flex().child(add))
    }
}

#[cfg(test)]
mod tests {
    use super::checked;

    #[test]
    fn reminders_sort_and_deduplicate_signed_offsets() {
        assert_eq!(
            checked(&[1440, -1, 10, 0, i64::MAX, -1]),
            [-1, 0, 10, 1440, i64::MAX]
        );
    }
}
