use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*,
};

use crate::{
    buttons::{Button, ButtonVariant},
    forms::{AccessibleElement, Run, Semantics},
    motion::Pulse,
    overlays::Popover,
    primitives::FocusRing,
    theme::{ActiveTheme, ControlSize, TextSize},
};

/// The dot: a Tab stop that opens the tip on a press or on Enter.
#[derive(IntoElement)]
struct Dot {
    id: ElementId,
    disabled: bool,
    toggle: Run,
}

impl RenderOnce for Dot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let side = theme.onboarding().hotspot;
        // Enlarge the dot hit box for touch; keep the pulse size unchanged.
        let hit = theme.touch_minimum(side.to_pixels(window.rem_size()) * 2.0);
        let toggle = self.toggle;
        let dot = div()
            .id(self.id.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(hit)
            .rounded_full()
            .border_1()
            .border_color(gpui::transparent_black())
            .debug_selector(|| "hotspot-dot".into())
            .child(
                Pulse::new((self.id, "pulse"))
                    .size(side)
                    .rounded_full()
                    .bg(theme.colors.accent),
            );
        let dot = dot.when(!self.disabled, |dot| {
            dot.tab_index(0)
                .focus_ring(cx)
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_, window, cx| toggle(window, cx))
        });
        AccessibleElement {
            body: dot,
            semantics: Semantics {
                disabled: self.disabled,
                ..Default::default()
            },
        }
    }
}

/// A dot that calls out something new, with rings that widen from it; a press or Enter opens a tip beside it with a title, a line and Got it. Under reduced motion no ring shows.
#[derive(IntoElement)]
pub struct Hotspot {
    usable_bounds: Option<gpui::Bounds<gpui::Pixels>>,
    id: ElementId,
    title: SharedString,
    body: SharedString,
    disabled: bool,
    on_dismiss: Run,
}

impl Hotspot {
    /// Current window-space bounds after safe-area and keyboard exclusions; refresh each render.
    pub fn usable_bounds(mut self, bounds: gpui::Bounds<gpui::Pixels>) -> Self {
        self.usable_bounds = Some(bounds);
        self
    }

    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        body: impl Into<SharedString>,
        on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            usable_bounds: None,
            id: id.into(),
            title: title.into(),
            body: body.into(),
            disabled: false,
            on_dismiss: Rc::new(on_dismiss),
        }
    }

    /// Keeps the callout visible while preventing open and dismiss actions.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Hotspot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = self.id;
        let disabled = self.disabled;
        let dismiss = self.on_dismiss;
        let (dot, got_it) = ((id.clone(), "dot"), (id.clone(), "got-it"));
        let (title, body) = (self.title, self.body);
        Popover::with_opener(
            id.clone(),
            move |toggle| Dot {
                id: dot.into(),
                disabled,
                toggle,
            },
            move |close: Run, _: &mut Window, cx: &mut App| {
                let theme = cx.theme();
                let prose =
                    |text: SharedString| div().flex().child(div().flex_1().min_w_0().child(text));
                div()
                    .debug_selector(|| "hotspot-tip".into())
                    .w(theme.tooltip_max_width())
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_size(theme.text_size(TextSize::Sm))
                    .child(prose(title).font_weight(FontWeight::SEMIBOLD))
                    .child(prose(body).text_color(theme.colors.fg_muted))
                    .child(
                        div().flex().justify_end().pt_1().child(
                            Button::new(got_it, "Got it")
                                .variant(ButtonVariant::Primary)
                                .size(ControlSize::Sm)
                                .disabled(disabled)
                                .on_click(move |_, window, cx| {
                                    log::info!("hotspot: dismissed");
                                    close(window, cx);
                                    dismiss(window, cx)
                                }),
                        ),
                    )
            },
        )
        .disabled(disabled)
        .when_some(self.usable_bounds, |overlay, bounds| {
            overlay.usable_bounds(bounds)
        })
    }
}
