use jiff::{ToSpan, civil::date};

use super::*;

fn conversation(key: &str, days_ago: i64, pinned: bool) -> Conversation {
    let noon = date(2026, 9, 26)
        .at(12, 0, 0, 0)
        .to_zoned(TimeZone::UTC)
        .expect("noon exists");
    Conversation {
        key: key.to_string().into(),
        title: format!("About {key}").into(),
        at: (noon - days_ago.days()).timestamp(),
        pinned,
    }
}

#[test]
fn days_name_their_groups() {
    let today = date(2026, 9, 26);
    assert_eq!(group_name(today, today), "Today");
    assert_eq!(group_name(date(2026, 9, 25), today), "Yesterday");
    assert_eq!(group_name(date(2026, 9, 21), today), "Previous 7 days");
    assert_eq!(group_name(date(2026, 9, 1), today), "Previous 30 days");
    assert_eq!(group_name(date(2026, 3, 4), today), "March");
    assert_eq!(group_name(date(2025, 12, 31), today), "December 2025");
}

#[test]
fn pinned_come_first_then_each_day_newest_first() {
    let all = [
        conversation("lift", 0, false),
        conversation("gamma", 3, true),
        conversation("dark", 1, false),
        conversation("type", 0, false),
    ];
    let groups = grouped(&all, "", date(2026, 9, 26), &TimeZone::UTC);
    let names: Vec<(&str, Vec<usize>)> = groups
        .iter()
        .map(|(name, items)| (name.as_str(), items.clone()))
        .collect();
    assert_eq!(
        names,
        [
            ("Pinned", vec![1]),
            ("Today", vec![0, 3]),
            ("Yesterday", vec![2])
        ]
    );
    let found = grouped(&all, "ABOUT dark", date(2026, 9, 26), &TimeZone::UTC);
    assert_eq!(found, [("Yesterday".to_string(), vec![2])]);
}
