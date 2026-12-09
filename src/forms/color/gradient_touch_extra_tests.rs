use super::*;

#[gpui::test]
fn first_scroll_position_is_not_offset_by_its_delta(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (view, cx) = cx.add_window_view(|_, _| GradientProbe {
        stops: vec![
            GradientStop {
                at: 0.0,
                color: rgb(0xff0000).into(),
            },
            GradientStop {
                at: 1.0,
                color: rgb(0x0000ff).into(),
            },
        ],
    });
    cx.simulate_resize(gpui::size(px(390.), px(844.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let rail = cx
        .debug_bounds("gradient-touch-rail")
        .expect("gradient rail");
    let start = point(rail.left(), rail.center().y);
    let slop = px(8.);
    let first = point(start.x + slop, start.y);
    let second = point(start.x + rail.size.width * 0.2, start.y);
    let end = point(start.x + rail.size.width * 0.4, start.y);
    scroll(cx, TouchPhase::Started, first, slop, Pixels::ZERO);
    scroll(
        cx,
        TouchPhase::Moved,
        second,
        second.x - first.x,
        Pixels::ZERO,
    );
    scroll(cx, TouchPhase::Ended, end, end.x - second.x, Pixels::ZERO);
    cx.run_until_parked();
    let stops = view.read_with(cx, |view, _| view.stops.clone());
    assert!(
        (stops[0].at - 0.4).abs() < 0.01,
        "start slop offset: {stops:?}"
    );
}

#[gpui::test]
fn gradient_touch_targets_are_forty_eight_pixels_and_reach_the_ends(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let stop = |at, color| GradientStop {
        at,
        color: rgb(color).into(),
    };
    let (view, cx) = cx.add_window_view(|_, _| GradientProbe {
        stops: vec![stop(0.0, 0xff0000), stop(1.0, 0x0000ff)],
    });
    cx.simulate_resize(gpui::size(px(390.), px(844.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    let hit = cx.debug_bounds("gradient-touch-hit").expect("touch target");
    assert_eq!(hit.size.height, px(48.), "touch target: {hit:?}");
    let rail = cx
        .debug_bounds("gradient-touch-rail")
        .expect("gradient rail");
    for (start, end, color) in [
        (
            point(rail.left() - px(20.), rail.center().y - px(20.)),
            point(rail.left() + rail.size.width * 0.1, rail.center().y),
            0xff0000,
        ),
        (
            point(rail.right() + px(20.), rail.center().y - px(20.)),
            point(rail.left() + rail.size.width * 0.9, rail.center().y),
            0x0000ff,
        ),
    ] {
        scroll(cx, TouchPhase::Started, end, end.x - start.x, Pixels::ZERO);
        scroll(cx, TouchPhase::Moved, end, Pixels::ZERO, Pixels::ZERO);
        scroll(cx, TouchPhase::Ended, end, Pixels::ZERO, Pixels::ZERO);
        cx.run_until_parked();
        let stops = view.read_with(cx, |view, _| view.stops.clone());
        let expected: gpui::Hsla = rgb(color).into();
        let actual = stops.iter().find(|stop| stop.color == expected).unwrap().at;
        assert!(
            (actual - if color == 0xff0000 { 0.1 } else { 0.9 }).abs() < 0.01,
            "endpoint touch left {stops:?}"
        );
    }
}

#[gpui::test]
fn adding_a_stop_does_not_click_its_ancestor(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (view, cx) = cx.add_window_view(|_, _| GradientAncestorProbe {
        stops: vec![
            GradientStop {
                at: 0.0,
                color: rgb(0xff0000).into(),
            },
            GradientStop {
                at: 1.0,
                color: rgb(0x0000ff).into(),
            },
        ],
        taps: 0,
    });
    cx.simulate_resize(gpui::size(px(390.), px(844.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let bar = cx.debug_bounds("gradient-touch-bar").expect("gradient bar");
    cx.simulate_click(
        point(bar.left() + bar.size.width * 0.6, bar.center().y),
        Modifiers::none(),
    );
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.stops.len()), 3);
    assert_eq!(
        view.read_with(cx, |view, _| view.taps),
        0,
        "adding a stop must not activate its ancestor"
    );
}

#[gpui::test]
fn overlapping_equal_stops_touch_prefers_the_selected_stop(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let stop = |at, color| GradientStop {
        at,
        color: rgb(color).into(),
    };
    let (view, cx) = cx.add_window_view(|_, _| GradientProbe {
        stops: vec![
            stop(0.5, 0xff0000),
            stop(0.6, 0x00ff00),
            stop(0.8, 0x0000ff),
        ],
    });
    cx.simulate_resize(gpui::size(px(390.), px(844.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let rail = cx
        .debug_bounds("gradient-touch-rail")
        .expect("gradient rail");
    let selected = point(rail.left() + rail.size.width * 0.6, rail.center().y);
    cx.simulate_click(selected, Modifiers::none());
    view.update(cx, |view, cx| {
        view.stops[1].at = 0.5;
        cx.notify();
    });
    cx.run_until_parked();
    let overlap = point(rail.left() + rail.size.width * 0.5, rail.center().y);
    let end = point(rail.left() + rail.size.width * 0.6, rail.center().y);
    scroll(
        cx,
        TouchPhase::Started,
        end,
        end.x - overlap.x,
        Pixels::ZERO,
    );
    scroll(cx, TouchPhase::Moved, end, Pixels::ZERO, Pixels::ZERO);
    scroll(cx, TouchPhase::Ended, end, Pixels::ZERO, Pixels::ZERO);
    cx.run_until_parked();
    let stops = view.read_with(cx, |view, _| view.stops.clone());
    assert_eq!(
        place(&stops, 0xff0000),
        0.5,
        "unselected stop moved: {stops:?}"
    );
    assert!(
        (place(&stops, 0x00ff00) - 0.6).abs() < 0.01,
        "selected stop: {stops:?}"
    );
}

#[gpui::test]
fn overlapping_equal_stops_touch_uses_the_topmost_when_selection_is_elsewhere(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let stop = |at, color| GradientStop {
        at,
        color: rgb(color).into(),
    };
    let (view, cx) = cx.add_window_view(|_, _| GradientProbe {
        stops: vec![
            stop(0.5, 0xff0000),
            stop(0.5, 0x00ff00),
            stop(0.8, 0x0000ff),
        ],
    });
    cx.simulate_resize(gpui::size(px(390.), px(844.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let rail = cx
        .debug_bounds("gradient-touch-rail")
        .expect("gradient rail");
    let selected = point(rail.left() + rail.size.width * 0.8, rail.center().y);
    cx.simulate_click(selected, Modifiers::none());
    cx.run_until_parked();
    let overlap = point(rail.left() + rail.size.width * 0.5, rail.center().y);
    let end = point(rail.left() + rail.size.width * 0.6, rail.center().y);
    scroll(
        cx,
        TouchPhase::Started,
        end,
        end.x - overlap.x,
        Pixels::ZERO,
    );
    scroll(cx, TouchPhase::Moved, end, Pixels::ZERO, Pixels::ZERO);
    scroll(cx, TouchPhase::Ended, end, Pixels::ZERO, Pixels::ZERO);
    cx.run_until_parked();
    let stops = view.read_with(cx, |view, _| view.stops.clone());
    assert_eq!(place(&stops, 0xff0000), 0.5, "lower stop moved: {stops:?}");
    assert!(
        (place(&stops, 0x00ff00) - 0.6).abs() < 0.01,
        "topmost stop: {stops:?}"
    );
}
