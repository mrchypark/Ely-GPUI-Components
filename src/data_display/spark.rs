use gpui::{
    App, Bounds, ContentMask, Div, Hsla, IntoElement, ParentElement, PathBuilder, Pixels,
    Refineable, RenderOnce, StyleRefinement, Styled, Window, canvas, div, fill, point, rems, size,
};

use crate::theme::ActiveTheme;

/// How a sparkline draws its series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spark {
    Line,
    Area,
    Bars,
}

const SVG_WIDTH: f32 = 80.0;
const SVG_HEIGHT: f32 = 20.0;

#[derive(Clone, Debug, PartialEq)]
enum Geometry {
    Series,
    Coordinates(Vec<(f32, f32)>),
}

fn clip_segment(
    (mut x0, mut y0): (f64, f64),
    (mut x1, mut y1): (f64, f64),
) -> Option<((f32, f32), (f32, f32))> {
    const LEFT: u8 = 1;
    const RIGHT: u8 = 2;
    const TOP: u8 = 4;
    const BOTTOM: u8 = 8;
    let outcode = |x: f64, y: f64| {
        (if x < 0.0 {
            LEFT
        } else if x > f64::from(SVG_WIDTH) {
            RIGHT
        } else {
            0
        }) | (if y < 0.0 {
            TOP
        } else if y > f64::from(SVG_HEIGHT) {
            BOTTOM
        } else {
            0
        })
    };
    loop {
        let (first, second) = (outcode(x0, y0), outcode(x1, y1));
        if first | second == 0 {
            return Some(((x0 as f32, y0 as f32), (x1 as f32, y1 as f32)));
        }
        if first & second != 0 {
            return None;
        }
        let outside = if first != 0 { first } else { second };
        let (x, y) = if outside & TOP != 0 {
            let span = y1 - y0;
            (span != 0.0).then(|| (x0 + (x1 - x0) * -y0 / span, 0.0))?
        } else if outside & BOTTOM != 0 {
            let span = y1 - y0;
            (span != 0.0).then(|| {
                (
                    x0 + (x1 - x0) * (f64::from(SVG_HEIGHT) - y0) / span,
                    f64::from(SVG_HEIGHT),
                )
            })?
        } else if outside & RIGHT != 0 {
            let span = x1 - x0;
            (span != 0.0).then(|| {
                (
                    f64::from(SVG_WIDTH),
                    y0 + (y1 - y0) * (f64::from(SVG_WIDTH) - x0) / span,
                )
            })?
        } else {
            let span = x1 - x0;
            (span != 0.0).then(|| (0.0, y0 + (y1 - y0) * -x0 / span))?
        };
        if outside == first {
            (x0, y0) = (x, y);
        } else {
            (x1, y1) = (x, y);
        }
    }
}

fn clipped_segments(points: &[(f32, f32)]) -> Vec<((f32, f32), (f32, f32))> {
    let mut previous = None;
    let mut segments = Vec::new();
    for &(x, y) in points {
        let current = (x.is_finite() && y.is_finite()).then_some((f64::from(x), f64::from(y)));
        if let (Some(previous), Some(current)) = (previous, current) {
            segments.extend(clip_segment(previous, current));
        }
        previous = current;
    }
    segments
}

/// Each value's height as a share of the series' own range; a flat series sits in the middle.
fn shares(values: &[f32]) -> Vec<f32> {
    let (low, high) = values.iter().fold((f32::MAX, f32::MIN), |(low, high), v| {
        (low.min(*v), high.max(*v))
    });
    let span = high - low;
    values
        .iter()
        .map(|value| {
            if span > 0.0 {
                (value - low) / span
            } else {
                0.5
            }
        })
        .collect()
}

/// A word-sized chart of a series, scaled to its own range: a line, a filled area, or bars.
#[derive(IntoElement)]
pub struct Sparkline {
    base: Div,
    values: Vec<f32>,
    spark: Spark,
    geometry: Geometry,
    color: Option<Hsla>,
}

impl Sparkline {
    pub fn new(values: impl IntoIterator<Item = f32>) -> Self {
        let values: Vec<f32> = values.into_iter().collect();
        assert!(
            values.iter().all(|value| value.is_finite()),
            "a sparkline needs finite values"
        );
        Self {
            base: div(),
            values,
            spark: Spark::Line,
            geometry: Geometry::Series,
            color: None,
        }
    }

    /// A caller-owned SVG polyline in its native 80 by 20 view box.
    pub(crate) fn coordinates(points: Vec<(f32, f32)>) -> Self {
        Self {
            base: div(),
            values: Vec::new(),
            spark: Spark::Line,
            geometry: Geometry::Coordinates(points),
            color: None,
        }
    }

    /// The line with the area under it lightly filled.
    pub fn area(mut self) -> Self {
        self.spark = Spark::Area;
        self
    }

    pub fn bars(mut self) -> Self {
        self.spark = Spark::Bars;
        self
    }

