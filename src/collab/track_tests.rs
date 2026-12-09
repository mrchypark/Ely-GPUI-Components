use super::*;

fn suggestion(range: Range<usize>, text: &str) -> Suggestion {
    Suggestion {
        author: Peer::new("ada", "Ada", 0),
        range,
        text: text.to_string().into(),
    }
}

#[test]
fn tracked_text_keeps_both_sides_of_each_change() {
    let base = "A lift blends color toward white.";
    let (text, marks) = tracked(
        base,
        &[
            suggestion(2..6, "tint"),
            suggestion(14..14, "every "),
            suggestion(19..26, ""),
        ],
    );
    assert_eq!(text, "A lifttint blends every color toward white.");
    let shown: Vec<(&str, usize, Change)> = marks
        .iter()
        .map(|(range, ix, change)| (&text[range.clone()], *ix, *change))
        .collect();
    assert_eq!(
        shown,
        [
            ("lift", 0, Change::Removed),
            ("tint", 0, Change::Added),
            ("every ", 1, Change::Added),
            (" toward", 2, Change::Removed),
        ]
    );
}

#[test]
fn edits_become_suggestions_word_by_word() {
    let found = suggested(
        "A lift blends color toward white.",
        "A tint blends every color toward white.",
        &Peer::new("ada", "Ada", 0),
    );
    assert_eq!(
        found,
        [suggestion(2..6, "tint"), suggestion(14..14, "every ")]
    );
    let (text, rest) = accept("A lift blends color toward white.", &found, 0).unwrap();
    assert_eq!(
        accept(&text, &rest, 0).unwrap().0,
        "A tint blends every color toward white."
    );
}

#[test]
fn accepting_one_moves_the_rest() {
    let base = "A lift blends color.";
    let all = [suggestion(2..6, "tint"), suggestion(14..14, "every ")];
    let (text, rest) = accept(base, &all, 0).unwrap();
    assert_eq!(text, "A tint blends color.");
    assert_eq!(
        rest,
        [suggestion(14..14, "every ")],
        "same length, same place"
    );
    let (text, rest) = accept(base, &[suggestion(2..6, "shade of"), all[1].clone()], 0).unwrap();
    assert_eq!(text, "A shade of blends color.");
    let (text, _) = accept(&text, &rest, 0).unwrap();
    assert_eq!(text, "A shade of blends every color.");
}

#[test]
fn a_suggestion_gone_or_outside_the_text_is_not_taken() {
    let base = "A lift blends.";
    let inside = suggestion(2..6, "tint");
    assert_eq!(accept(base, std::slice::from_ref(&inside), 1), None);
    assert_eq!(accept("A", std::slice::from_ref(&inside), 0), None);
    let stale = suggestion(0..40, "");
    let track = TrackChanges::new("track", base, [stale, inside.clone()]);
    assert_eq!(track.suggestions, [inside]);
    assert_eq!(track.kept, [1], "decisions name the owner's index");
}
