use super::*;

#[derive(IntoElement)]
pub struct YearPicker {
    id: ElementId,
    value: Option<i16>,
    today: Option<Date>,
    on_change: Option<OnYear>,
    disabled: bool,
}

impl YearPicker {
    pub fn new(id: impl Into<ElementId>, value: Option<i16>) -> Self {
        Self {
            id: id.into(),
            value,
            today: None,
            on_change: None,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn today(mut self, date: Date) -> Self {
        self.today = Some(date);
        self
    }

    pub fn on_change(mut self, handler: impl Fn(i16, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

const YEARS_PER_PAGE: i32 = 12;
const FIRST_YEAR_PAGE: i32 = i16::MIN as i32;
const LAST_YEAR_PAGE: i32 = i16::MAX as i32 - (YEARS_PER_PAGE - 1);

/// The first year of the twelve-year page holding `year`, clamped so every `i16` year stays selectable.
pub(crate) fn page_of(year: i16) -> i16 {
    let year = i32::from(year);
    (year - year.rem_euclid(YEARS_PER_PAGE)).clamp(FIRST_YEAR_PAGE, LAST_YEAR_PAGE) as i16
}

impl RenderOnce for YearPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (value, now) = (self.value, today(self.today).year());
        let on_change = self.on_change;
        let periods = Periods {
            shown: value.map(|year| year.to_string().into()),
            placeholder: "Pick a year",
            seed: page_of(value.unwrap_or(now)),
            step: YEARS_PER_PAGE as i16,
            min_page: FIRST_YEAR_PAGE as i16,
            max_page: LAST_YEAR_PAGE as i16,
            build: Rc::new(move |first| {
                let first = i32::from(first);
                let last = first + YEARS_PER_PAGE - 1;
                let offset = |year: i16| {
                    let year = i32::from(year);
                    (first..=last)
                        .contains(&year)
                        .then(|| (year - first) as usize)
                };
                Page {
                    title: format!("{first} \u{2013} {last}"),
                    cells: (0..YEARS_PER_PAGE)
                        .map(|offset| (first + offset).to_string())
                        .collect(),
                    chosen: value.and_then(&offset),
                    now: offset(now),
                    columns: 3,
                }
            }),
            pick: Rc::new(move |first, ix, window, cx| {
                let year = i32::from(first) + ix as i32;
                if let Ok(year) = i16::try_from(year) {
                    log::info!("year picker: {year}");
                    if let Some(on_change) = &on_change {
                        on_change(year, window, cx);
                    }
                }
            }),
        };
        period_picker(self.id, periods, self.disabled, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::page_of;

    #[test]
    fn twelve_year_pages_start_on_a_multiple_of_twelve() {
        assert_eq!(page_of(2026), 2016);
        assert_eq!(page_of(2028), 2028);
        assert_eq!(page_of(-5), -12);
    }

    #[test]
    fn endpoint_years_stay_on_selectable_pages() {
        assert_eq!(page_of(i16::MIN), i16::MIN);
        assert_eq!(page_of(i16::MAX), i16::MAX - 11);
    }
}
