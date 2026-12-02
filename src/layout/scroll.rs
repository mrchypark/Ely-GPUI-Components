use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, Axis, Bounds, Canvas, Div, ElementId, EmptyView, Entity, EntityId,
    FocusHandle, HoverListenerMode, InteractiveElement, IntoElement, ParentElement, Pixels, Point,
    RenderOnce, ScrollHandle, StatefulInteractiveElement, StyleRefinement, Styled, Window, canvas,
    div, point, prelude::*,
};
use smallvec::SmallVec;
use web_time::Instant;

use super::{ScrollShadow, scroll_refresh};
use crate::{motion, theme::ActiveTheme};

const IDLE: Duration = Duration::from_millis(900);

/// Sets `scroll`'s offset along `axis` whole so `item`, as painted, sits inside the box, its start first when it is longer; true when it moved.
pub(crate) fn bring_into_view(scroll: &ScrollHandle, item: Bounds<Pixels>, axis: Axis) -> bool {
    let (frame, offset) = (scroll.bounds(), scroll.offset());
    let delta = super::reveal_offset(item, frame);
    let shift = match axis {
        Axis::Horizontal => delta.x,
        Axis::Vertical => delta.y,
    };
    if shift != Pixels::ZERO {
        scroll.set_offset(match axis {
            Axis::Horizontal => point(offset.x + shift, offset.y),
            Axis::Vertical => point(offset.x, offset.y + shift),
        });
    }
    shift != Pixels::ZERO
}

/// A canvas over a Tab stop in a scroll box: when the stop takes focus, it brings its painted box into view along `axis`, once per focus. A new `id` reveals again.
pub(crate) fn reveal_when_focused(
    id: impl Into<ElementId>,
    scroll: &ScrollHandle,
    focus: &FocusHandle,
    axis: Axis,
    window: &mut Window,
    cx: &mut App,
) -> Canvas<()> {
    focus_revealer(id, scroll, focus, axis, None, window, cx)
}

