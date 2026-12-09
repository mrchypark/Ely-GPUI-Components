use super::{LatLon, MAX_LAT, MapViewport, Tile, project, unproject};

const TILE: f32 = 256.0;
const VIEW: (f32, f32) = (800.0, 600.0);

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
}

#[test]
fn the_square_holds_the_globe_up_to_its_last_latitude() {
    assert_eq!(project(LatLon::new(0.0, 0.0)), (0.5, 0.5));
    let (_, top) = project(LatLon::new(MAX_LAT, -180.0));
    assert!(top.abs() < 1e-9, "the last latitude is the top: {top}");
    assert_eq!(
        project(LatLon::new(90.0, 0.0)),
        project(LatLon::new(MAX_LAT, 0.0))
    );
    let london = LatLon::new(51.5072, -0.1276);
    let back = unproject(project(london));
    assert!((back.lat - london.lat).abs() < 1e-9 && (back.lon - london.lon).abs() < 1e-9);
    assert_eq!(
        unproject((1.25, 0.5)).lon,
        -90.0,
        "x wraps around the globe"
    );
}

#[test]
#[should_panic(expected = "no place at 91, 0")]
fn a_place_past_the_pole_fails() {
    LatLon::new(91.0, 0.0);
}

#[test]
#[should_panic(expected = "zoom 20 past 0 to 19")]
fn a_zoom_past_the_nearest_fails() {
    MapViewport::new(LatLon::new(0.0, 0.0), 20.0);
}

#[test]
fn a_place_nearest_the_center_across_the_date_line() {
    let view = MapViewport::new(LatLon::new(0.0, 179.0), 2.0);
    let (x, _) = view.to_view(LatLon::new(0.0, -179.0), VIEW, TILE);
    let degree = TILE * 4.0 / 360.0;
    assert!(
        (x - (400.0 + 2.0 * degree)).abs() < 1e-3,
        "east of the center, not a world away: {x}"
    );
}

#[test]
fn a_pan_slides_the_map_with_the_pointer() {
    let view = MapViewport::new(LatLon::new(20.0, 10.0), 3.0);
    let place = view.to_geo((300.0, 200.0), VIEW, TILE);
    let moved = view.panned((50.0, -30.0), VIEW, TILE);
    assert!(near(moved.to_view(place, VIEW, TILE), (350.0, 170.0)));
}

#[test]
fn a_zoom_keeps_the_place_under_the_pointer() {
    let view = MapViewport::new(LatLon::new(40.0, -74.0), 4.0);
    let about = (620.0, 150.0);
    let place = view.to_geo(about, VIEW, TILE);
    let nearer = view.zoomed(1.5, about, VIEW, TILE);
    assert_eq!(nearer.zoom, 5.5);
    assert!(near(nearer.to_view(place, VIEW, TILE), about));
    assert_eq!(
        view.zoomed(99.0, about, VIEW, TILE).zoom,
        MapViewport::ZOOMS.1
    );
}

#[test]
fn the_world_fills_the_view_it_is_tall_enough_for() {
    let north = MapViewport::new(LatLon::new(80.0, 0.0), 2.0).panned((0.0, 0.0), VIEW, TILE);
    let (_, top) = north.to_view(LatLon::new(MAX_LAT, 0.0), VIEW, TILE);
    assert!(
        top.abs() < 1e-3,
        "the top edge stays at the view's top: {top}"
    );
    let whole = MapViewport::new(LatLon::new(60.0, 0.0), 0.0).panned((0.0, 40.0), VIEW, TILE);
    assert!(
        whole.center.lat.abs() < 1e-9,
        "a world shorter than the view sits in its middle"
    );
}

#[test]
fn tiles_cover_the_view_and_wrap_around_the_globe() {
    let view = MapViewport::new(LatLon::new(0.0, 0.0), 1.0);
    let laid = view.tiles(VIEW, TILE, (0, 19));
    let columns: Vec<i64> = laid.iter().map(|laid| laid.column).collect();
    assert_eq!(laid.len(), 8, "two rows of four columns");
    assert_eq!(columns.iter().min(), Some(&-1));
    assert_eq!(columns.iter().max(), Some(&2));
    let west = laid
        .iter()
        .find(|laid| laid.column == -1)
        .expect("a copy past the west edge");
    assert_eq!(west.tile, Tile { z: 1, x: 1, y: 0 });
    assert_eq!(
        (west.x, west.y, west.w, west.h),
        (-112.0, 44.0, 256.0, 256.0)
    );
    assert!(
        laid.iter()
            .all(|laid| laid.x < VIEW.0 && laid.x + laid.w > 0.0)
    );
}

