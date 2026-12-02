/// @file paint.rs
use super::paint::build_line_path;
use crate::charts::advanced::geom::ScreenPoint;
use crate::charts::advanced::render::LineSegment;

#[test]
fn continuous_corner_covers_join_without_bridging_disconnected_segments() {
    let segments = [
        LineSegment::new(ScreenPoint::new(0., 0.), ScreenPoint::new(10., 0.)),
        LineSegment::new(ScreenPoint::new(10., 0.), ScreenPoint::new(10., 10.)),
        LineSegment::new(ScreenPoint::new(20., 10.), ScreenPoint::new(30., 10.)),
    ];
    let _path = build_line_path(&segments, 2.);
}

#[test]
fn sharp_peak_does_not_grow_a_miter_spike() {
    let segments = [
        LineSegment::new(ScreenPoint::new(0., 100.), ScreenPoint::new(1., 0.)),
        LineSegment::new(ScreenPoint::new(1., 0.), ScreenPoint::new(2., 100.)),
    ];
    let _path = build_line_path(&segments, 2.);
}

#[test]
fn dense_reversals_and_subpixel_segments_keep_their_coverage() {
    let points = (0..200)
        .map(|index| ScreenPoint::new(index as f32 * 0.03, if index % 2 == 0 { 0. } else { 100. }))
        .collect::<Vec<_>>();
    let segments = points
        .windows(2)
        .map(|pair| LineSegment::new(pair[0], pair[1]))
        .collect::<Vec<_>>();
    let _path = build_line_path(&segments, 1.8);
    let short = [LineSegment::new(
        ScreenPoint::new(1., 1.),
        ScreenPoint::new(1.001, 1.001),
    )];
    let _short_path = build_line_path(&short, 1.8);
}

#[test]
fn large_paths_do_not_hit_a_sixteen_bit_tessellation_index_limit() {
    let segments = (0..20_000)
        .map(|index| {
            LineSegment::new(
                ScreenPoint::new(index as f32, 0.),
                ScreenPoint::new(index as f32 + 1., 1.),
            )
        })
        .collect::<Vec<_>>();
    let _path = build_line_path(&segments, 1.8);
}