/// Re-reveal on bounds changes; resize or pad the viewport to add scroll reach.
pub fn reveal_when_focused_in_bounds(
    id: impl Into<ElementId>,
    scroll: &ScrollHandle,
    focus: &FocusHandle,
    axis: Axis,
    visible: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Canvas<()> {
    focus_revealer(id, scroll, focus, axis, Some(visible), window, cx)
}

fn focus_revealer(
    id: impl Into<ElementId>,
    scroll: &ScrollHandle,
    focus: &FocusHandle,
    axis: Axis,
    visible: Option<Bounds<Pixels>>,
    window: &mut Window,
    cx: &mut App,
) -> Canvas<()> {
    let shown = window.use_keyed_state(id, cx, |_, _| None);
    let (scroll, focus) = (scroll.clone(), focus.clone());
    canvas(
        move |bounds, window, cx| {
            let frame = scroll.bounds();
            let current = (visible, frame, scroll.max_offset());
            let focused = focus.is_focused(window);
            if focused
                && frame.size.width > Pixels::ZERO
                && frame.size.height > Pixels::ZERO
                && *shown.read(cx) != Some(current)
            {
                shown.update(cx, |shown, _| *shown = Some(current));
                let moved = if let Some(mut visible) = visible {
                    match axis {
                        Axis::Horizontal => {
                            visible.origin.y = frame.origin.y;
                            visible.size.height = frame.size.height;
                        }
                        Axis::Vertical => {
                            visible.origin.x = frame.origin.x;
                            visible.size.width = frame.size.width;
                        }
                    }
                    let mut field = bounds;
                    match axis {
                        Axis::Horizontal => {
                            field.origin.y = frame.origin.y;
                            field.size.height = frame.size.height;
                        }
                        Axis::Vertical => {
                            field.origin.x = frame.origin.x;
                            field.size.width = frame.size.width;
                        }
                    }
                    super::reveal_in_bounds(&scroll, field, visible)
                } else {
                    bring_into_view(&scroll, bounds, axis)
                };
                if moved {
                    log::info!("scroll: a focused stop came into view");
                    window.request_animation_frame();
                }
            } else if !focused && shown.read(cx).is_some() {
                shown.update(cx, |shown, _| *shown = None);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Keeps a scroll box's wheel to its own axes; gpui turns a wheel along the other axis onto a box that scrolls one way, while the page scrolls too.
pub fn on_axis<E: Styled>(mut element: E) -> E {
    element.style().restrict_scroll_to_axis = Some(true);
    element
}

struct Activity {
    handle: ScrollHandle,
    last: Point<Pixels>,
    active_at: Option<Instant>,
    hovered: bool,
}

/// Visibility 0..=1: full while active, fading after `IDLE`.
fn presence(activity: &Activity, fade: Duration) -> f32 {
    if activity.hovered {
        return 1.0;
    }
    let Some(at) = activity.active_at else {
        return 0.0;
    };
    let quiet = at.elapsed().saturating_sub(IDLE);
    1.0 - (quiet.as_secs_f32() / fade.as_secs_f32()).min(1.0)
}

/// Thumb start at press, and the pointer's first position.
struct ThumbDrag {
    owner: EntityId,
    start: Pixels,
    anchor: Rc<Cell<Option<Pixels>>>,
}

/// Overlay thumb for a `ScrollHandle`; drag it to scroll.
#[derive(IntoElement)]
pub struct Scrollbar {
    id: ElementId,
    handle: ScrollHandle,
    axis: Axis,
    presence: f32,
}

impl Scrollbar {
    pub fn new(id: impl Into<ElementId>, handle: &ScrollHandle, axis: Axis) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            axis,
            presence: 1.0,
        }
    }

    /// Fades the thumb; 0 hides it.
    pub fn presence(mut self, presence: f32) -> Self {
        self.presence = presence.clamp(0.0, 1.0);
        self
    }
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let owner = window
            .use_keyed_state(self.id.clone(), cx, |_, _| ())
            .entity_id();
        let theme = cx.theme();
        let rem = window.rem_size();
        let thickness = theme.scrollbar_thickness().to_pixels(rem);
        let track_width = theme.scrollbar_track().to_pixels(rem);
        let min_thumb = theme.scrollbar_min_thumb().to_pixels(rem);
        let (view, max, offset) = (
            self.handle.bounds().size,
            self.handle.max_offset(),
            self.handle.offset(),
        );
        let (span, reach, scrolled) = match self.axis {
            Axis::Vertical => (view.height, max.y, -offset.y),
            Axis::Horizontal => (view.width, max.x, -offset.x),
        };
        let length = (span * (span / (span + reach))).max(min_thumb).min(span);
        let travel = span - length;
        // A finger has no hover to hold the scrollbar out, so it stays.
        let presence = if theme.touch_mode { 1.0 } else { self.presence };
        if reach <= Pixels::ZERO || travel <= Pixels::ZERO || presence <= 0.0 {
            return div().into_any_element();
        }
        let start = travel * (scrolled / reach).clamp(0.0, 1.0);
        let axis = self.axis;
        let handle = self.handle.clone();
        let (idle, busy) = (theme.colors.fg.opacity(0.22), theme.colors.fg.opacity(0.42));
        // Keep the thumb lit and its grab target finger-sized on touch.
        let grab = if theme.touch_mode {
            theme.touch_minimum(Pixels::ZERO)
        } else {
            thickness
        };
        // Keep the thin bar in place while the touch target reaches the edge.
        let bar_inset = if theme.touch_mode {
            thickness
        } else {
            Pixels::ZERO
        };
        // The bar keeps its own width; only the grab target around it grows.
        let (bar_selector, grab_selector) = match axis {
            Axis::Vertical => ("scrollbar-bar", "scrollbar-thumb"),
            Axis::Horizontal => ("scrollbar-bar-x", "scrollbar-thumb-x"),
        };
        let bar = div()
            .debug_selector(|| bar_selector.into())
            .id("thumb-bar")
            .absolute()
            .rounded_full()
            .bg(if theme.touch_mode { busy } else { idle })
            .when(!theme.touch_mode, |bar| bar.hover(|style| style.bg(busy)))
            // A press lights the thumb on touch, where no hover ever comes.
            .active(|style| style.bg(busy));
        let thumb = div()
            .id("thumb")
            .absolute()
            .debug_selector(|| grab_selector.into())
            .on_drag(
                ThumbDrag {
                    owner,
                    start,
                    anchor: Rc::new(Cell::new(None)),
                },
                |_, _, _, cx| cx.new(|_| EmptyView),
            )
            .map(|thumb| match axis {
                // Extend the touch target to the edge without shifting the bar.
                Axis::Vertical if theme.touch_mode => thumb.top(start).right_0().w(grab).h(length),
                Axis::Horizontal if theme.touch_mode => {
                    thumb.left(start).bottom_0().h(grab).w(length)
                }
                Axis::Vertical => thumb.top(start).left_0().w(grab).h(length),
                Axis::Horizontal => thumb.left(start).top_0().h(grab).w(length),
            })
            .child(bar.map(|bar| match axis {
                Axis::Vertical => bar.right(bar_inset).w(thickness).h_full(),
                Axis::Horizontal => bar.bottom(bar_inset).h(thickness).w_full(),
            }));
        let track = div().id(self.id).absolute().opacity(presence).on_drag_move(
            move |event: &gpui::DragMoveEvent<ThumbDrag>, window, cx| {
                let drag = event.drag(cx);
                if drag.owner != owner {
                    return;
                }
                let local = event.event.position - event.bounds.origin;
                let along = match axis {
                    Axis::Vertical => local.y,
                    Axis::Horizontal => local.x,
                };
                let anchor = match drag.anchor.get() {
                    Some(anchor) => anchor,
                    None => {
                        drag.anchor.set(Some(along));
                        along
                    }
                };
                let ratio = ((drag.start + along - anchor) / travel).clamp(0.0, 1.0);
                let target = -(reach * ratio);
                let current = handle.offset();
                handle.set_offset(match axis {
                    Axis::Vertical => point(current.x, target),
                    Axis::Horizontal => point(target, current.y),
                });
                window.refresh();
            },
        );
        match axis {
            Axis::Vertical => track
                .top_0()
                .bottom_0()
                .right_0()
                .w(track_width)
                .pl((track_width - thickness) * 0.5),
            Axis::Horizontal => track
                .left_0()
                .right_0()
                .bottom_0()
                .h(track_width)
                .pt((track_width - thickness) * 0.5),
        }
        .child(thumb)
        .into_any_element()
    }
}

/// Scroll region with overlay scrollbars that show while in use.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    base: Div,
    shadows: bool,
    vertical: bool,
    handle: Option<ScrollHandle>,
    body: SmallVec<[AnyElement; 2]>,
    refreshing: bool,
    on_refresh: Option<scroll_refresh::OnRefresh>,
}

impl ScrollArea {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            base: div(),
            shadows: false,
            vertical: false,
            handle: None,
            body: SmallVec::new(),
            refreshing: false,
            on_refresh: None,
        }
    }

    /// Scrolls through the owner's handle, so the owner can move it.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Soft edges where content continues.
    pub fn shadows(mut self) -> Self {
        self.shadows = true;
        self
    }

    /// Scrolls down only; content keeps the area's width.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Shows the pull-to-refresh busy indicator while a refresh is in flight.
    pub fn refreshing(mut self, refreshing: bool) -> Self {
        self.refreshing = refreshing;
        self
    }

    /// Called when the user pulls down past the top edge to refresh.
    pub fn on_refresh(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_refresh = Some(Rc::new(handler));
        self
    }
}

