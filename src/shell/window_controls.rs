use super::*;

#[derive(Clone, Copy, Debug)]
enum Control {
    Minimize,
    Maximize,
    Close,
}

pub(in crate::shell) type OnClose = Rc<dyn Fn(&mut Window, &mut App)>;

fn run(control: Control, on_close: Option<&OnClose>, window: &mut Window, cx: &mut App) {
    log::info!("window controls: {control:?}");
    match (control, on_close) {
        (Control::Minimize, _) => window.minimize_window(),
        (Control::Maximize, _) => window.zoom_window(),
        (Control::Close, Some(close)) => close(window, cx),
        (Control::Close, None) => window.remove_window(),
    }
}

/// Minimize, maximize and close, drawn in one system's manner.
#[derive(IntoElement)]
pub struct WindowControls {
    pub(super) id: ElementId,
    pub(super) platform: Option<Platform>,
    pub(super) on_close: Option<OnClose>,
    pub(super) disabled: bool,
    pub(super) can_minimize: bool,
    pub(super) can_maximize: bool,
}

impl WindowControls {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            platform: None,
            on_close: None,
            disabled: false,
            can_minimize: true,
            can_maximize: true,
        }
    }

    /// Draws this platform's buttons instead of the theme's.
    pub fn platform(mut self, platform: Platform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Replaces closing the window, e.g. to confirm first.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Makes every platform-specific window control inert.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn can_minimize(mut self, can_minimize: bool) -> Self {
        self.can_minimize = can_minimize;
        self
    }

    pub fn can_maximize(mut self, can_maximize: bool) -> Self {
        self.can_maximize = can_maximize;
        self
    }
}

impl RenderOnce for WindowControls {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match self.platform.unwrap_or(cx.theme().platform) {
            Platform::Mac => traffic_lights(
                self.id,
                self.on_close,
                self.disabled,
                self.can_minimize,
                self.can_maximize,
                window,
                cx,
            ),
            Platform::Windows => caption_buttons(
                self.id,
                self.on_close,
                self.disabled,
                self.can_minimize,
                self.can_maximize,
                window,
                cx,
            ),
            Platform::Linux => round_buttons(
                self.id,
                self.on_close,
                self.disabled,
                self.can_minimize,
                self.can_maximize,
                window,
                cx,
            ),
        }
    }
}

fn traffic_lights(
    id: ElementId,
    on_close: Option<OnClose>,
    disabled: bool,
    can_minimize: bool,
    can_maximize: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let active = window.is_window_active();
    let lights = [
        (Control::Close, colors.danger, "×"),
        (Control::Minimize, colors.warning, "−"),
        (Control::Maximize, colors.success, "+"),
    ];
    let group = SharedString::from(format!("traffic-{id}"));
    div()
        .id(id)
        .group(group.clone())
        .flex()
        .items_center()
        .gap_2()
        .children(lights.map(|(control, tint, glyph)| {
            let enabled = !disabled
                && match control {
                    Control::Minimize => can_minimize,
                    Control::Maximize => can_maximize,
                    Control::Close => true,
                };
            let on_close = on_close.clone();
            div()
                .id(SharedString::from(format!("{control:?}")))
                .size(theme.traffic_light())
                .map(|light| theme.touch_target(light))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(if active { tint } else { colors.border_strong })
                .border_1()
                .border_color(colors.shadow.opacity(0.12))
                .text_size(theme.text_size(TextSize::Xs))
                .line_height(theme.traffic_light())
                .font_weight(FontWeight::BOLD)
                .debug_selector(move || format!("traffic-{control:?}"))
                .text_color(gpui::transparent_black())
                .group_hover(group.clone(), |style| {
                    style.text_color(colors.shadow.opacity(0.6))
                })
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .when(enabled, |light| {
                    light.on_click(move |_, window, cx| run(control, on_close.as_ref(), window, cx))
                })
                .child(glyph)
        }))
        .into_any_element()
}

fn caption_buttons(
    id: ElementId,
    on_close: Option<OnClose>,
    disabled: bool,
    can_minimize: bool,
    can_maximize: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let maximize = if window.is_maximized() {
        IconName::Copy
    } else {
        IconName::Square
    };
    let buttons = [
        (Control::Minimize, IconName::Minus, WindowControlArea::Min),
        (Control::Maximize, maximize, WindowControlArea::Max),
        (Control::Close, IconName::X, WindowControlArea::Close),
    ];
    let height = theme.caption_button_height(window.rem_size());
    div()
        .id(id)
        .flex()
        .flex_none()
        .children(buttons.map(|(control, icon, area)| {
            let enabled = !disabled
                && match control {
                    Control::Minimize => can_minimize,
                    Control::Maximize => can_maximize,
                    Control::Close => true,
                };
            let on_close = on_close.clone();
            let group = SharedString::from(format!("caption-{control:?}"));
            let (hover, glyph) = match control {
                Control::Close => (colors.danger, colors.on_accent),
                _ => (colors.hover, colors.fg),
            };
            div()
                .id(group.clone())
                .group(group.clone())
                .flex()
                .items_center()
                .justify_center()
                .w(theme.caption_button_width())
                .h(height)
                .map(|button| theme.touch_target(button))
                .debug_selector(move || format!("caption-{control:?}"))
                .when(enabled, |button| button.window_control_area(area))
                .hover(|style| style.bg(hover))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .when(enabled, |button| {
                    button
                        .on_click(move |_, window, cx| run(control, on_close.as_ref(), window, cx))
                })
                .child(
                    Icon::new(icon)
                        .size(IconSize::Sm)
                        .color(colors.fg_muted)
                        .group_hover_color(group, glyph),
                )
        }))
        .into_any_element()
}

fn round_buttons(
    id: ElementId,
    on_close: Option<OnClose>,
    disabled: bool,
    can_minimize: bool,
    can_maximize: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let offered = window.window_controls();
    let buttons = [
        (Control::Minimize, IconName::Minus, offered.minimize),
        (Control::Maximize, IconName::Square, offered.maximize),
        (Control::Close, IconName::X, true),
    ];
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .children(
            buttons
                .into_iter()
                .filter(|(_, _, shown)| *shown)
                .map(|(control, icon, _)| {
                    let enabled = !disabled
                        && match control {
                            Control::Minimize => can_minimize,
                            Control::Maximize => can_maximize,
                            Control::Close => true,
                        };
                    let on_close = on_close.clone();
                    div()
                        .id(SharedString::from(format!("{control:?}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(theme.control_height(ControlSize::Sm))
                        .map(|button| theme.touch_target(button))
                        .rounded_full()
                        .debug_selector(move || format!("round-{control:?}"))
                        .bg(colors.hover)
                        .hover(|style| style.bg(colors.active))
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .when(enabled, |button| {
                            button.on_click(move |_, window, cx| {
                                run(control, on_close.as_ref(), window, cx)
                            })
                        })
                        .child(Icon::new(icon).size(IconSize::Xs).color(colors.fg))
                }),
        )
        .into_any_element()
}

/// Whether the system draws the window controls, and whose manner they take.
pub(in crate::shell) fn controls_style(platform: Option<Platform>, cx: &App) -> (bool, Platform) {
    let system = platform.is_none() && cfg!(target_os = "macos");
    match system {
        true => (true, Platform::Mac),
        false => (false, platform.unwrap_or(cx.theme().platform)),
    }
}
