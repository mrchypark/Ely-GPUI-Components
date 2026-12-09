use gpui::{
    AnyElement, App, ElementId, Font, FontWeight, IntoElement, ParentElement, Pixels, Rems,
    SharedString, Styled, TextRun, Window, div, rems,
};

use crate::{
    data_display::{Avatar, Badge, Sparkline, Tone},
    motion::ProgressBar,
    theme::{ActiveTheme, AvatarSize, IconSize, TextSize},
    typography::{Ellipsis, ExternalLink, format, tabular},
};

/// What a cell holds; its column says how numbers read.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Empty,
    Text(SharedString),
    Number(f64),
    /// A caller-rendered numeric label that still sorts by its finite value.
    NumericText {
        value: f64,
        text: SharedString,
    },
    /// A caller-rendered integer label that sorts exactly by its i64 value.
    IntegerText {
        value: i64,
        text: SharedString,
    },
    Tag(SharedString, Tone),
    /// A share from 0 to 1, drawn as a bar with its percent.
    Progress(f32),
    /// A raw percent whose bar alone clamps to 0 through 100.
    ProgressPercent(f64),
    Spark(Vec<f32>),
    /// A caller-owned SVG polyline in the 80 by 20 table-cell view box.
    SvgCoordinateSpark(Vec<(f32, f32)>),
    /// A person's name beside their initials.
    Person(SharedString),
    /// A person's caller-supplied initials beside their name.
    PersonWithInitials {
        name: SharedString,
        initials: SharedString,
    },
    /// A label, and the address it opens.
    Link(SharedString, SharedString),
    /// A length of time in seconds, read in its two largest units; it sorts by length.
    Duration(u64),
}

impl Cell {
    /// The words a filter looks through and a sort compares.
    pub(crate) fn words(&self) -> SharedString {
        match self {
            Self::Text(text) | Self::Tag(text, _) | Self::Person(text) | Self::Link(text, _) => {
                text.clone()
            }
            Self::PersonWithInitials { name, initials } => format!("{initials} {name}").into(),
            Self::Number(value) => value.to_string().into(),
            Self::NumericText { value, text } => {
                numeric_text(*value, text).unwrap_or_default().into()
            }
            Self::IntegerText { text, .. } => text.clone(),
            Self::Progress(share) => share.to_string().into(),
            Self::ProgressPercent(percent) => raw_percent(*percent).unwrap_or_default().into(),
            Self::Duration(seconds) => {
                format::duration(*seconds, format::DurationStyle::Compact).into()
            }
            Self::Empty | Self::Spark(_) | Self::SvgCoordinateSpark(_) => SharedString::default(),
        }
    }

    /// The value a screen reader speaks for the cell's visible meaning.
    pub(crate) fn accessible_text(&self) -> SharedString {
        match self {
            Self::PersonWithInitials { name, .. } => name.clone(),
            Self::Spark(_) | Self::SvgCoordinateSpark(_) => "Trend".into(),
            _ => self.words(),
        }
    }

    /// The value a sort and a figure use, for cells that count.
    pub(crate) fn number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            Self::NumericText { value, .. } if value.is_finite() => Some(*value),
            Self::IntegerText { value, .. } => Some(*value as f64),
            Self::Progress(share) => Some(f64::from(*share)),
            Self::ProgressPercent(percent) if percent.is_finite() => Some(*percent),
            Self::Duration(seconds) => Some(*seconds as f64),
            _ => None,
        }
    }
}

fn numeric_text(value: f64, text: &SharedString) -> Option<&str> {
    value.is_finite().then_some(text)
}

fn raw_percent(value: f64) -> Option<String> {
    value.is_finite().then(|| format!("{value}%"))
}

fn progress_share(value: f64) -> Option<f32> {
    value
        .is_finite()
        .then(|| ((value / 100.0) as f32).clamp(0.0, 1.0))
}

fn shaped(text: &str, size: Pixels, weight: FontWeight, window: &Window) -> Pixels {
    let style = window.text_style();
    let run = TextRun {
        len: text.len(),
        font: Font {
            weight,
            ..style.font()
        },
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.to_string().into(), size, &[run], None)
        .width
}

