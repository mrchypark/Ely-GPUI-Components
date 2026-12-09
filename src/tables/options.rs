use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, SharedString, Styled, Window, div};

use super::{Cell, Column, FilterRule, Row, SortKey, rules::sorted_by, table::DataTable};
use crate::theme::Density;

impl DataTable {
    pub fn new(id: impl Into<ElementId>, columns: impl IntoIterator<Item = Column>) -> Self {
        Self {
            id: id.into(),
            base: div().w_full().min_w_0(),
            columns: columns.into_iter().collect(),
            rows: Rc::default(),
            query: SharedString::default(),
            filters: Vec::new(),
            any: false,
            sorts: Vec::new(),
            natural_text_sort: false,
            hidden: Vec::new(),
            page_size: None,
            virtualized: false,
            selected: None,
            on_select: None,
            on_page_change: None,
            on_sort_request: None,
            footer_cells: None,
            detail: None,
            on_detail_change: None,
            group_by: None,
            on_edit: None,
            density: Density::Standard,
            disabled: false,
            fit_content: false,
        }
    }

    /// The rows, owned or shared; a shared list is not copied.
    pub fn rows(mut self, rows: impl Into<Rc<Vec<Row>>>) -> Self {
        self.rows = rows.into();
        self
    }

    /// Keeps the rows holding this text in any cell.
    pub fn query(mut self, query: impl Into<SharedString>) -> Self {
        self.query = query.into();
        self
    }

    /// Rules from a `FilterBuilder`: rows pass them all, or any when `any`.
    pub fn filters(mut self, rules: impl IntoIterator<Item = FilterRule>, any: bool) -> Self {
        self.filters = rules.into_iter().collect();
        self.any = any;
        self
    }

    /// Sort keys from the owner, such as a `SortBuilder`'s; header presses change them until the owner sends new ones.
    pub fn sorts(mut self, keys: impl IntoIterator<Item = SortKey>) -> Self {
        self.sorts = keys
            .into_iter()
            .map(|key| (key.column, key.rising))
            .collect();
        self
    }

    /// Compares digit runs in displayed cell text by magnitude while preserving the default sort.
    pub fn natural_text_sort(mut self, natural_text_sort: bool) -> Self {
        self.natural_text_sort = natural_text_sort;
        self
    }

    /// Returns every supplied row key in configured sort order only, ignoring query, filters, paging, and selection.
    pub fn sorted_row_keys(&self) -> Vec<SharedString> {
        let keys: Vec<(usize, bool)> = self
            .sorts
            .iter()
            .filter_map(|(key, rising)| {
                self.columns
                    .iter()
                    .position(|column| column.key == *key)
                    .map(|column| (column, *rising))
            })
            .collect();
        let order: Vec<usize> = (0..self.rows.len()).collect();
        let order = if keys.is_empty() {
            order
        } else {
            sorted_by(&self.rows, order, &keys, self.natural_text_sort)
        };
        order
            .into_iter()
            .map(|row| self.rows[row].key.clone())
            .collect()
    }

    /// Columns left out, such as a toolbar's menu hides.
    pub fn hidden(mut self, keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.hidden = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Splits the rows into pages of `size`.
    pub fn paged(mut self, size: usize) -> Self {
        assert!(size > 0, "a page holds at least a row");
        self.page_size = Some(size);
        self
    }

    /// Draws only the rows in view, for long tables. Give it a height.
    pub fn virtualized(mut self) -> Self {
        self.virtualized = true;
        self
    }

    /// Shows a box on each row; `keys` are the rows selected.
    pub fn selected(mut self, keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.selected = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Gets a one-based page after a pager gesture, with the active page size.
    pub fn on_page_change(
        mut self,
        handler: impl Fn(usize, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_page_change = Some(Rc::new(handler));
        self
    }

    /// Requests a caller-owned sort after a header press, with whether Shift was held.
    pub fn on_sort_request(
        mut self,
        handler: impl Fn(&SharedString, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort_request = Some(Rc::new(handler));
        self
    }

    /// Caller-owned cells for an aligned footer; one cell is required per source column.
    pub fn footer_cells(mut self, cells: Vec<Cell>) -> Self {
        self.footer_cells = Some(Rc::new(cells));
        self
    }

    /// Keeps table data and layout visible while stopping table interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A disclosure on each row opens what `detail` draws for it, under the row.
    pub fn detail(
        mut self,
        detail: impl Fn(&SharedString, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.detail = Some(Rc::new(detail));
        self
    }

    /// Reports a row's key and resulting disclosure state after the user toggles its detail.
    pub fn on_detail_change(
        mut self,
        handler: impl Fn(&SharedString, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_detail_change = Some(Rc::new(handler));
        self
    }

    /// Gathers rows under their value in column `key`; each group folds.
    pub fn group_by(mut self, key: impl Into<SharedString>) -> Self {
        self.group_by = Some(key.into());
        self
    }

    /// Gets a row's key, a column's key and the new text, after a double press on an editable cell.
    pub fn on_edit(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.density = density;
        self
    }

    /// Fits automatic columns to their shaped header, cell, and footer content.
    pub fn fit_content(mut self, fit_content: bool) -> Self {
        self.fit_content = fit_content;
        self
    }
}
