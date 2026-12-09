use gpui::SharedString;

use super::{Pick, picked, typed_to};

fn keys(list: &[&'static str]) -> Vec<SharedString> {
    list.iter().map(|key| SharedString::from(*key)).collect()
}

#[test]
fn picks_one_toggle_a_range_or_all_in_row_order() {
    let rows = keys(&["a", "b", "c", "d"]);
    assert_eq!(picked(&rows, &keys(&["a"]), 0, 2, Pick::One), keys(&["c"]));
    assert_eq!(
        picked(&rows, &keys(&["c", "a"]), 0, 1, Pick::Toggle),
        keys(&["a", "b", "c"])
    );
    assert_eq!(
        picked(&rows, &keys(&["a", "c"]), 0, 0, Pick::Toggle),
        keys(&["c"])
    );
    assert_eq!(
        picked(&rows, &keys(&["a"]), 1, 3, Pick::Range),
        keys(&["b", "c", "d"])
    );
    assert_eq!(
        picked(&rows, &keys(&[]), 3, 1, Pick::Range),
        keys(&["b", "c", "d"])
    );
    assert_eq!(picked(&rows, &keys(&["b"]), 0, 0, Pick::All), rows);
}

#[test]
fn typed_letters_go_to_the_next_row_that_starts_with_them() {
    let titles = keys(&["Apple", "Banana", "Blueberry", "Cherry"]);
    let open = [false; 4];
    assert_eq!(typed_to(&titles, &open, 0, "b"), Some(1));
    assert_eq!(
        typed_to(&titles, &open, 1, "b"),
        Some(2),
        "one letter moves on"
    );
    assert_eq!(
        typed_to(&titles, &open, 2, "b"),
        Some(1),
        "round to the top"
    );
    assert_eq!(
        typed_to(&titles, &open, 1, "ba"),
        Some(1),
        "a prefix stays while it fits"
    );
    assert_eq!(typed_to(&titles, &open, 1, "bl"), Some(2));
    assert_eq!(typed_to(&titles, &open, 0, "z"), None);
    let off = [false, true, false, false];
    assert_eq!(
        typed_to(&titles, &off, 0, "b"),
        Some(2),
        "a disabled row is passed over"
    );
}
