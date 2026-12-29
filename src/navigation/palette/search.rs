use super::{Group, Palette, PaletteChrome, Row, query_field};
use crate::{
    forms::{Choice, OnValue, Run},
    i18n,
    typography::Highlight,
};
use gpui::{App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, SharedString, Window};
use std::rc::Rc;

pub(crate) type Search = Rc<dyn Fn(&str) -> Vec<(SharedString, Vec<Choice>)>>;

/// A category filter chip shown beneath the search field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchFilter {
    pub value: SharedString,
    pub label: SharedString,
}

impl SearchFilter {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// Searches through the owner's function, which answers a query with results grouped by where they were found. Matches are marked.
#[derive(IntoElement)]
pub struct SearchPalette {
    id: ElementId,
    usable_bounds: Option<Bounds<Pixels>>,
    search: Search,
    selected: Option<SharedString>,
    disabled: bool,
    filters: Vec<SearchFilter>,
    active_filter: Option<SharedString>,
    on_filter: Option<OnValue>,
    show_footer: bool,
    on_open: Option<OnValue>,
    on_close: Run,
}

impl SearchPalette {
    /// `search` answers the empty query too, with what shows first. Results cannot be disabled.
    pub fn new(
        id: impl Into<ElementId>,
        search: impl Fn(&str) -> Vec<(SharedString, Vec<Choice>)> + 'static,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            search: Rc::new(search),
            usable_bounds: None,
            selected: None,
            disabled: false,
            filters: Vec::new(),
            active_filter: None,
            on_filter: None,
            show_footer: true,
            on_open: None,
            on_close: Rc::new(on_close),
        }
    }

    pub fn on_open(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    pub fn selected(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Category filter chips rendered under the search input.
    pub fn filters(mut self, filters: impl IntoIterator<Item = SearchFilter>) -> Self {
        self.filters = filters.into_iter().collect();
        self
    }

    /// Value of the currently active category filter chip.
    pub fn active_filter(mut self, value: impl Into<SharedString>) -> Self {
        self.active_filter = Some(value.into());
        self
    }

    /// Called when the user selects a category filter chip.
    pub fn on_filter(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_filter = Some(Rc::new(handler));
        self
    }

    /// Shows or hides the desktop keyboard hint footer and header Esc cap (defaults to `true`).
    pub fn show_footer(mut self, show: bool) -> Self {
        self.show_footer = show;
        self
    }

    /// Current usable rectangle in logical window coordinates.
    pub fn usable_bounds(mut self, bounds: Bounds<Pixels>) -> Self {
        self.usable_bounds = Some(bounds);
        self
    }

    pub(crate) fn from_parts(
        id: ElementId,
        search: Search,
        on_open: Option<OnValue>,
        on_close: Run,
    ) -> Self {
        Self {
            id,
            search,
            usable_bounds: None,
            selected: None,
            disabled: false,
            filters: Vec::new(),
            active_filter: None,
            on_filter: None,
            show_footer: true,
            on_open,
            on_close,
        }
    }

    pub(crate) fn palette(self, window: &mut Window, cx: &mut App) -> Palette {
        let placeholder = i18n::text(cx, "palette.search.placeholder", &[]);
        let input = query_field(&self.id, placeholder, window, cx);
        let query = input.read(cx).text().trim().to_string();
        let results = (self.search)(&query);
        let disabled = results
            .iter()
            .flat_map(|(_, results)| results)
            .filter(|result| result.disabled)
            .map(|result| result.value.clone())
            .collect();
        let groups = results
            .into_iter()
            .filter(|(_, results)| !results.is_empty())
            .map(|(title, results)| Group {
                title: Some(title),
                rows: results
                    .into_iter()
                    .map(|result| Row {
                        value: result.value.clone(),
                        name: result.label.clone(),
                        icon: result.icon,
                        label: Highlight::matching(result.label, &query).into_any_element(),
                        detail: result
                            .note
                            .map(|note| Highlight::matching(note, &query).into_any_element()),
                        end: None,
                    })
                    .collect(),
            })
            .collect();
        Palette {
            id: self.id,
            usable_bounds: self.usable_bounds,
            input,
            groups,
            start: 0,
            selected: self.selected,
            disabled,
            enabled: !self.disabled,
            empty: if query.is_empty() {
                i18n::text(cx, "palette.search.idle", &[])
            } else {
                i18n::text(cx, "palette.search.empty", &[("query", &query)])
            },
            on_pick: self.on_open,
            on_close: self.on_close,
        }
    }
}

impl RenderOnce for SearchPalette {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let chrome = PaletteChrome {
            filters: std::mem::take(&mut self.filters),
            active_filter: self.active_filter.take(),
            on_filter: self.on_filter.take(),
            footer: self.show_footer,
            polished_rows: true,
        };
        self.palette(window, cx).overlay_with(chrome, window, cx)
    }
}
