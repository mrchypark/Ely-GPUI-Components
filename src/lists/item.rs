use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div, prelude::*, relative,
};
use smallvec::SmallVec;

use crate::{
    forms::A11yDisabled,
    primitives::{FocusRing, tab_stop},
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
    typography::{Ellipsis, LEADING},
};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One row of a list: something to lead with, a title and a line under it, and something at the end. It lights on hover when it can be pressed, and stays lit when selected.
#[derive(IntoElement)]
pub struct ListItem {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    accessibility_description: Option<SharedString>,
    detail: Option<SharedString>,
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    trailing_below: bool,
    wrap_text: bool,
    selected: bool,
    current: bool,
    disabled: bool,
    tabbable: bool,
    strong: bool,
    quiet: bool,
    struck: bool,
    /// Its place among its list's rows, from one, and their count.
    place: Option<(usize, usize)>,
    on_click: Option<OnClick>,
}

impl ListItem {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            accessibility_description: None,
            detail: None,
            leading: None,
            trailing: None,
            trailing_below: false,
            wrap_text: false,
            selected: false,
            current: false,
            disabled: false,
            tabbable: false,
            strong: false,
            quiet: false,
            struck: false,
            place: None,
            on_click: None,
        }
    }

    /// Sets the title in the strong weight, as a channel with unread messages has it.
    pub fn strong(mut self, strong: bool) -> Self {
        self.strong = strong;
        self
    }

    /// Sets the title in the quiet color, as a muted channel has it.
    pub fn quiet(mut self, quiet: bool) -> Self {
        self.quiet = quiet;
        self
    }

    /// Strikes the title through, as a finished task has it.
    pub fn struck(mut self, struck: bool) -> Self {
        self.struck = struck;
        self
    }

    /// A second line, quieter than the title.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Replaces the row's assistive-tech description without changing visible text.
    pub fn accessibility_description(mut self, text: impl Into<SharedString>) -> Self {
        self.accessibility_description = Some(text.into());
        self
    }

    /// A third line, quieter still, such as a message's first words.
    pub fn detail(mut self, text: impl Into<SharedString>) -> Self {
        self.detail = Some(text.into());
        self
    }

    /// An icon or an avatar before the text.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    /// A time, a count or an action after the text.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }

    /// Places trailing actions below the text, beside the leading icon.
    pub fn trailing_below(mut self, below: bool) -> Self {
        self.trailing_below = below;
        self
    }

    /// Lets title and supporting copy wrap in touch rows instead of truncating.
    pub fn wrap_text(mut self, wrap: bool) -> Self {
        self.wrap_text = wrap;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Rings the row the keyboard is on, in a list that has focus.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// Tells assistive tech it is row `at` of `of`, from one.
    pub fn place(mut self, at: usize, of: usize) -> Self {
        self.place = Some((at, of));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Lets a standalone clickable row take a Tab stop. Lists keep this off.
    pub fn tabbable(mut self, tabbable: bool) -> Self {
        self.tabbable = tabbable;
        self
    }

    pub(crate) fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub(crate) fn title_text(&self) -> &SharedString {
        &self.title
    }

    /// Makes the row pressable. A tabbable row takes focus; other rows preserve focus.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ListItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pressable = self.on_click.is_some() && !self.disabled;
        let focus = self
            .tabbable
            .then(|| tab_stop((self.id.clone(), "focus").into(), pressable, window, cx));
        if self.disabled && focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            window.blur(cx);
        }
        let theme = cx.theme();
        let colors = &theme.colors;
        let wrap_text = self.wrap_text && theme.touch_mode;
        let title_is_filename = self.title.rsplit_once('.').is_some_and(|(_, extension)| {
            !extension.is_empty() && !extension.chars().any(char::is_whitespace)
        });
        let actual_font_scale = f32::from(window.rem_size()) / 16.0 * theme.font_scale;
        let automatic_trailing_below = wrap_text && !self.trailing_below && actual_font_scale > 1.0;
        let trailing_below = self.trailing_below || automatic_trailing_below;
        let compact_wrap_chrome = wrap_text && !self.trailing_below;
        let line = |text: SharedString, wrap: bool| {
            div()
                .min_w_0()
                .line_height(relative(LEADING))
                .when(wrap_text && wrap, |line| {
                    line.whitespace_normal().child(text.clone())
                })
                .when(!wrap_text || !wrap, |line| line.child(Ellipsis::new(text)))
        };
        let title_selector = format!("list-title-{}", self.title);
        let row_selector = format!("list-item-{}", self.title);
        let description_selector = format!(
            "item-description-{}",
            self.description.as_deref().unwrap_or_default()
        );
        let trailing_selector = format!("list-trailing-{}", self.title);
        let below_selector = trailing_selector.clone();
        let accessibility_description = self
            .accessibility_description
            .clone()
            .or(self.description.clone());
        let (below, trailing) = if trailing_below {
            (self.trailing, None)
        } else {
            (None, self.trailing)
        };
        let row = div()
            .id(self.id)
            .debug_selector(move || row_selector)
            .role(if self.tabbable {
                Role::Button
            } else {
                Role::ListItem
            })
            .aria_label(self.title.clone())
            .aria_selected(self.selected)
            .when_some(accessibility_description, |row, text| {
                row.aria_description(text)
            })
            .when_some(self.place, |row, (at, of)| {
                row.aria_position_in_set(at).aria_size_of_set(of)
            })
            .flex()
            .when(wrap_text, |row| row.flex_shrink_0())
            .items_center()
            .when(compact_wrap_chrome, |row| {
                row.gap(theme.touch_spacing()).px(theme.touch_spacing())
            })
            .when(!compact_wrap_chrome, |row| row.gap_3().px_3())
            .py_1p5()
            .when(trailing_below, |row| {
                row.items_start()
                    .px(theme.touch_spacing() * 1.5)
                    .py(theme.touch_spacing() * 0.75)
                    .gap(theme.touch_spacing() * 1.5)
            })
            .min_h(theme.control_height(ControlSize::Lg))
            .map(|row| theme.touch_target(row))
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(if self.current {
                colors.focus
            } else {
                gpui::transparent_black()
            })
            .when(self.selected, |row| {
                row.debug_selector(|| format!("item-selected-{}", self.title))
                    .bg(colors.active)
            })
            .when(self.disabled, |row| row.opacity(0.5))
            .when_some(focus.filter(|_| pressable), |row, focus| {
                row.track_focus(&focus).focus_ring(cx)
            })
            .when_some(self.on_click.filter(|_| pressable), |row, on_click| {
                row.cursor_pointer()
                    .when(!self.selected, |row| {
                        row.hover(|style| style.bg(colors.hover))
                            // A phone never hovers, so the press itself shows the row pressed.
                            .active(|style| style.bg(colors.hover))
                    })
                    .when(!self.tabbable, |row| {
                        row.on_mouse_down(MouseButton::Left, |_, window, _| {
                            window.prevent_default()
                        })
                    })
                    .on_click(move |event, window, cx| on_click(event, window, cx))
            })
            .children(self.leading.map(|leading| div().flex_none().child(leading)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        line(self.title, !title_is_filename)
                            .debug_selector(move || title_selector)
                            .text_size(theme.text_size(TextSize::Base))
                            .when(self.strong, |title| title.font_weight(FontWeight::SEMIBOLD))
                            .when(self.struck, |title| title.line_through())
                            .text_color(if self.quiet {
                                colors.fg_muted
                            } else {
                                colors.fg
                            }),
                    )
                    .children(self.description.map(|text| {
                        line(text.clone(), true)
                            .debug_selector(move || description_selector)
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg_muted)
                    }))
                    .children(self.detail.map(|text| {
                        line(text, true)
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg_subtle)
                    }))
                    .children(below.map(|actions| {
                        div()
                            .when(automatic_trailing_below, |trailing| {
                                trailing
                                    .debug_selector(move || below_selector)
                                    .text_size(theme.text_size(TextSize::Sm))
                                    .text_color(colors.fg_subtle)
                                    .whitespace_normal()
                            })
                            .w_full()
                            .min_w_0()
                            .mt(theme.touch_spacing())
                            .child(actions)
                    })),
            )
            .children(trailing.map(|trailing| {
                div()
                    .debug_selector(move || trailing_selector)
                    .flex_none()
                    .text_size(theme.text_size(TextSize::Sm))
                    .text_color(colors.fg_subtle)
                    .child(trailing)
            }));
        if self.disabled {
            A11yDisabled::new(row).into_any_element()
        } else {
            row.into_any_element()
        }
    }
}

#[cfg(test)]
mod tests;

/// Rows in a column; `divided` draws a hairline between them.
#[derive(IntoElement, Default)]
pub struct List {
    rows: SmallVec<[AnyElement; 8]>,
    divided: bool,
}

impl List {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn divided(mut self) -> Self {
        self.divided = true;
        self
    }
}

impl ParentElement for List {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}

impl RenderOnce for List {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let border = cx.theme().colors.border;
        let divided = self.divided;
        div()
            .flex()
            .flex_col()
            .when(!divided, |list| list.gap_0p5())
            .children(self.rows.into_iter().enumerate().map(move |(ix, row)| {
                div()
                    .when(divided && ix > 0, |row| {
                        row.border_t_1().border_color(border)
                    })
                    .child(row)
            }))
    }
}
