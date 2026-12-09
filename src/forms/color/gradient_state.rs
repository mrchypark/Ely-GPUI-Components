use super::*;

/// A color at a place along a gradient, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]

pub struct GradientStop {
    pub at: f32,
    pub color: Hsla,
}

/// The color at `t` along stops sorted by place.
#[path = "gradient_stops.rs"]
mod stops;

#[cfg(test)]
pub(crate) use stops::color_at;
pub(crate) use stops::{added, moved, removed};

/// A stop handle being dragged; the grabbed stop is the chosen one.
pub(super) struct Handle {
    pub(super) owner: EntityId,
}

#[derive(Clone)]
pub(super) struct TouchDrag {
    pub(super) x: Pixels,
    pub(super) stops: Vec<GradientStop>,
    pub(super) index: usize,
}

#[derive(Clone)]
pub(super) enum TouchState {
    Pending { start_x: Pixels },
    Drag(TouchDrag),
    Momentum,
}

pub(super) type OnStops = Rc<dyn Fn(&[GradientStop], &mut Window, &mut App)>;
pub(super) type SetStops = Rc<dyn Fn(Vec<GradientStop>, usize, &mut Window, &mut App)>;
type Live = Entity<Seeded<Vec<GradientStop>>>;

/// The stops and the chosen index as they stand when a handler runs.
pub(super) fn now(live: &Live, chosen: &Entity<usize>, cx: &App) -> (Vec<GradientStop>, usize) {
    let stops = live.read(cx).value.clone();
    let at = (*chosen.read(cx)).min(stops.len() - 1);
    (stops, at)
}

pub(super) fn grabbed(
    stops: &[GradientStop],
    bounds: Bounds<Pixels>,
    x: Pixels,
    selected: usize,
    hit: Pixels,
) -> Option<usize> {
    let mut nearest = None;
    for (index, stop) in stops.iter().enumerate() {
        let center = bounds.left() + bounds.size.width * stop.at;
        let distance = (x - center).abs();
        if distance <= hit * 0.5 && nearest.is_none_or(|(best, _)| distance <= best) {
            nearest = Some((distance, index));
        }
    }
    let (distance, topmost) = nearest?;
    let selected_distance = {
        let center = bounds.left() + bounds.size.width * stops[selected].at;
        (x - center).abs()
    };
    Some(if selected_distance == distance {
        selected
    } else {
        topmost
    })
}