#[test]
fn tiles_meet_on_whole_pixels_at_a_fractional_zoom() {
    let laid = MapViewport::new(LatLon::new(12.3, 45.6), 2.37).tiles(VIEW, TILE, (0, 19));
    for tile in &laid {
        assert_eq!(
            (tile.x.fract(), tile.y.fract(), tile.w.fract()),
            (0.0, 0.0, 0.0)
        );
        let next = |column: i64, row: u32| {
            laid.iter()
                .find(|each| each.column == column && each.tile.y == row)
        };
        if let Some(east) = next(tile.column + 1, tile.tile.y) {
            assert_eq!(
                tile.x + tile.w,
                east.x,
                "no seam between {tile:?} and {east:?}"
            );
        }
        if let Some(south) = next(tile.column, tile.tile.y + 1) {
            assert_eq!(tile.y + tile.h, south.y);
        }
    }
}

#[test]
fn a_run_crosses_the_date_line_the_short_way() {
    let view = MapViewport::new(LatLon::new(0.0, 180.0), 3.0);
    let run = view.run(
        &[LatLon::new(0.0, 170.0), LatLon::new(0.0, -170.0)],
        VIEW,
        TILE,
    );
    let degree = TILE * 8.0 / 360.0;
    assert!((run[0].0 - (400.0 - 10.0 * degree)).abs() < 1e-2, "{run:?}");
    assert!(
        (run[1].0 - (400.0 + 10.0 * degree)).abs() < 1e-2,
        "east across the line: {run:?}"
    );
}

#[test]
fn copies_repeat_a_span_across_every_world_in_view() {
    let whole = MapViewport::new(LatLon::new(0.0, 0.0), 0.0);
    assert_eq!(
        whole.copies((0.0, 10.0), 800.0, TILE),
        [0.0, 256.0, 512.0, 768.0]
    );
    assert_eq!(
        whole.copies((-300.0, -200.0), 800.0, TILE),
        [256.0, 512.0, 768.0, 1024.0]
    );
    let near = MapViewport::new(LatLon::new(0.0, 0.0), 6.0);
    assert_eq!(
        near.copies((100.0, 200.0), 800.0, TILE),
        [0.0],
        "one world when it is wider than the view"
    );
}

#[test]
fn a_fit_shows_its_places_whole_and_never_zooms_out() {
    let view = MapViewport::new(LatLon::new(50.0, 0.0), 3.0);
    let places = [
        LatLon::new(51.5, -0.1),
        LatLon::new(48.9, 2.35),
        LatLon::new(52.5, 13.4),
    ];
    let fit = view.fitting(&places, VIEW, TILE, 32.0);
    assert!(fit.zoom > view.zoom, "nearer in: {}", fit.zoom);
    for place in places {
        let (x, y) = fit.to_view(place, VIEW, TILE);
        assert!(
            (31.9..=768.1).contains(&x) && (31.9..=568.1).contains(&y),
            "{place:?} at {x}, {y}"
        );
    }
    let one = view.fitting(
        &[LatLon::new(1.0, 1.0), LatLon::new(1.0, 1.0)],
        VIEW,
        TILE,
        32.0,
    );
    assert_eq!(one.zoom, 5.0, "places at one spot come two levels nearer");
    let wide = [LatLon::new(60.0, -150.0), LatLon::new(-40.0, 150.0)];
    assert_eq!(
        view.fitting(&wide, VIEW, TILE, 32.0).zoom,
        3.0,
        "never farther out"
    );
}

#[test]
fn tiles_past_the_hosts_zooms_scale() {
    let view = MapViewport::new(LatLon::new(0.0, 0.0), 5.0);
    let laid = view.tiles(VIEW, TILE, (0, 3));
    assert!(
        laid.iter()
            .all(|laid| laid.tile.z == 3 && laid.w == 1024.0 && laid.h == 1024.0)
    );
    let far = MapViewport::new(LatLon::new(0.0, 0.0), 2.4).tiles(VIEW, TILE, (0, 19));
    assert!(
        far.iter().all(|laid| laid.tile.z == 2),
        "the nearest whole zoom"
    );
    assert!(view.tiles((0.0, 600.0), TILE, (0, 19)).is_empty());
}
