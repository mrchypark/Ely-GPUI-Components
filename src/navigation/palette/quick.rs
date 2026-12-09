use super::*;

#[derive(IntoElement)]
pub struct QuickOpen {
    id: ElementId,
    usable_bounds: Option<Bounds<Pixels>>,
    items: Vec<Choice>,
    recent: Vec<SharedString>,
    selected: Option<SharedString>,
    disabled: bool,
    on_open: Option<OnValue>,
    on_close: Run,
}

impl QuickOpen {
    pub fn new(
        id: impl Into<ElementId>,
        paths: impl IntoIterator<Item = impl Into<SharedString>>,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            items: paths
                .into_iter()
                .map(|path| {
                    let path = path.into();
                    Choice::new(path.clone(), path)
                })
                .collect(),
            usable_bounds: None,
            recent: Vec::new(),
            selected: None,
            disabled: false,
            on_open: None,
            on_close: Rc::new(on_close),
        }
    }

    /// Current usable rectangle in logical window coordinates.
    pub fn usable_bounds(mut self, bounds: Bounds<Pixels>) -> Self {
        self.usable_bounds = Some(bounds);
        self
    }

    /// Recent paths, newest first.
    pub fn recent(mut self, paths: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.recent = paths.into_iter().map(Into::into).collect();
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = Choice>) -> Self {
        self.items = items.into_iter().collect();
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

    pub fn on_open(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }
}

/// A file row: its name, then its folder, each with the hits that fall in it.
fn file_row(item: &Choice, hits: &[Range<usize>], cx: &App) -> Row {
    let path = &item.value;
    let name_at = path.rfind('/').map_or(0, |slash| slash + 1);
    let within = |from: usize, to: usize| -> Vec<Range<usize>> {
        hits.iter()
            .map(|hit| hit.start.max(from)..hit.end.min(to))
            .filter(|hit| hit.start < hit.end)
            .map(|hit| hit.start - from..hit.end - from)
            .collect()
    };
    let folder = &path[..name_at.saturating_sub(1)];
    Row {
        value: path.clone(),
        name: item.label.clone(),
        icon: Some(IconName::File),
        label: marked(
            path[name_at..].to_string().into(),
            within(name_at, path.len()),
            cx,
        ),
        detail: (!folder.is_empty())
            .then(|| marked(folder.to_string().into(), within(0, folder.len()), cx)),
        end: None,
    }
}

impl RenderOnce for QuickOpen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let placeholder = i18n::text(cx, "palette.open.placeholder", &[]);
        let input = query_field(&self.id, placeholder, window, cx);
        let query = input.read(cx).text().trim().to_string();
        let (group, empty) = if query.is_empty() {
            let recent = !self.recent.is_empty();
            let rows = (if recent {
                self.recent
                    .iter()
                    .filter_map(|path| self.items.iter().find(|item| item.value == *path))
                    .collect::<Vec<_>>()
            } else {
                self.items.iter().collect()
            })
            .into_iter()
            .map(|item| file_row(item, &[], cx))
            .collect();
            (
                Group {
                    title: recent.then(|| i18n::text(cx, "palette.recent", &[])),
                    rows,
                },
                i18n::text(cx, "palette.open.idle", &[]),
            )
        } else {
            let rows = ranked(self.items.iter(), &query, |item| &item.value[..])
                .into_iter()
                .take(SHOWN)
                .map(|(item, fit)| file_row(item, &fit.hits, cx))
                .collect();
            (
                Group { title: None, rows },
                i18n::text(cx, "palette.open.empty", &[]),
            )
        };
        let disabled = self
            .items
            .iter()
            .filter(|item| item.disabled)
            .map(|item| item.value.clone())
            .collect();
        Palette {
            id: self.id,
            usable_bounds: self.usable_bounds,
            input,
            groups: vec![group],
            start: 0,
            selected: self.selected,
            disabled,
            enabled: !self.disabled,
            empty,
            on_pick: self.on_open,
            on_close: self.on_close,
        }
        .overlay(window, cx)
    }
}

/// Documents, sessions and projects, most recent first. It opens on the one before the current, so Enter goes back.
#[derive(IntoElement)]
pub struct QuickSwitcher {
    id: ElementId,
    usable_bounds: Option<Bounds<Pixels>>,
    items: Vec<Choice>,
    selected: Option<SharedString>,
    disabled: bool,
    on_switch: Option<OnValue>,
    on_close: Run,
}

impl QuickSwitcher {
    /// Each item's note says what it is.
    pub fn new(
        id: impl Into<ElementId>,
        items: impl IntoIterator<Item = Choice>,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        let items: Vec<Choice> = items.into_iter().collect();
        Self {
            id: id.into(),
            items,
            usable_bounds: None,
            selected: None,
            disabled: false,
            on_switch: None,
            on_close: Rc::new(on_close),
        }
    }

    /// Current usable rectangle in logical window coordinates.
    pub fn usable_bounds(mut self, bounds: Bounds<Pixels>) -> Self {
        self.usable_bounds = Some(bounds);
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

    pub fn on_switch(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_switch = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for QuickSwitcher {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let placeholder = i18n::text(cx, "palette.switch.placeholder", &[]);
        let input = query_field(&self.id, placeholder, window, cx);
        let query = input.read(cx).text().trim().to_string();
        let row = |item: &Choice, hits: Vec<Range<usize>>| Row {
            value: item.value.clone(),
            name: item.label.clone(),
            icon: item.icon,
            label: marked(item.label.clone(), hits, cx),
            detail: None,
            end: item.note.clone().map(|note| note.into_any_element()),
        };
        let (rows, start) = if query.is_empty() {
            (
                self.items
                    .iter()
                    .map(|item| row(item, Vec::new()))
                    .collect(),
                1,
            )
        } else {
            let fits = ranked(self.items.iter(), &query, |item| &item.label[..]);
            (
                fits.into_iter()
                    .map(|(item, fit)| row(item, fit.hits))
                    .collect(),
                0,
            )
        };
        let disabled = self
            .items
            .iter()
            .filter(|item| item.disabled)
            .map(|item| item.value.clone())
            .collect();
        Palette {
            id: self.id,
            usable_bounds: self.usable_bounds,
            input,
            groups: vec![Group { title: None, rows }],
            start,
            selected: self.selected,
            disabled,
            enabled: !self.disabled,
            empty: i18n::text(cx, "palette.switch.empty", &[]),
            on_pick: self.on_switch,
            on_close: self.on_close,
        }
        .overlay(window, cx)
    }
}
