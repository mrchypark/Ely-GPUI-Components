use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div,
    prelude::*,
};

use crate::{
    forms::{Input, InputEvent, TextInput},
    layout::{Collapsible, seeded::use_seeded},
    primitives::Disclosure,
    theme::{ActiveTheme, ControlSize, TextSize},
};

/// Labels and their values, side by side or stacked.
#[derive(IntoElement, Default)]
pub struct DescriptionList {
    /// Label, value, and the value as words when text.
    items: Vec<(SharedString, AnyElement, Option<SharedString>)>,
    stacked: bool,
    lined: bool,
}

impl DescriptionList {
    pub fn new() -> Self {
        Self::default()
    }

    /// A label and its value, any element.
    pub fn item(mut self, label: impl Into<SharedString>, value: impl IntoElement) -> Self {
        self.items
            .push((label.into(), value.into_any_element(), None));
        self
    }

    /// A label and its text, both spoken.
    pub fn text(mut self, label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.items
            .push((label.into(), value.clone().into_any_element(), Some(value)));
        self
    }

    /// Each label above its value, for narrow places.
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// A hairline between rows.
    pub fn lined(mut self) -> Self {
        self.lined = true;
        self
    }
}

impl RenderOnce for DescriptionList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let (stacked, lined, last) = (self.stacked, self.lined, self.items.len().saturating_sub(1));
        div()
            .flex()
            .flex_col()
            .text_size(theme.text_size(TextSize::Base))
            .children(
                self.items
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (label, value, spoken))| {
                        let said =
                            spoken.map(|spoken| SharedString::from(format!("{label}: {spoken}")));
                        let label = div().text_color(colors.fg_muted).child(label);
                        div()
                            .id((
                                ElementId::Name(
                                    said.clone().unwrap_or_else(|| "description".into()),
                                ),
                                format!("row-{ix}"),
                            ))
                            .when_some(said, |row, said| row.role(Role::Label).aria_label(said))
                            .flex()
                            .when(stacked, |row| row.flex_col().gap_0p5())
                            .when(!stacked, |row| {
                                row.flex_wrap().items_end().gap_x_4().gap_y_0p5()
                            })
                            .py_2()
                            .when(lined && ix < last, |row| {
                                row.border_b_1().border_color(colors.border)
                            })
                            .child(if stacked {
                                label.text_size(theme.text_size(TextSize::Sm))
                            } else {
                                label.flex_none().w(theme.label_width())
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .when(stacked, |value| value.min_w_0())
                                    .when(!stacked, |value| value.min_w(theme.label_width() * 0.5))
                                    .text_color(colors.fg)
                                    .child(div().flex_1().min_w_0().child(value)),
                            )
                    }),
            )
    }
}

/// A titled group of a `PropertyGrid`, open unless `folded`.
pub struct PropertyGroup {
    title: SharedString,
    open: bool,
    rows: Vec<(SharedString, AnyElement)>,
}

impl PropertyGroup {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            open: true,
            rows: Vec::new(),
        }
    }

    /// Starts folded.
    pub fn folded(mut self) -> Self {
        self.open = false;
        self
    }

    /// A property's name and the editor that changes it.
    pub fn row(mut self, name: impl Into<SharedString>, editor: impl IntoElement) -> Self {
        self.rows.push((name.into(), editor.into_any_element()));
        self
    }
}

/// An inspector's table of folding groups of named editors.
#[derive(IntoElement)]
pub struct PropertyGrid {
    id: ElementId,
    groups: Vec<PropertyGroup>,
    disabled: bool,
}

impl PropertyGrid {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            groups: Vec::new(),
            disabled: false,
        }
    }

    pub fn group(mut self, group: PropertyGroup) -> Self {
        self.groups.push(group);
        self
    }

    /// Keeps field editors and group folding inert.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A text editor whose change callback is retained with the property grid.
    pub fn text_input(
        id: impl Into<ElementId>,
        value: impl Into<SharedString>,
        label: impl Into<SharedString>,
        disabled: bool,
        on_change: impl Fn(String, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (id, value, label) = (id.into(), value.into(), label.into());
        let held = window.use_keyed_state((id.clone(), "text"), cx, |window, cx| {
            let input = cx.new(|cx| {
                let mut input = TextInput::new(window, cx).label(label);
                input.set_text(value.to_string(), cx);
                input.set_disabled(disabled, cx);
                input
            });
            let callback = std::rc::Rc::new(on_change);
            let sub = cx.subscribe(&input, move |_, input, event: &InputEvent, cx| {
                if *event == InputEvent::Changed {
                    callback(input.read(cx).text().to_owned(), cx);
                }
            });
            HeldPropertyText { input, _sub: sub }
        });
        let input = held.read(cx).input.clone();
        input.update(cx, |input, cx| input.set_disabled(disabled, cx));
        Input::new(&input).into_any_element()
    }
}

struct HeldPropertyText {
    input: Entity<TextInput>,
    _sub: Subscription,
}

impl RenderOnce for PropertyGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let folds: Vec<_> = self
            .groups
            .iter()
            .enumerate()
            .map(|(ix, group)| {
                use_seeded(
                    (self.id.clone(), format!("fold-{ix}")),
                    group.open,
                    window,
                    cx,
                )
            })
            .collect();
        let theme = cx.theme();
        let colors = &theme.colors;
        let row_height = theme.control_height(ControlSize::Md);
        let (id, disabled) = (self.id.clone(), self.disabled);
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .text_size(theme.text_size(TextSize::Sm))
            .children(self.groups.into_iter().enumerate().map(
                |(ix, PropertyGroup { title, rows, .. })| {
                    let shown = folds[ix].read(cx).value;
                    let (toggle, key) = (folds[ix].clone(), title.clone());
                    let chevron = Disclosure::new((id.clone(), format!("chevron-{ix}")), shown);
                    div()
                        .when(ix > 0, |group| {
                            group.border_t_1().border_color(colors.border)
                        })
                        .child(
                            div()
                                .id((id.clone(), format!("group-{ix}")))
                                .debug_selector(move || format!("property-grid-group-{ix}"))
                                .flex()
                                .items_center()
                                .gap_1()
                                .h(row_height)
                                .px_2()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colors.fg)
                                .when(!disabled, |header| {
                                    header
                                        .cursor_pointer()
                                        .hover(|style| style.bg(colors.hover))
                                        .on_click(move |_, _, cx| {
                                            log::info!(
                                                "property grid: {key} {}",
                                                if shown { "folded" } else { "opened" }
                                            );
                                            toggle.update(cx, |fold, cx| {
                                                fold.value = !shown;
                                                cx.notify();
                                            })
                                        })
                                })
                                .child(chevron)
                                .child(title),
                        )
                        .child(
                            Collapsible::new((id.clone(), format!("rows-{ix}")), shown).child(
                                div()
                                    .pb_1()
                                    .children(rows.into_iter().map(|(name, editor)| {
                                        // Too narrow for both: the editor goes below.
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_x_3()
                                            .gap_y_1()
                                            .min_h(row_height)
                                            .py_0p5()
                                            .pl_6()
                                            .pr_2()
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .w(theme.label_width() * 0.65)
                                                    .text_color(colors.fg_muted)
                                                    .child(name),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(theme.label_width() * 0.85)
                                                    .child(editor),
                                            )
                                    })),
                            ),
                        )
                },
            ))
    }
}