impl Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

fn track_activity(
    state: &Entity<Activity>,
    handle: &ScrollHandle,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let offset = handle.offset();
    if state.read(cx).last != offset {
        state.update(cx, |activity, _| {
            activity.last = offset;
            activity.active_at = Some(Instant::now());
        });
    }
    let fade = motion::duration(motion::SLOW, cx);
    let presence = presence(state.read(cx), fade);
    if presence > 0.0 && !state.read(cx).hovered {
        window.request_animation_frame();
    }
    presence
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Activity {
            handle: ScrollHandle::new(),
            last: Point::default(),
            active_at: None,
            hovered: false,
        });
        let pull_state = window.use_keyed_state((self.id.clone(), "pull-refresh"), cx, |_, _| {
            scroll_refresh::PullState::default()
        });
        // The bars' strips stay clear, scrolling or not.
        let gutter = cx.theme().scrollbar_track().to_pixels(window.rem_size());
        let handle = match self.handle {
            Some(handle) => handle,
            None => state.read(cx).handle.clone(),
        };
        let presence = track_activity(&state, &handle, window, cx);
        let refreshing = self.refreshing;
        let on_refresh = self.on_refresh;
        let banner = scroll_refresh::refresh_banner(
            self.id.clone(),
            refreshing,
            pull_state.read(cx).pull,
            window,
            cx,
        );
        self.base
            .id(self.id)
            .relative()
            .overflow_hidden()
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(move |hovered, _, cx| {
                state.update(cx, |activity, cx| {
                    activity.hovered = *hovered;
                    cx.notify();
                })
            })
            .when_some(on_refresh.clone(), |area, on_refresh| {
                scroll_refresh::attach_pointer_pull(
                    area,
                    pull_state.clone(),
                    handle.clone(),
                    refreshing,
                    on_refresh,
                )
            })
            .child(
                div()
                    .id("scroll-body")
                    .size_full()
                    .pr(gutter)
                    .when(self.vertical, |body| {
                        body.overflow_y_scroll().overflow_x_hidden()
                    })
                    .when(!self.vertical, |body| body.overflow_scroll().pb(gutter))
                    .track_scroll(&handle)
                    .on_scroll({
                        let handle = handle.clone();
                        move |event, window, cx| {
                            let delta = event.delta.pixel_delta(window.line_height());
                            if let Some(on_refresh) = &on_refresh {
                                scroll_refresh::on_scroll_pull(
                                    &pull_state,
                                    &handle,
                                    delta.y,
                                    refreshing,
                                    on_refresh,
                                    window,
                                    cx,
                                );
                            }
                            let reach = handle.max_offset();
                            let vertical = delta.y != Pixels::ZERO && reach.y > Pixels::ZERO;
                            if vertical || (delta.x != Pixels::ZERO && reach.x > Pixels::ZERO) {
                                cx.stop_propagation();
                            }
                        }
                    })
                    .children(banner)
                    .map(|body| match self.vertical {
                        // Children fill and never widen, so rows wrap.
                        true => body.flex().flex_col().children(
                            self.body
                                .into_iter()
                                .map(|child| div().w_full().min_w_0().child(child)),
                        ),
                        false => body.children(self.body),
                    }),
            )
            .when(self.shadows, |area| area.child(ScrollShadow::new(&handle)))
            .child(Scrollbar::new("scrollbar-y", &handle, Axis::Vertical).presence(presence))
            .when(!self.vertical, |area| {
                area.child(
                    Scrollbar::new("scrollbar-x", &handle, Axis::Horizontal).presence(presence),
                )
            })
    }
}
