use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, DragMoveEvent, ElementId, EmptyView, Entity,
    EntityId, HitboxBehavior, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Point, RenderOnce, StatefulInteractiveElement, Styled, Subscription, TouchDragEvent,
    TouchPhase, Window, black, canvas, div, linear_color_stop, linear_gradient, prelude::*,
    relative, white,
};

use super::{
    super::{InputEvent, TextInput},
    ColorSwatch, EyeDropper, Hsva,
    fields::{Commit, Format, SetFormat, format_select, typed_fields},
    hex, parse_hex,
    swatch::checker,
};
use crate::theme::{ActiveTheme, ControlSize, Elevation, Radius};

type OnColor = Rc<dyn Fn(Hsla, &mut Window, &mut App)>;

/// Which part of the picker a drag or click moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Area {
    Plane,
    Hue,
    Alpha,
}

/// `color` after pointing at `at` inside an area's `bounds`.
pub(crate) fn pointed(color: Hsva, area: Area, bounds: Bounds<Pixels>, at: Point<Pixels>) -> Hsva {
    let x = ((at.x - bounds.left()) / bounds.size.width).clamp(0.0, 1.0);
    let y = ((at.y - bounds.top()) / bounds.size.height).clamp(0.0, 1.0);
    match area {
        Area::Plane => Hsva {
            s: x,
            v: 1.0 - y,
            ..color
        },
        Area::Hue => Hsva {
            h: x * 360.0,
            ..color
        },
        Area::Alpha => Hsva { a: x, ..color },
    }
}

#[path = "picker_state.rs"]
mod state;
use state::{Grip, Picking, picking};

/// A color by saturation and value, hue and alpha, or typed as hex.
#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    value: Hsla,
    alpha: bool,
    on_change: Option<OnColor>,
    disabled: bool,
}

