use super::*;

fn nearest(_: &Stage, owner: Entity<Stage>) -> AnyElement {
    MapView::new(
        "map",
        MapViewport::new(LatLon::new(0.0, 0.0), MapViewport::ZOOMS.1),
    )
    .on_viewport(move |view, _, cx| hear(&owner, view, cx))
    .into_any_element()
}

/// At the nearest zoom the zoom-in button rests and leaves Tab, so the next stop zooms out.
#[gpui::test]
fn the_zoom_buttons_rest_at_the_limits(cx: &mut TestAppContext) {
    let (host, cx) = stage(nearest, cx);
    focus_map(cx);
    press("tab", cx);
    press("enter", cx);
    assert_eq!(last(&host, cx).zoom, MapViewport::ZOOMS.1 - 1.0);
}

#[test]
#[should_panic(expected = "tile zooms 4 to 2")]
fn tile_zooms_out_of_order_fail() {
    let _ = MapView::new("map", start()).tile_zooms(4, 2);
}

fn far_pin(_: &Stage, owner: Entity<Stage>) -> AnyElement {
    let heard = owner.clone();
    MapView::new("map", start())
        .markers([MapMarker::new("far", LatLon::new(-60.0, 120.0))])
        .on_marker(move |key, _, cx| say(&heard, key, cx))
        .on_viewport(move |view, _, cx| hear(&owner, view, cx))
        .into_any_element()
}

/// A pin whose place lies outside the view takes no Tab or press, as its popup would not show.
#[gpui::test]
fn a_pin_away_from_the_view_takes_no_tab(cx: &mut TestAppContext) {
    let (host, cx) = stage(far_pin, cx);
    focus_map(cx);
    press("tab", cx);
    press("enter", cx);
    assert_eq!(said(&host, cx), Vec::<SharedString>::new());
    assert_eq!(last(&host, cx).zoom, 3.0, "Tab passed to the zoom button");
}

fn twins(_: &Stage, owner: Entity<Stage>) -> AnyElement {
    let other = owner.clone();
    div()
        .flex()
        .child(div().w(px(200.0)).h(px(150.0)).child(
            MapView::new("west", start()).on_viewport(move |view, _, cx| hear(&owner, view, cx)),
        ))
        .child(
            div()
                .w(px(200.0))
                .h(px(150.0))
                .child(
                    MapView::new("east", start()).on_viewport(move |view, _, cx| {
                        other.update(cx, |stage, cx| {
                            stage.others.push(view);
                            cx.notify();
                        })
                    }),
                ),
        )
        .into_any_element()
}

fn drag_line(from: (f32, f32), to: (f32, f32), cx: &mut VisualTestContext) {
    let none = Modifiers::none();
    cx.simulate_mouse_move(at(from.0, from.1), None, none);
    cx.simulate_mouse_down(at(from.0, from.1), MouseButton::Left, none);
    for step in 1..=4 {
        let share = step as f32 / 4.0;
        let x = from.0 + (to.0 - from.0) * share;
        let y = from.1 + (to.1 - from.1) * share;
        cx.simulate_mouse_move(at(x, y), Some(MouseButton::Left), none);
        settle(cx);
    }
    cx.simulate_mouse_up(at(to.0, to.1), MouseButton::Left, none);
    settle(cx);
}

/// A drag let go outside the west map leaves its grip; a drag on the east map moves the east map alone.
#[gpui::test]
fn a_drag_moves_its_own_map_alone(cx: &mut TestAppContext) {
    let (host, cx) = stage(twins, cx);
    drag_line((100.0, 75.0), (100.0, 280.0), cx);
    let west = moves(&host, cx);
    assert!(west > 0, "the west map followed its drag");
    drag_line((300.0, 75.0), (330.0, 100.0), cx);
    assert!(
        host.read_with(cx, |stage, _| !stage.others.is_empty()),
        "the east map moved"
    );
    assert_eq!(moves(&host, cx), west, "the west map stayed");
}

/// A focused pin keeps focus as it leaves the view, so the arrows go on panning, and it takes no press out there.
#[gpui::test]
fn keys_keep_panning_after_the_focused_pin_leaves_the_view(cx: &mut TestAppContext) {
    let (host, cx) = stage(map, cx);
    focus_map(cx);
    press("tab", cx);
    let before = moves(&host, cx);
    for _ in 0..4 {
        press("left", cx);
    }
    assert_eq!(moves(&host, cx), before + 4, "every arrow panned");
    let (x, _) = last(&host, cx).to_view(LatLon::new(0.0, 0.0), SIZE, TILE);
    assert!(x > SIZE.0, "the pin lies east of the view: {x}");
    press("enter", cx);
    assert_eq!(
        said(&host, cx),
        Vec::<SharedString>::new(),
        "no press out of view"
    );
}

#[test]
#[should_panic(expected = "two markers keyed twin")]
fn two_markers_with_one_key_fail() {
    let at = LatLon::new(0.0, 0.0);
    let _ = MapView::new("map", start())
        .markers([MapMarker::new("twin", at), MapMarker::new("twin", at)]);
}

#[test]
fn to_view_to_geo_round_trip_and_antimeridian() {
    use super::super::MAX_LAT;
    let vp = MapViewport::new(LatLon::new(37.5665, 126.9780), 14.0);
    for at in [
        LatLon::new(37.5665, 126.9780),
        LatLon::new(MAX_LAT, 180.0),
        LatLon::new(-MAX_LAT, -180.0),
    ] {
        let pt = vp.to_view(at, SIZE, TILE);
        let back = vp.to_geo(pt, SIZE, TILE);
        assert!(
            (back.lat - at.lat).abs() < 1e-4,
            "lat mismatch: {back:?} vs {at:?}"
        );
        let dlon = (back.lon - at.lon).rem_euclid(360.0);
        assert!(
            dlon < 1e-4 || (360.0 - dlon) < 1e-4,
            "lon mismatch: {back:?} vs {at:?}"
        );
    }
}

#[test]
fn set_center_zoom_clamps_bounds() {
    use super::super::MAX_LAT;
    let mut vp = start();
    vp.set_center_zoom(
        LatLon {
            lat: 90.0,
            lon: 545.0,
        },
        99.0,
    );
    assert!((vp.center.lat - MAX_LAT).abs() < 1e-6);
    assert!((vp.center.lon - (-175.0)).abs() < 1e-6);
    assert_eq!(vp.zoom, MapViewport::ZOOMS.1);
}

#[gpui::test]
fn laid_tile_unsupported_image_source_does_not_panic(cx: &mut TestAppContext) {
    let laid = super::super::geo::Laid {
        tile: Tile { z: 1, x: 0, y: 0 },
        column: 0,
        x: 0.0,
        y: 0.0,
        w: 256.0,
        h: 256.0,
    };
    let (_, cx) = stage(|_, _| div().into_any_element(), cx);
    let _ = cx.update(|window, cx| {
        super::super::tile::laid_tile(
            &laid,
            ImageSource::Image(Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Png,
                Vec::new(),
            ))),
            window,
            cx,
        )
    });
}
