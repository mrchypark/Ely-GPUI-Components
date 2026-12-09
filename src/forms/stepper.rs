use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Styled, Window,
    div, prelude::FluentBuilder,
};

use super::options::OnNumber;
use crate::{
    buttons::{ButtonVariant, IconButton},
    primitives::IconName,
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
    typography::format::{self, Separators},
};

/// Minus and plus around a number that cannot be typed.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    precision: usize,
    disabled: bool,
    on_change: Option<OnNumber>,
}

impl Stepper {
    pub fn new(id: impl Into<ElementId>, value: f64) -> Self {
        Self {
            id: id.into(),
            value,
            min: f64::MIN,
            max: f64::MAX,
            step: 1.0,
            precision: 0,
            disabled: false,
            on_change: None,
        }
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        assert!(min <= max, "stepper range {min}..{max} is empty");
        self.min = min;
        self.max = max;
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        assert!(step > 0.0, "stepper step {step} must be positive");
        self.step = step;
        self
    }

    /// Decimal places shown.
    pub fn precision(mut self, places: usize) -> Self {
        self.precision = places;
        self
    }

    /// Shown but cannot change its value.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (value, min, max, disabled) = (self.value, self.min, self.max, self.disabled);
        let nudge = |by: f64| {
            let (id, on_change) = (self.id.clone(), self.on_change.clone());
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                let next = (value + by).clamp(min, max);
                log::info!("stepper {id:?}: {next}");
                if let Some(on_change) = &on_change {
                    on_change(next, window, cx);
                }
            }
        };
        div()
            .debug_selector(|| "stepper-root".into())
            .flex()
            .items_center()
            .h(theme.control_height(ControlSize::Md))
            .when(theme.touch_mode, |frame| frame.h_auto())
            .p_0p5()
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(theme.colors.border_strong)
            .bg(theme.colors.surface)
            .child(
                IconButton::new((self.id.clone(), "less"), IconName::Minus)
                    .debug_selector(|| "stepper-less".into())
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .disabled(disabled || value <= min)
                    .on_click(nudge(-self.step)),
            )
            .child(
                div()
                    .min_w(theme.control_height(ControlSize::Md))
                    .text_center()
                    .text_size(theme.text_size(TextSize::Base))
                    .text_color(theme.colors.fg)
                    .child(format::number(value, self.precision, Separators::EN)),
            )
            .child(
                IconButton::new((self.id.clone(), "more"), IconName::Plus)
                    .debug_selector(|| "stepper-more".into())
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .disabled(disabled || value >= max)
                    .on_click(nudge(self.step)),
            )
    }
}
