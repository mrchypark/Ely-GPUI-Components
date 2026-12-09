use super::{Cell, numeric_text, progress_share};

#[test]
fn caller_initials_stay_searchable_but_accessible_person_text_is_the_name() {
    let cell = Cell::PersonWithInitials {
        name: "Ada Lovelace".into(),
        initials: "ALX".into(),
    };
    assert_eq!(cell.words(), "ALX Ada Lovelace");
    assert_eq!(cell.accessible_text(), "Ada Lovelace");
}

#[test]
fn raw_progress_percent_keeps_its_label_and_number_while_clamping_only_when_drawn() {
    for (percent, label) in [(-25.0, "-25%"), (125.5, "125.5%")] {
        let cell = Cell::ProgressPercent(percent);
        assert_eq!(cell.words(), label);
        assert_eq!(cell.number(), Some(percent));
    }
    assert_eq!(progress_share(-25.0), Some(0.0));
    assert_eq!(progress_share(125.5), Some(1.0));
    for percent in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let cell = Cell::ProgressPercent(percent);
        assert!(cell.words().is_empty());
        assert_eq!(cell.number(), None);
        assert_eq!(progress_share(percent), None);
    }
}

#[test]
fn coordinate_sparks_name_their_trend_for_accessibility() {
    assert_eq!(
        Cell::SvgCoordinateSpark(vec![(0.0, 20.0), (80.0, 0.0)]).accessible_text(),
        "Trend"
    );
}

#[test]
fn numeric_text_preserves_the_caller_label_for_rendering_and_fitting() {
    let cell = Cell::NumericText {
        value: 48.0 * 1024.0 * 1024.0,
        text: "48 MB".into(),
    };
    assert_eq!(cell.words(), "48 MB");
    assert_eq!(cell.accessible_text(), "48 MB");
    assert_eq!(cell.number(), Some(48.0 * 1024.0 * 1024.0));
    let Cell::NumericText { value, text } = &cell else {
        unreachable!();
    };
    assert_eq!(numeric_text(*value, text), Some("48 MB"));
}

#[test]
fn numeric_text_hides_nonfinite_values_and_their_labels() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let cell = Cell::NumericText {
            value,
            text: "48 MB".into(),
        };
        assert!(cell.words().is_empty());
        assert!(cell.accessible_text().is_empty());
        assert_eq!(cell.number(), None);
    }
}

#[test]
fn integer_text_preserves_its_exact_label_and_legacy_numeric_value() {
    let cell = Cell::IntegerText {
        value: i64::MAX,
        text: "9,223,372,036,854,775,807 tokens".into(),
    };
    assert_eq!(cell.words(), "9,223,372,036,854,775,807 tokens");
    assert_eq!(cell.accessible_text(), "9,223,372,036,854,775,807 tokens");
    assert_eq!(cell.number(), Some(i64::MAX as f64));
}
