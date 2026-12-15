use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: SharedString,
    pub path: SharedString,
    pub branch: Option<SharedString>,
    pub opened: SharedString,
    pub pinned: bool,
}

/// Pinned projects first, then the rest in the order given.
pub(crate) fn ordered(projects: &[Project]) -> Vec<(usize, &Project)> {
    let mut all: Vec<(usize, &Project)> = projects.iter().enumerate().collect();
    all.sort_by_key(|(_, project)| !project.pinned);
    all
}

pub(super) type OnIndex = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Projects opened before, pinned ones first: each with its path, branch and when; a press opens one, the pin keeps it on top.
#[derive(IntoElement)]
pub struct RecentProjects {
    id: ElementId,
    projects: Vec<Project>,
    on_open: Option<OnIndex>,
    on_pin: Option<OnIndex>,
    on_remove: Option<OnIndex>,
}

impl RecentProjects {
    pub fn new(id: impl Into<ElementId>, projects: impl IntoIterator<Item = Project>) -> Self {
        Self {
            id: id.into(),
            projects: projects.into_iter().collect(),
            on_open: None,
            on_pin: None,
            on_remove: None,
        }
    }

    pub fn on_open(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    pub fn on_pin(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pin = Some(Rc::new(handler));
        self
    }

    pub fn on_remove(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RecentProjects {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let compact = window.viewport_size().width
            < theme
                .touch_compact_width()
                .max((theme.label_width() * 4.).to_pixels(window.rem_size()));
        let rows = ordered(&self.projects).into_iter().map(|(ix, project)| {
            let (open, pin, remove) = (
                self.on_open.clone(),
                self.on_pin.clone(),
                self.on_remove.clone(),
            );
            let button = |key: &'static str,
                          icon: IconName,
                          words: SharedString,
                          action: Option<OnIndex>| {
                IconButton::new((self.id.clone(), format!("{key}-{ix}")), icon)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .tooltip(words)
                    .when_some(action, move |button, action| {
                        button.on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            action(ix, window, cx)
                        })
                    })
            };
            let (pin_icon, pin_tip) = if project.pinned {
                (
                    IconName::PinOff,
                    i18n::text(cx, "palette.project.unpin", &[]),
                )
            } else {
                (IconName::Pin, i18n::text(cx, "palette.project.pin", &[]))
            };
            let remove_tip = i18n::text(cx, "palette.project.remove", &[]);
            div()
                .id((self.id.clone(), format!("project-{ix}")))
                .debug_selector(|| format!("welcome-page-project-{ix}"))
                .flex()
                .flex_wrap()
                .when(compact, |row| row.flex_col().items_start().gap_1())
                .when(!compact, |row| row.items_center().gap_3())
                .px_2()
                .when(compact, |row| row.px_1())
                .py_1p5()
                .rounded(theme.radius(Radius::Md))
                .cursor_pointer()
                .hover(|row| row.bg(colors.hover))
                .when_some(open, |row, open| {
                    row.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(move |_, window, cx| {
                            log::info!("recent projects: open {ix}");
                            open(ix, window, cx)
                        })
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_3()
                        .when(compact, |detail| detail.w_full())
                        .when(compact, |detail| detail.gap_2())
                        .when(!compact, |detail| detail.min_w(theme.label_width()))
                        .child(
                            Icon::new(IconName::Folder)
                                .size(IconSize::Md)
                                .color(colors.fg_muted),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .debug_selector(|| {
                                            format!("welcome-page-project-label-{ix}")
                                        })
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(colors.fg)
                                        .child(project.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(theme.text_size(TextSize::Xs))
                                        .text_color(colors.fg_subtle)
                                        .child(Ellipsis::new(project.path.clone())),
                                ),
                        ),
                )
                .child(
                    div()
                        .debug_selector(|| format!("welcome-page-project-controls-{ix}"))
                        .flex()
                        .items_center()
                        .gap_3()
                        .when(compact, |controls| controls.w_full().flex_wrap())
                        .children(project.branch.clone().map(|branch| {
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_size(theme.text_size(TextSize::Xs))
                                .text_color(colors.fg_muted)
                                .child(
                                    Icon::new(IconName::GitBranch)
                                        .size(IconSize::Xs)
                                        .color(colors.fg_subtle),
                                )
                                .child(branch)
                        }))
                        .child(
                            div()
                                .text_size(theme.text_size(TextSize::Xs))
                                .text_color(colors.fg_subtle)
                                .child(project.opened.clone()),
                        )
                        .child(button("pin", pin_icon, pin_tip, pin))
                        .child(button("remove", IconName::X, remove_tip, remove)),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .text_size(theme.text_size(TextSize::Sm))
            .children(rows)
    }
}

type OnClose = Rc<dyn Fn(&mut Window, &mut App)>;

/// A palette of projects by name or path, pinned ones first; a pick opens it.
#[derive(IntoElement)]
pub struct ProjectSwitcher {
    id: ElementId,
    usable_bounds: Option<Bounds<Pixels>>,
    projects: Vec<Project>,
    on_open: Option<OnIndex>,
    on_close: OnClose,
}

impl ProjectSwitcher {
    /// Current usable rectangle in logical window coordinates.
    pub fn usable_bounds(mut self, bounds: Bounds<Pixels>) -> Self {
        self.usable_bounds = Some(bounds);
        self
    }

    /// Render it while open; `on_close` runs on Escape, a click outside, or a pick.
    pub fn new(
        id: impl Into<ElementId>,
        projects: impl IntoIterator<Item = Project>,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            projects: projects.into_iter().collect(),
            on_open: None,
            on_close: Rc::new(on_close),
            usable_bounds: None,
        }
    }

    pub fn on_open(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ProjectSwitcher {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = query_field(
            &self.id,
            i18n::text(cx, "palette.project.placeholder", &[]),
            window,
            cx,
        );
        let query = input.read(cx).text().trim().to_string();
        let colors = cx.theme().colors.clone();
        let mut found: Vec<(i32, Row)> = ordered(&self.projects)
            .into_iter()
            .filter_map(|(ix, project)| {
                let (score, hits) = if query.is_empty() {
                    (0, Vec::new())
                } else {
                    fit(&query, project)?
                };
                Some((
                    score,
                    Row {
                        value: ix.to_string().into(),
                        name: project.name.clone(),
                        icon: Some(if project.pinned {
                            IconName::Pin
                        } else {
                            IconName::Folder
                        }),
                        label: marked(project.name.clone(), hits, cx),
                        detail: Some(
                            div()
                                .text_color(colors.fg_subtle)
                                .child(project.path.clone())
                                .into_any_element(),
                        ),
                        end: Some(
                            div()
                                .text_color(colors.fg_subtle)
                                .child(project.opened.clone())
                                .into_any_element(),
                        ),
                    },
                ))
            })
            .collect();
        if !query.is_empty() {
            found.sort_by(|(a, _), (b, _)| b.cmp(a));
        }
        let on_pick = self.on_open.map(|open| {
            Rc::new(
                move |value: &SharedString, window: &mut Window, cx: &mut App| {
                    open(
                        value.parse().expect("a project row carries its place"),
                        window,
                        cx,
                    )
                },
            ) as Rc<dyn Fn(&SharedString, &mut Window, &mut App)>
        });
        Palette {
            id: self.id,
            usable_bounds: self.usable_bounds,
            input,
            groups: vec![Group {
                title: None,
                rows: found.into_iter().map(|(_, row)| row).collect(),
            }],
            start: 0,
            selected: None,
            disabled: Vec::new(),
            enabled: true,
            empty: i18n::text(cx, "palette.project.empty", &[]),
            on_pick,
            on_close: self.on_close,
        }
        .overlay(window, cx)
    }
}

/// How well `query` fits a project, by name or else by path, and the name's letters it marks; a path match marks none.
pub(super) fn fit(query: &str, project: &Project) -> Option<(i32, Vec<std::ops::Range<usize>>)> {
    if let Some(fit) = fuzzy(query, &project.name) {
        return Some((fit.score, fit.hits));
    }
    fuzzy(query, &project.path).map(|fit| (fit.score, Vec::new()))
}