fn content_width(
    cell: &Cell,
    column: &Column,
    weight: FontWeight,
    window: &Window,
    cx: &App,
) -> Pixels {
    let theme = cx.theme();
    let rem = window.rem_size();
    let text = |text: &str| {
        shaped(
            text,
            theme.text_size(TextSize::Sm).to_pixels(rem),
            weight,
            window,
        )
    };
    match cell {
        Cell::Spark(_) | Cell::SvgCoordinateSpark(_) => rems(4.0).to_pixels(rem),
        Cell::Person(name) => {
            theme.avatar_size(AvatarSize::Xs).to_pixels(rem) + rems(0.5).to_pixels(rem) + text(name)
        }
        Cell::PersonWithInitials { name, .. } => {
            theme.avatar_size(AvatarSize::Xs).to_pixels(rem) + rems(0.5).to_pixels(rem) + text(name)
        }
        Cell::Progress(share) => {
            rems(4.0).to_pixels(rem)
                + rems(0.5).to_pixels(rem)
                + text(&format::percent(f64::from(*share), 0, false))
        }
        Cell::ProgressPercent(percent) => {
            rems(4.0).to_pixels(rem)
                + rems(0.5).to_pixels(rem)
                + raw_percent(*percent).map_or(Pixels::ZERO, |label| text(&label))
        }
        Cell::Number(value) => text(&column.reads(*value)),
        Cell::NumericText { value, text: label } => {
            numeric_text(*value, label).map_or(Pixels::ZERO, text)
        }
        Cell::IntegerText { text: label, .. } => text(label),
        Cell::Link(label, _) => {
            text(label) + rems(0.125).to_pixels(rem) + theme.icon_size(IconSize::Xs).to_pixels(rem)
        }
        Cell::Tag(label, _) => text(label) + rems(0.75).to_pixels(rem),
        _ => text(&cell.words()),
    }
}

/// Shaped automatic widths, including table chrome and structured cell controls.
pub(crate) fn fit_widths(
    columns: &[Column],
    rows: &[super::Row],
    footer: Option<&[Cell]>,
    window: &Window,
    cx: &App,
) -> Vec<Pixels> {
    let theme = cx.theme();
    let rem = window.rem_size();
    let padding = rems(1.5).to_pixels(rem) + gpui::Pixels::from(2.0);
    columns
        .iter()
        .enumerate()
        .map(|(ix, column)| {
            let header = shaped(
                &column.title,
                theme.text_size(TextSize::Xs).to_pixels(rem),
                FontWeight::MEDIUM,
                window,
            ) + if column.sortable {
                rems(0.25).to_pixels(rem) + theme.icon_size(IconSize::Xs).to_pixels(rem)
            } else {
                Pixels::ZERO
            };
            (rows
                .iter()
                .map(|row| content_width(&row.cells[ix], column, FontWeight::NORMAL, window, cx))
                .chain(
                    footer.into_iter().map(|cells| {
                        content_width(&cells[ix], column, FontWeight::MEDIUM, window, cx)
                    }),
                )
                .fold(header, |wide, width| wide.max(width))
                + padding)
                // Reserve the next whole pixel so layout snapping never elides a shaped line.
                .ceil()
        })
        .collect()
}

impl From<&'static str> for Cell {
    fn from(text: &'static str) -> Self {
        Self::Text(text.into())
    }
}

impl From<String> for Cell {
    fn from(text: String) -> Self {
        Self::Text(text.into())
    }
}

impl From<f64> for Cell {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    End,
}

/// A figure the footer shows for a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aggregate {
    Sum,
    Average,
    Count,
    Min,
    Max,
}

impl Aggregate {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Sum => "Sum",
            Self::Average => "Avg",
            Self::Count => "Count",
            Self::Min => "Min",
            Self::Max => "Max",
        }
    }
}

/// A column: its key and title, its width, and how its cells read.
#[derive(Clone, Debug)]
pub struct Column {
    pub(crate) key: SharedString,
    pub(crate) title: SharedString,
    pub(crate) width: Option<Rems>,
    pub(crate) align: Align,
    pub(crate) sortable: bool,
    pub(crate) decimals: usize,
    pub(crate) prefix: Option<SharedString>,
    pub(crate) suffix: Option<SharedString>,
    pub(crate) aggregate: Option<Aggregate>,
    pub(crate) scale: bool,
    pub(crate) editable: bool,
    pub(crate) pinned: bool,
}

