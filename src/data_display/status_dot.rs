use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, Styled, Window, div, prelude::*,
};

use super::Tone;
use crate::{
    motion,
    theme::{ActiveTheme, TextSize},
};

/// A semantic status indicator dot with an optional label and live pulse ring.
#[derive(IntoElement)]
pub struct StatusDot {
    id: ElementId,
    tone: Tone,
    label: Option<SharedString>,
    pulse: bool,
}

impl StatusDot {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tone: Tone::Neutral,
            label: None,
            pulse: false,
        }
    }

    pub fn tone(mut self, tone: impl Into<Tone>) -> Self {
        self.tone = tone.into();
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn pulse(mut self, pulse: bool) -> Self {
        self.pulse = pulse;
        self
    }
}

impl RenderOnce for StatusDot {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let dot_color = self.tone.dot(&theme.colors);
        let dot_size = theme.status_dot();
        let animate = self.pulse && !theme.reduced_motion;
        let mark = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(dot_size * 1.6)
            .when(animate, |wrap| {
                wrap.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_full()
                        .bg(dot_color.opacity(0.35))
                        .with_animation(
                            (self.id.clone(), "pulse"),
                            Animation::new(Duration::from_millis(1_400))
                                .repeat()
                                .with_easing(motion::ease_out_cubic),
                            |ring, t| ring.opacity(0.55 * (1.0 - t)),
                        ),
                )
            })
            .child(div().size(dot_size).rounded_full().bg(dot_color));

        let aria = self
            .label
            .clone()
            .unwrap_or_else(|| SharedString::from("Status"));

        div()
            .id(self.id)
            .role(Role::Status)
            .aria_label(aria)
            .flex()
            .flex_none()
            .items_center()
            .gap_1p5()
            .child(mark)
            .when_some(self.label, |row, text| {
                row.child(
                    div()
                        .text_size(theme.text_size(TextSize::Sm))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.colors.fg)
                        .child(text),
                )
            })
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use gpui::{Context, Render, TestAppContext};

    struct Host;

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(
                    StatusDot::new("live-dot")
                        .tone(Tone::Success)
                        .label("Online")
                        .pulse(true),
                )
                .child(StatusDot::new("idle-dot").tone(Tone::Neutral))
        }
    }

    #[gpui::test]
    fn status_dot_renders_labeled_and_unlabeled_variants(cx: &mut TestAppContext) {
        cx.update(|cx| {
            Theme::init(cx);
            Theme::update(cx, |theme| theme.reduced_motion = true);
        });
        let (_, cx) = cx.add_window_view(|_, _| Host);
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
}
