use super::*;

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f64,
    range: (f64, f64, f64),
    vertical: bool,
    rtl: bool,
    disabled: bool,
    aria_label: Option<SharedString>,
    on_change: Option<OnNumber>,
}

impl Slider {
    pub fn new(id: impl Into<ElementId>, value: f64) -> Self {
        Self {
            id: id.into(),
            value,
            range: (0.0, 100.0, 1.0),
            vertical: false,
            rtl: false,
            disabled: false,
            aria_label: None,
            on_change: None,
        }
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        assert!(min < max, "slider range {min}..{max} is empty");
        self.range.0 = min;
        self.range.1 = max;
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        assert!(step > 0.0, "slider step {step} must be positive");
        self.range.2 = step;
        self
    }

    /// Runs bottom to top; the parent gives it a height.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Reverses horizontal visual and directional input mapping; vertical sliders stay bottom-to-top.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Names the interactive thumb for assistive technology.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn on_change(mut self, handler: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (id, value, on_change) = (self.id.clone(), self.value, self.on_change);
        let commit: Commit = Rc::new(move |_, next, force, window, cx| {
            if !force && next == value {
                return;
            }
            log::debug!("slider {id:?}: {next}");
            if let Some(on_change) = &on_change {
                on_change(next, window, cx);
            }
        });
        Track {
            id: self.id,
            values: vec![value],
            range: self.range,
            vertical: self.vertical,
            rtl: self.rtl,
            disabled: self.disabled,
            aria_label: self.aria_label,
            commit,
        }
        .render(window, cx)
    }
}
