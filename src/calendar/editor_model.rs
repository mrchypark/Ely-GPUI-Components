use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct EventDraft {
    pub title: SharedString,
    pub when: When,
    pub place: SharedString,
    pub hue: usize,
    pub repeat: Option<Recurrence>,
    pub reminders: Vec<i64>,
    pub notes: SharedString,
}

impl EventDraft {
    /// `event`'s parts, with no repeat, reminders or notes.
    pub fn of(event: &Event) -> Self {
        Self {
            title: event.title.clone(),
            when: event.when,
            place: event.place.clone().unwrap_or_default(),
            hue: event.hue,
            repeat: None,
            reminders: Vec::new(),
            notes: SharedString::default(),
        }
    }

    /// Why it cannot be saved: no title, or an end before its start.
    pub(crate) fn fault(&self) -> Option<&'static str> {
        if self.title.trim().is_empty() {
            return Some("Give it a title.");
        }
        let backward = match self.when {
            When::Timed { start, end } => end <= start,
            When::AllDay { first, last } => last < first,
        };
        backward.then_some("It ends before it starts.")
    }
}

/// `when` as whole days, or as hours from nine to ten on its first day; none when the zone holds no such hours.
pub(in crate::calendar) fn toggled(when: When, zone: &TimeZone) -> Option<When> {
    match when {
        When::Timed { start, end } => {
            let first = start.to_zoned(zone.clone()).date();
            let last = end.to_zoned(zone.clone()).date().max(first);
            Some(When::AllDay { first, last })
        }
        When::AllDay { first, .. } => {
            let at = |hour| match first.at(hour, 0, 0, 0).to_zoned(zone.clone()) {
                Ok(at) => Some(at.timestamp()),
                Err(error) => {
                    log::error!("event editor: {first} at {hour}:00 has no moment: {error}");
                    None
                }
            };
            Some(When::Timed {
                start: at(9)?,
                end: at(10)?,
            })
        }
    }
}

/// `when` with its start moved to `start`, its length kept; none for an all-day event or an end past what jiff holds.
pub(in crate::calendar) fn moved(when: When, start: Timestamp) -> Option<When> {
    let When::Timed { start: was, end } = when else {
        log::error!("event editor: an all-day event does not move by the hour");
        return None;
    };
    let length: SignedDuration = end.duration_since(was);
    match start.checked_add(length) {
        Ok(end) => Some(When::Timed { start, end }),
        Err(error) => {
            log::error!("event editor: no end {length} after {start}: {error}");
            None
        }
    }
}

pub(super) fn recurrence_change_name(
    before: Option<&Recurrence>,
    after: Option<&Recurrence>,
) -> &'static str {
    let (Some(before), Some(after)) = (before, after) else {
        return "frequency";
    };
    if before.frequency != after.frequency {
        "frequency"
    } else if before.interval != after.interval {
        "interval"
    } else if before.weekdays != after.weekdays {
        "weekday"
    } else {
        match (before.ends, after.ends) {
            (Ends::On(before), Ends::On(after)) if before != after => "repeat_until",
            (Ends::After(before), Ends::After(after)) if before != after => "repeat_count",
            _ => "repeat_end",
        }
    }
}

/// The editor's working copy: what the owner gave, the parts changed so far, and the fields that hold its words.
pub(super) struct Editing {
    pub(super) seed: EventDraft,
    pub(super) draft: EventDraft,
    pub(super) title: Entity<TextInput>,
    pub(super) place: Entity<TextInput>,
    pub(super) notes: Entity<TextInput>,
    pub(super) invalid_start: bool,
    pub(super) invalid_end: bool,
    pub(super) _inputs: Vec<Subscription>,
}

impl Editing {
    pub(super) fn fill(&mut self, seed: EventDraft, cx: &mut Context<Self>) {
        for (input, text) in [
            (&self.title, &seed.title),
            (&self.place, &seed.place),
            (&self.notes, &seed.notes),
        ] {
            input.update(cx, |input, cx| input.set_text(text.to_string(), cx));
        }
        self.draft = seed.clone();
        self.seed = seed;
    }

    /// The draft as it stands, its words read from the fields.
    pub(super) fn current(&self, cx: &App) -> EventDraft {
        self.snapshot(cx, true)
    }

    /// The current editor text without Save's title/location trimming.
    pub(super) fn current_raw(&self, cx: &App) -> EventDraft {
        self.snapshot(cx, false)
    }

    pub(super) fn dates_invalid(&self) -> bool {
        self.invalid_start || self.invalid_end
    }

    fn snapshot(&self, cx: &App, trim: bool) -> EventDraft {
        let words =
            |input: &Entity<TextInput>| SharedString::from(input.read(cx).text().to_string());
        let title = words(&self.title);
        let place = words(&self.place);
        EventDraft {
            title: if trim {
                title.trim().to_string()
            } else {
                title.to_string()
            }
            .into(),
            place: if trim {
                place.trim().to_string()
            } else {
                place.to_string()
            }
            .into(),
            notes: words(&self.notes),
            ..self.draft.clone()
        }
    }
}

/// An event's parts in a form: its title, whole days or hours from and until, where, its color, how it repeats, its reminders and notes. Save waits for a title and an end after the start; Delete shows with its handler. A new draft from the owner starts it over.
#[derive(IntoElement)]
pub struct EventEditor {
    pub(super) id: ElementId,
    pub(super) draft: EventDraft,
    pub(super) zone: Option<TimeZone>,
    pub(super) on_save: Option<OnDraft>,
    pub(super) on_save_raw: Option<OnDraft>,
    pub(super) on_change: Option<OnChange>,
    pub(super) on_cancel: Option<OnDraft>,
    pub(super) on_delete: Option<OnDraft>,
    pub(super) disabled: bool,
    pub(super) invalid_start: bool,
    pub(super) invalid_end: bool,
}

impl EventEditor {
    pub fn new(id: impl Into<ElementId>, draft: EventDraft) -> Self {
        Self {
            id: id.into(),
            draft,
            zone: None,
            on_save: None,
            on_save_raw: None,
            on_change: None,
            on_cancel: None,
            on_delete: None,
            disabled: false,
            invalid_start: false,
            invalid_end: false,
        }
    }

    /// The zone its hours read in; the system's otherwise.
    pub fn zone(mut self, zone: TimeZone) -> Self {
        self.zone = Some(zone);
        self
    }

    /// Gets the draft to keep.
    pub fn on_save(
        mut self,
        handler: impl Fn(&EventDraft, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_save = Some(Rc::new(handler));
        self
    }

    /// Gets the draft with Title and Where text exactly as entered.
    pub fn on_save_raw(
        mut self,
        handler: impl Fn(&EventDraft, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_save_raw = Some(Rc::new(handler));
        self
    }

    /// Reports the current draft after an editor control changes.
    pub fn on_change(mut self, handler: impl Fn(&str, &EventDraft, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Makes the editor controls inert.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks supplied Start or End values invalid until that control changes.
    pub fn invalid_dates(mut self, start: bool, end: bool) -> Self {
        self.invalid_start = start;
        self.invalid_end = end;
        self
    }

    pub fn on_cancel(
        mut self,
        handler: impl Fn(&EventDraft, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// Offers Delete, for an event that already exists.
    pub fn on_delete(
        mut self,
        handler: impl Fn(&EventDraft, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_delete = Some(Rc::new(handler));
        self
    }
}
