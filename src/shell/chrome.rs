use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
    WindowControlArea, div, prelude::*,
};
use smallvec::SmallVec;

use crate::{
    primitives::{Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize, Platform, TextSize},
    typography::Ellipsis,
};

/// Drags the window, and zooms it on double-click.
pub fn drag_region(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let id = id.into();
    let pressed = window.use_keyed_state(id.clone(), cx, |_, _| false);
    let (down, moved, up, out) = (pressed.clone(), pressed.clone(), pressed.clone(), pressed);
    div()
        .id(id)
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            down.update(cx, |pressed, _| *pressed = true)
        })
        .on_mouse_move(move |_, window, cx| {
            if *moved.read(cx) {
                moved.update(cx, |pressed, _| *pressed = false);
                window.start_window_move();
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            up.update(cx, |pressed, _| *pressed = false)
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            out.update(cx, |pressed, _| *pressed = false)
        })
        .on_click(|event, window, _| {
            if !event.standard_click() || event.click_count() != 2 {
                return;
            }
            if cfg!(target_os = "macos") {
                window.titlebar_double_click();
            } else if cfg!(target_os = "linux") {
                window.zoom_window();
            }
        })
}

#[path = "window_controls.rs"]
mod window_controls;
pub use window_controls::WindowControls;
pub(super) use window_controls::{OnClose, controls_style};

/// The live close handler, read by the window's close request.
struct CloseRoute {
    handler: Option<OnClose>,
    registered: bool,
}

/// Sends system closes to `handler` while the bar lives and holds one.
pub(super) fn route_close(
    id: &ElementId,
    handler: Option<OnClose>,
    window: &mut Window,
    cx: &mut App,
) {
    let route = window.use_keyed_state(id.clone(), cx, |_, _| CloseRoute {
        handler: None,
        registered: false,
    });
    let register = handler.is_some() && !route.read(cx).registered;
    route.update(cx, |route, _| {
        route.handler = handler;
        route.registered |= register;
    });
    if register {
        let live = route.downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let handler = live
                .upgrade()
                .and_then(|route| route.read(cx).handler.clone());
            let Some(close) = handler else {
                return true;
            };
            log::info!("title bar: system close routed to on_close");
            close(window, cx);
            false
        });
    }
}

/// Window title bar. Its empty space drags the window.
#[derive(IntoElement)]
pub struct TitleBar {
    id: ElementId,
    title: Option<SharedString>,
    platform: Option<Platform>,
    on_close: Option<OnClose>,
    leading: SmallVec<[AnyElement; 2]>,
    actions: SmallVec<[AnyElement; 2]>,
}

impl TitleBar {
    /// On macOS the system draws the traffic lights; the bar leaves them room.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: None,
            platform: None,
            on_close: None,
            leading: SmallVec::new(),
            actions: SmallVec::new(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Draws this platform's controls instead of the system's.
    pub fn platform(mut self, platform: Platform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Runs instead of closing; without a forced platform, system closes run it too.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Right-aligned content before the window controls.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.leading.extend(elements);
    }
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.platform.is_none() {
            route_close(&self.id, self.on_close.clone(), window, cx);
        }
        if cx.theme().touch_mode {
            let theme = cx.theme();
            return div()
                .id(self.id)
                .debug_selector(|| "titlebar-touch".into())
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap_2()
                .px_3()
                .min_h(theme.touch_minimum(theme.titlebar_height().to_pixels(window.rem_size())))
                .bg(theme.colors.bg)
                .border_b_1()
                .border_color(theme.colors.border)
                .children(self.leading)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(theme.text_size(TextSize::Sm))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.colors.fg_muted)
                        .debug_selector(|| "titlebar-title".into())
                        .children(self.title.map(Ellipsis::new)),
                )
                .children(self.actions);
        }
        let bar = drag_region(self.id, window, cx);
        let (system, style) = controls_style(self.platform, cx);
        let theme = cx.theme();
        let mut trailing = (!system).then_some(WindowControls {
            id: "window-controls".into(),
            platform: Some(style),
            on_close: self.on_close,
            disabled: false,
            can_minimize: true,
            can_maximize: true,
        });
        let leading = if style == Platform::Mac {
            trailing.take()
        } else {
            None
        };
        let title = self.title.map(|title| {
            div()
                .min_w_0()
                .text_size(theme.text_size(TextSize::Sm))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.colors.fg_muted)
                .debug_selector(|| "titlebar-title".into())
                .child(Ellipsis::new(title))
        });
        let centered = style != Platform::Windows;
        let inset = theme.traffic_light_inset();
        let fullscreen = window.is_fullscreen();
        let bar = bar
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(theme.titlebar_height())
            .bg(theme.colors.bg)
            .border_b_1()
            .border_color(theme.colors.border);
        let bar = bar.when(!centered, |bar| bar.pl_3());
        let start = div().flex().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(centered, |start| match system && !fullscreen {
                    true => start.pl(inset),
                    false => start.pl_3(),
                })
                .children(leading)
                .children(self.leading),
        );
        let end = div().flex().justify_end().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(centered, |end| end.pr_2())
                .children(self.actions)
                .children(trailing.map(|controls| {
                    div()
                        .flex_none()
                        .debug_selector(|| "titlebar-controls".into())
                        .child(controls)
                })),
        );
        let middle = match title {
            Some(title) if centered => title,
            Some(title) => title.flex_1(),
            None => div().flex_1(),
        };
        match centered {
            true => bar.child(start.flex_1()).child(middle).child(end.flex_1()),
            false => bar
                .child(start.flex_none())
                .child(middle)
                .child(end.flex_none()),
        }
    }
}