impl Column {
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            width: None,
            align: Align::Start,
            sortable: true,
            decimals: 0,
            prefix: None,
            suffix: None,
            aggregate: None,
            scale: false,
            editable: false,
            pinned: false,
        }
    }

    /// A fixed width; columns without one share what is left.
    pub fn width(mut self, width: Rems) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets its cells to the end, as numbers read.
    pub fn end(mut self) -> Self {
        self.align = Align::End;
        self
    }

    /// Its header does not sort.
    pub fn unsorted(mut self) -> Self {
        self.sortable = false;
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub fn prefix(mut self, text: impl Into<SharedString>) -> Self {
        self.prefix = Some(text.into());
        self
    }

    pub fn suffix(mut self, text: impl Into<SharedString>) -> Self {
        self.suffix = Some(text.into());
        self
    }

    /// A figure for the footer, over the rows the filter keeps.
    pub fn aggregate(mut self, aggregate: Aggregate) -> Self {
        self.aggregate = Some(aggregate);
        self
    }

    /// Tints each number by where it sits in the column: red low, green high.
    pub fn scale(mut self) -> Self {
        self.scale = true;
        self
    }

    /// A double press on a cell edits its text; the table's `on_edit` gets it.
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }

    /// Holds still at the start while the other columns scroll sideways. Needs a width.
    pub fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }

    pub fn key(&self) -> &SharedString {
        &self.key
    }

    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// A number as this column reads it.
    pub(crate) fn reads(&self, value: f64) -> String {
        format!(
            "{}{}{}",
            self.prefix.as_ref().map_or("", |text| text.as_ref()),
            format::number(value, self.decimals, format::Separators::EN),
            self.suffix.as_ref().map_or("", |text| text.as_ref())
        )
    }
}

/// A cell drawn as its kind asks.
pub(crate) fn draw(cell: &Cell, column: &Column, id: ElementId, cx: &App) -> AnyElement {
    let colors = &cx.theme().colors;
    match cell {
        Cell::Empty => div().into_any_element(),
        Cell::Text(text) => Ellipsis::new(text.clone()).into_any_element(),
        Cell::Number(value) => tabular(div())
            .child(column.reads(*value))
            .into_any_element(),
        Cell::NumericText { value, text } if value.is_finite() => tabular(div())
            .child(Ellipsis::new(text.clone()))
            .into_any_element(),
        Cell::NumericText { .. } => div().into_any_element(),
        Cell::IntegerText { text, .. } => tabular(div())
            .child(Ellipsis::new(text.clone()))
            .into_any_element(),
        Cell::Tag(text, tone) => div()
            .min_w_0()
            .max_w_full()
            .child(Badge::new(text.clone()).tone(*tone))
            .into_any_element(),
        Cell::Progress(share) => div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex_1()
                    .child(ProgressBar::new(id, share.clamp(0.0, 1.0))),
            )
            .child(
                tabular(div())
                    .text_color(colors.fg_muted)
                    .child(format::percent(f64::from(*share), 0, false)),
            )
            .into_any_element(),
        Cell::ProgressPercent(percent) if progress_share(*percent).is_some() => div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .child(div().flex_1().child(ProgressBar::new(
                id,
                progress_share(*percent).expect("checked finite percent"),
            )))
            .child(
                tabular(div())
                    .text_color(colors.fg_muted)
                    .child(raw_percent(*percent).unwrap_or_else(|| "—".to_string())),
            )
            .into_any_element(),
        Cell::ProgressPercent(_) => div().into_any_element(),
        Cell::Spark(values) => Sparkline::new(values.iter().copied()).into_any_element(),
        Cell::SvgCoordinateSpark(points) => {
            Sparkline::coordinates(points.clone()).into_any_element()
        }
        Cell::Person(name) => div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(Avatar::new(id, name.clone()).size(AvatarSize::Xs))
            .child(Ellipsis::new(name.clone()))
            .into_any_element(),
        Cell::PersonWithInitials { name, initials } => div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(
                div()
                    .flex_none()
                    .size(cx.theme().avatar_size(AvatarSize::Xs))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(colors.accent.opacity(0.16))
                    .text_color(colors.accent)
                    .text_size(cx.theme().text_size(TextSize::Xs))
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(initials.clone()),
            )
            .child(Ellipsis::new(name.clone()))
            .into_any_element(),
        Cell::Duration(seconds) => tabular(div())
            .child(format::duration(*seconds, format::DurationStyle::Compact))
            .into_any_element(),
        Cell::Link(label, url) => {
            ExternalLink::new(id, label.clone(), url.clone()).into_any_element()
        }
    }
}

#[cfg(test)]
#[path = "cell_tests.rs"]
mod tests;
