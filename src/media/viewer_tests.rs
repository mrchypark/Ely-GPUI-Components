use super::{fit, held, zoom_about};

#[test]
fn a_big_picture_fits_by_its_tighter_side_and_a_small_one_keeps_its_size() {
    assert_eq!(fit((800.0, 400.0), (400.0, 300.0)), 0.5);
    assert_eq!(fit((300.0, 600.0), (400.0, 300.0)), 0.5);
    assert_eq!(fit((100.0, 50.0), (400.0, 300.0)), 1.0);
}

#[test]
fn an_overhanging_picture_pans_to_its_edges_and_one_that_fits_stays_centered() {
    assert_eq!(
        held((500.0, 90.0), (800.0, 400.0), (400.0, 300.0)),
        (200.0, 50.0)
    );
    assert_eq!(
        held((-500.0, 90.0), (300.0, 200.0), (400.0, 300.0)),
        (0.0, 0.0)
    );
}

#[test]
fn zooming_about_a_place_keeps_the_spot_under_it() {
    let (offset, at) = ((10.0, -20.0), (100.0, 50.0));
    let after = zoom_about(offset, at, 1.0, 2.0);
    let spot = |offset: (f32, f32), zoom: f32| ((at.0 - offset.0) / zoom, (at.1 - offset.1) / zoom);
    assert_eq!(spot(offset, 1.0), spot(after, 2.0));
}
