use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::*,
};

use super::{TextInput, input::text_size};
use crate::theme::{ActiveTheme, ControlSize, Radius};

/// A block joined to a field's side: text such as `https://`, or a control.
#[derive(IntoElement)]
pub struct InputAddon {
    body: AnyElement,
    label: Option<SharedString>,
}

impl InputAddon {
    pub fn text(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            body: text.clone().into_any_element(),
            label: Some(text),
        }
    }

    pub fn new(body: impl IntoElement) -> Self {
        Self {
            body: body.into_any_element(),
            label: None,
        }
    }
}

impl RenderOnce for InputAddon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.body
    }
}

/// A field with addons joined before and after it, in one frame.
#[derive(IntoElement)]
pub struct InputGroup {
    state: Entity<TextInput>,
    before: Vec<InputAddon>,
    after: Vec<InputAddon>,
    size: ControlSize,
    rtl: bool,
}

impl InputGroup {
    pub fn new(state: &Entity<TextInput>) -> Self {
        Self {
            state: state.clone(),
            before: Vec::new(),
            after: Vec::new(),
            size: ControlSize::default(),
            rtl: false,
        }
    }

    pub fn before(mut self, addon: InputAddon) -> Self {
        self.before.push(addon);
        self
    }

    pub fn after(mut self, addon: InputAddon) -> Self {
        self.after.push(addon);
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
}

impl RenderOnce for InputGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = self.rtl;
        let input = self.state.read(cx);
        let group_id = self.state.entity_id();
        let least = SharedString::from(input.text());
        let focus = input.focus().clone();
        let focused = focus.is_focused(window);
        let disabled = input.is_disabled();
        let disabled_state = self.state.clone();
        let focus_state = self.state.clone();
        let theme = cx.theme();
        let colors = &theme.colors;
        let pad = theme.control_padding(self.size);
        let wrap =
            f32::from(window.viewport_size().width) < 320.0 || f32::from(window.rem_size()) > 24.0;
        let addon = |addon: InputAddon, before: bool| {
            let label = addon.label;
            let body = addon.body;
            let block = div()
                .flex()
                .flex_none()
                .when(wrap, |block| block.w_full())
                .items_center()
                .h(theme.control_height(self.size))
                .px(pad)
                .bg(colors.sunken)
                .text_color(if disabled {
                    colors.fg_disabled
                } else {
                    colors.fg_muted
                });
            let block = if before {
                if rtl {
                    block.border_l_1()
                } else {
                    block.border_r_1()
                }
            } else {
                if rtl {
                    block.border_r_1()
                } else {
                    block.border_l_1()
                }
            }
            .border_color(colors.border_strong);
            if let Some(label) = &label {
                block
                    .id((
                        ElementId::from("input-addon"),
                        format!("{}:{}:{}", group_id.as_u64(), before, label),
                    ))
                    .role(Role::Label)
                    .aria_label(label.clone())
                    .child(body)
                    .into_any_element()
            } else {
                block.child(body).into_any_element()
            }
        };
        div()
            .debug_selector(|| "group-root".into())
            .flex()
            .when(wrap, |group| group.flex_wrap())
            .when(rtl, |group| group.flex_row_reverse().text_right())
            .items_center()
            .min_h(theme.control_height(self.size).to_pixels(window.rem_size()))
            .map(|group| theme.touch_target(group))
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(if focused {
                colors.focus
            } else {
                colors.border_strong
            })
            .bg(if disabled {
                colors.sunken
            } else {
                colors.surface
            })
            .text_size(theme.text_size(text_size(self.size)))
            .text_color(if disabled {
                colors.fg_disabled
            } else {
                colors.fg
            })
            .capture_any_mouse_down(move |_, window, cx| {
                if disabled_state.read(cx).is_disabled() {
                    window.prevent_default();
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if !focus_state.read(cx).is_disabled() {
                    window.focus(&focus, cx);
                }
            })
            .children(self.before.into_iter().map(|block| addon(block, true)))
            .child(
                div()
                    .flex_1()
                    .flex_basis(theme.control_height(ControlSize::Md) * 3.0)
                    .min_w_0()
                    .max_w_full()
                    .when(wrap, |slot| slot.w_full())
                    .px(pad)
                    .child(
                        div().relative().w_full().child(self.state).child(
                            div()
                                .px(pad)
                                .border_x_1()
                                .min_w_0()
                                .h_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(least),
                        ),
                    ),
            )
            .children(self.after.into_iter().map(|block| addon(block, false)))
    }
}