    /// Its ink; the foreground unless set.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl Styled for Sparkline {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for Sparkline {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = self
            .color
            .unwrap_or(if matches!(&self.geometry, Geometry::Coordinates(_)) {
                theme.colors.accent
            } else {
                theme.colors.fg_muted
            });
        if let Geometry::Coordinates(points) = self.geometry {
            let segments = clipped_segments(&points);
            let mut frame = div()
                .flex_none()
                .w(rems(4.0))
                .h(rems(1.0))
                .overflow_hidden();
            frame.style().refine(self.base.style());
            return frame.child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window, _| {
                        let mut line = PathBuilder::stroke(bounds.size.height * (2.0 / SVG_HEIGHT));
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            for &((x0, y0), (x1, y1)) in &segments {
                                let at = |x, y| {
                                    point(
                                        bounds.left() + bounds.size.width * (x / SVG_WIDTH),
                                        bounds.top() + bounds.size.height * (y / SVG_HEIGHT),
                                    )
                                };
                                line.move_to(at(x0, y0));
                                line.line_to(at(x1, y1));
                            }
                            if let Ok(line) = line.build() {
                                window.paint_path(line, ink);
                            }
                        });
                    },
                )
                .size_full(),
            );
        }
        let (heights, spark) = (shares(&self.values), self.spark);
        let mut frame = div()
            .flex_none()
            .w(theme.spark_size().width)
            .h(theme.spark_size().height);
        frame.style().refine(self.base.style());
        if heights.is_empty() {
            return frame;
        }
        frame.child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window, _| {
                    let stroke = bounds.size.height / 12.0;
                    let inner = bounds.size.height - stroke * 2.0;
                    let count = heights.len() as f32;
                    if spark == Spark::Bars {
                        let slot = bounds.size.width / count;
                        for (ix, share) in heights.iter().enumerate() {
                            let tall = (inner * *share).max(stroke);
                            let corner = point(
                                bounds.left() + slot * ix as f32 + slot * 0.15,
                                bounds.bottom() - tall,
                            );
                            window
                                .paint_quad(fill(Bounds::new(corner, size(slot * 0.7, tall)), ink));
                        }
                        return;
                    }
                    let at = |ix: usize, share: f32| {
                        point(
                            bounds.left()
                                + bounds.size.width
                                    * if count > 1.0 {
                                        ix as f32 / (count - 1.0)
                                    } else {
                                        0.5
                                    },
                            bounds.top() + stroke + inner * (1.0 - share),
                        )
                    };
                    if heights.len() == 1 {
                        let center = at(0, heights[0]);
                        window.paint_quad(fill(
                            Bounds::new(
                                point(center.x - stroke, center.y - stroke),
                                size(stroke * 2.0, stroke * 2.0),
                            ),
                            ink,
                        ));
                        return;
                    }
                    if spark == Spark::Area {
                        let mut area = PathBuilder::fill();
                        area.move_to(point(bounds.left(), bounds.bottom()));
                        for (ix, share) in heights.iter().enumerate() {
                            area.line_to(at(ix, *share));
                        }
                        area.line_to(point(bounds.right(), bounds.bottom()));
                        area.close();
                        if let Ok(area) = area.build() {
                            window.paint_path(area, ink.opacity(0.16));
                        }
                    }
                    let mut line = PathBuilder::stroke(stroke);
                    for (ix, share) in heights.iter().enumerate() {
                        if ix == 0 {
                            line.move_to(at(ix, *share));
                        } else {
                            line.line_to(at(ix, *share));
                        }
                    }
                    match line.build() {
                        Ok(line) => window.paint_path(line, ink),
                        Err(error) => log::error!("sparkline: the line failed to build: {error:#}"),
                    }
                },
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{clipped_segments, shares};

    #[test]
    fn values_scale_to_their_own_range() {
        assert_eq!(shares(&[2.0, 4.0, 3.0]), [0.0, 1.0, 0.5]);
        assert_eq!(
            shares(&[7.0, 7.0]),
            [0.5, 0.5],
            "a flat series sits in the middle"
        );
    }

    #[test]
    fn coordinates_preserve_svg_geometry_and_clip_finite_crossings() {
        assert_eq!(
            clipped_segments(&[(0.0, 20.0), (13.0, 10.0), (80.0, 0.0)]),
            [((0.0, 20.0), (13.0, 10.0)), ((13.0, 10.0), (80.0, 0.0)),],
            "coordinates keep uneven X spacing and SVG Y-down"
        );
        assert_eq!(shares(&[20.0, 10.0, 0.0]), [1.0, 0.5, 0.0]);
        assert_eq!(
            clipped_segments(&[(0.0, 10.0), (100_000_000.0, 10.0)]),
            [((0.0, 10.0), (80.0, 10.0))],
            "a finite outside endpoint clips at the right edge"
        );
        assert_eq!(
            clipped_segments(&[(f32::MIN, 5.0), (f32::MAX, 5.0)]),
            [((0.0, 5.0), (80.0, 5.0))],
            "horizontal extreme finite segments clip to both exact boundaries"
        );
        assert!(
            clipped_segments(&[(-10.0, -10.0), (-1.0, -1.0)]).is_empty(),
            "a segment wholly outside without a crossing stays out"
        );
        assert!(
            clipped_segments(&[(90.0, 5.0), (100.0, 10.0)]).is_empty(),
            "a same-side diagonal rejects without iterating toward the boundary"
        );
        assert!(
            clipped_segments(&[(5.0, 30.0), (10.0, 40.0)]).is_empty(),
            "a same-side vertical boundary rejects without iterating toward the boundary"
        );
        assert_eq!(
            clipped_segments(&[(f32::MIN, 10.0), (f32::MAX, 10.0)]),
            [((0.0, 10.0), (80.0, 10.0))],
            "finite extreme coordinates converge at both horizontal boundaries"
        );
        assert!(
            clipped_segments(&[(0.0, 10.0), (f32::NAN, 10.0), (80.0, 10.0)]).is_empty(),
            "non-finite points break the path"
        );
    }
}