impl ColorPicker {
    pub fn new(id: impl Into<ElementId>, value: impl Into<Hsla>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            alpha: true,
            on_change: None,
            disabled: false,
        }
    }

    /// Hides the alpha rail; colors stay opaque.
    pub fn opaque(mut self) -> Self {
        self.alpha = false;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(Hsla, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// An area that follows drags and jumps on press, recording where it sits.
fn area(
    id: ElementId,
    which: Area,
    state: &Entity<Picking>,
    owner: EntityId,
    touch_mode: bool,
    disabled: bool,
) -> gpui::Stateful<gpui::Div> {
    let (moved, pressed, measured, touch) =
        (state.clone(), state.clone(), state.clone(), state.clone());
    let selector = match which {
        Area::Plane => "color-picker-plane",
        Area::Hue => "color-picker-hue",
        Area::Alpha => "color-picker-alpha",
    };
    div()
        .id(id)
        .debug_selector(move || selector.into())
        .relative()
        .w_full()
        .when(!disabled, |area| area.cursor_crosshair())
        .when(!disabled, |area| {
            area.on_drag(Grip { owner, area: which }, |_, _, _, cx| {
                cx.new(|_| EmptyView)
            })
        })
        .when(!disabled, |area| {
            area.on_drag_move(move |event: &DragMoveEvent<Grip>, window, cx| {
                let grip = event.drag(cx);
                if grip.owner != owner || grip.area != which {
                    return;
                }
                let (bounds, at) = (event.bounds, event.event.position);
                moved.update(cx, |picking, cx| {
                    let next = pointed(picking.color, which, bounds, at);
                    picking.commit(next, window, cx);
                });
            })
        })
        .when(!disabled, |area| {
            area.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let at = event.position;
                pressed.update(cx, |picking, cx| {
                    let next = pointed(picking.color, which, picking.areas[which as usize], at);
                    picking.commit(next, window, cx);
                });
            })
        })
        .when(touch_mode && !disabled, |area| {
            area.child(
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |_, hitbox, window, _| {
                        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            if event.phase == TouchPhase::Started {
                                if window.default_prevented()
                                    || touch.read(cx).touch.is_some()
                                    || !hitbox.is_hovered_at(event.start_position, window)
                                {
                                    return;
                                }
                                touch.update(cx, |picking, _| {
                                    picking.touch = Some((which, event.start_position))
                                });
                                window.prevent_default();
                            }
                            if touch.read(cx).touch != Some((which, event.start_position)) {
                                return;
                            }
                            cx.stop_propagation();
                            if event.phase == TouchPhase::Cancelled {
                                touch.update(cx, |picking, _| picking.touch = None);
                                return;
                            }
                            touch.update(cx, |picking, cx| {
                                let next = pointed(
                                    picking.color,
                                    which,
                                    picking.areas[which as usize],
                                    event.position,
                                );
                                if next != picking.color {
                                    picking.commit(next, window, cx);
                                }
                                if event.phase == TouchPhase::Ended {
                                    picking.touch = None;
                                }
                            });
                        });
                    },
                )
                .absolute()
                .inset_0(),
            )
        })
        .child(
            canvas(
                move |bounds, _, cx| {
                    if measured.read(cx).areas[which as usize] != bounds {
                        measured.update(cx, |picking, _| picking.areas[which as usize] = bounds);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
}

impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = picking(&self.id, self.value, window, cx);
        let disabled = self.disabled;
        let value = if self.alpha {
            self.value
        } else {
            self.value.alpha(1.0)
        };
        state.update(cx, |picking, _| {
            picking.on_change = self.on_change.clone();
            picking.opaque = !self.alpha;
            if picking.committed != value {
                picking.color = Hsva::from_rgba(value.to_rgb(), 0.0);
                picking.committed = value;
            }
        });
        let (color, field, format, baseline) = {
            let picking = state.read(cx);
            (
                picking.color,
                picking.field.clone(),
                picking.format,
                picking.field_baseline.clone(),
            )
        };
        field.update(cx, |field, cx| {
            if field.is_disabled() != disabled {
                field.set_disabled(disabled, cx);
            }
        });
        let shown = hex(color.to_rgba());
        let input = field.read(cx);
        if !input.focus().is_focused(window) && input.text() == baseline && input.text() != shown {
            state.update(cx, |picking, _| picking.field_baseline = shown.clone());
            field.update(cx, |field, cx| field.set_text(shown, cx));
        }
        let owner = window
            .use_keyed_state((self.id.clone(), "grip"), cx, |_, _| ())
            .entity_id();
        let theme = cx.theme();
        let (knob, rail, radius) = (
            theme.slider_thumb(),
            theme.slider_thumb() * 0.75,
            theme.radius(Radius::Md),
        );
        let current: Hsla = color.to_rgba().into();
        let solid = current.alpha(1.0);
        let hue_at = |degrees: f32| -> Hsla {
            Hsva {
                h: degrees,
                s: 1.0,
                v: 1.0,
                a: 1.0,
            }
            .to_rgba()
            .into()
        };
        let thumb = |fill: Hsla, x: f32| {
            div()
                .absolute()
                .size(knob)
                .left(relative(x))
                .ml(knob * -0.5)
                .rounded_full()
                .border_2()
                .border_color(theme.colors.on_media)
                .bg(fill)
                .shadow(theme.elevation(Elevation::Raised))
        };
        let plane = area(
            (self.id.clone(), "plane").into(),
            Area::Plane,
            &state,
            owner,
            theme.touch_mode,
            disabled,
        )
        .h(theme.color_plane())
        .rounded(radius)
        .bg(hue_at(color.h))
        .child(
            div()
                .absolute()
                .size_full()
                .rounded(radius)
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(white(), 0.0),
                    linear_color_stop(white().alpha(0.0), 1.0),
                )),
        )
        .child(
            div()
                .absolute()
                .size_full()
                .rounded(radius)
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(black().alpha(0.0), 0.0),
                    linear_color_stop(black(), 1.0),
                )),
        )
        .child(
            thumb(solid, color.s)
                .debug_selector(|| "color-picker-plane-thumb".to_string())
                .top(relative(1.0 - color.v))
                .mt(knob * -0.5),
        );
        let bands = (0..6).map(|band| {
            div()
                .flex_1()
                .h(rail)
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(hue_at(band as f32 * 60.0), 0.0),
                    linear_color_stop(hue_at((band + 1) as f32 * 60.0), 1.0),
                ))
                .when(band == 0, |first| first.rounded_l(theme.radius(Radius::Sm)))
                .when(band == 5, |last| last.rounded_r(theme.radius(Radius::Sm)))
        });
        let hit = theme.touch_minimum(rail.to_pixels(window.rem_size()));
        let hue = area(
            (self.id.clone(), "hue").into(),
            Area::Hue,
            &state,
            owner,
            theme.touch_mode,
            disabled,
        )
        .h(hit)
        .flex()
        .items_center()
        .children(bands)
        .child(
            thumb(hue_at(color.h), color.h / 360.0)
                .debug_selector(|| "color-picker-hue-thumb".to_string())
                .top(relative(0.5))
                .mt(knob * -0.5),
        );
        let alpha = self.alpha.then(|| {
            area(
                (self.id.clone(), "alpha").into(),
                Area::Alpha,
                &state,
                owner,
                theme.touch_mode,
                disabled,
            )
            .h(hit)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(relative(0.5))
                    .mt(rail * -0.5)
                    .h(rail)
                    .child(checker(theme.radius(Radius::Sm), cx))
                    .child(
                        div()
                            .absolute()
                            .size_full()
                            .rounded(theme.radius(Radius::Sm))
                            .bg(linear_gradient(
                                90.0,
                                linear_color_stop(solid.alpha(0.0), 0.0),
                                linear_color_stop(solid, 1.0),
                            )),
                    ),
            )
            .child(thumb(current, color.a).top(relative(0.5)).mt(knob * -0.5))
        });
        let dropped = state.clone();
        let (typed, formatted) = (state.clone(), state.clone());
        let commit: Commit = Rc::new(move |color, window, cx| {
            typed.update(cx, |picking, cx| picking.commit(color, window, cx))
        });
        let set_format: SetFormat = Rc::new(move |format, _, cx| {
            formatted.update(cx, |picking, cx| {
                picking.format = format;
                cx.notify();
            })
        });
        let row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "color-picker-preview".to_string())
                    .child(
                        ColorSwatch::new((self.id.clone(), "preview"), current)
                            .size(ControlSize::Md),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .child(format_select(&self.id, format, set_format, disabled)),
            )
            .child(
                EyeDropper::new((self.id.clone(), "dropper"))
                    .disabled(disabled)
                    .on_pick(move |picked, window, cx| {
                        dropped.update(cx, |picking, cx| {
                            let color = Hsva::from_rgba(picked.to_rgb(), picking.color.h);
                            picking.commit(color, window, cx);
                        })
                    }),
            );
        let fields = typed_fields(&self.id, format, color, &field, commit, disabled, cx);
        let rails: Vec<AnyElement> = [
            Some(hue.into_any_element()),
            alpha.map(IntoElement::into_any_element),
        ]
        .into_iter()
        .flatten()
        .collect();
        div()
            .id(self.id)
            .debug_selector(|| "color-picker-root".to_string())
            .flex()
            .flex_col()
            .gap_3()
            .px(knob * 0.5)
            .pt(knob * 0.5)
            .when(disabled, |picker| picker.opacity(0.65))
            .child(plane)
            .children(rails)
            .child(row)
            .child(fields)
    }
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
