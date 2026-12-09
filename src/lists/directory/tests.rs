use jiff::Timestamp;

use super::{
    DirEntry, DirectorySort, DirectorySortColumn, DirectorySortPolicy, next_sort, sorted,
    sorted_with_name,
};

fn names(entries: Vec<DirEntry>) -> Vec<String> {
    entries
        .into_iter()
        .map(|entry| entry.name.to_string())
        .collect()
}

#[test]
fn folders_stay_first_whichever_way_it_sorts() {
    let at = |seconds: i64| Timestamp::from_second(seconds).expect("a time");
    let entries = vec![
        DirEntry::file("notes.md", 900, at(30)),
        DirEntry::folder("Photos", at(10)),
        DirEntry::file("archive.zip", 50_000, at(20)),
        DirEntry::folder("apps", at(40)),
    ];
    assert_eq!(
        names(sorted(entries.clone(), DirectorySortColumn::Name, true)),
        ["apps", "Photos", "archive.zip", "notes.md"]
    );
    assert_eq!(
        names(sorted(entries.clone(), DirectorySortColumn::Size, false)),
        ["apps", "Photos", "archive.zip", "notes.md"]
    );
    assert_eq!(
        names(sorted(entries.clone(), DirectorySortColumn::Modified, true)),
        ["Photos", "apps", "archive.zip", "notes.md"]
    );
    assert_eq!(
        names(sorted(entries, DirectorySortColumn::Name, false)),
        ["Photos", "apps", "notes.md", "archive.zip"]
    );
}

#[test]
fn caller_modified_label_is_verbatim_without_changing_timestamp_sort_order() {
    let at = |seconds: i64| Timestamp::from_second(seconds).expect("a time");
    let older = DirEntry::file("older.md", 1, at(99_700)).modified_label("3 hours ago");
    let newer = DirEntry::file("newer.md", 1, at(99_900)).modified_label("1 hour ago");

    assert_eq!(older.formatted_modified(at(100_000)), "3 hours ago");
    assert_eq!(newer.formatted_modified(at(100_000)), "1 hour ago");
    assert_eq!(
        names(sorted(
            vec![newer, older],
            DirectorySortColumn::Modified,
            true
        )),
        ["older.md", "newer.md"]
    );
}

#[test]
fn opaque_modified_sort_keys_accept_i64_extremes_without_changing_labels() {
    let at = |seconds: i64| Timestamp::from_second(seconds).expect("a time");
    let max_key = DirEntry::file("max-key", 1, at(1))
        .modified_sort_key(i64::MAX)
        .modified_label("new label");
    let min_key = DirEntry::file("min-key", 1, at(2))
        .modified_sort_key(i64::MIN)
        .modified_label("old label");

    assert_eq!(min_key.formatted_modified(at(3)), "old label");
    assert_eq!(max_key.formatted_modified(at(3)), "new label");
    assert_eq!(
        names(sorted(
            vec![max_key, min_key],
            DirectorySortColumn::Modified,
            true,
        )),
        ["min-key", "max-key"]
    );
}

#[test]
fn folder_size_sort_keys_order_folders_without_changing_folder_first_behavior() {
    let at = Timestamp::from_second(1).expect("a time");
    let entries = vec![
        DirEntry::folder("Large", at).size_sort_key(100),
        DirEntry::file("A file", 1, at).size_sort_key(0),
        DirEntry::folder("Small", at).size_sort_key(1),
    ];

    assert_eq!(
        names(sorted(entries.clone(), DirectorySortColumn::Size, true)),
        ["Small", "Large", "A file"]
    );
    assert_eq!(
        names(sorted(entries, DirectorySortColumn::Size, false)),
        ["Large", "Small", "A file"]
    );
}

#[test]
fn timestamp_without_a_caller_label_keeps_relative_formatting() {
    let at = |seconds: i64| Timestamp::from_second(seconds).expect("a time");
    assert_eq!(
        DirEntry::file("notes.md", 1, at(99_700)).formatted_modified(at(100_000)),
        "5 minutes ago"
    );
}

#[test]
fn caller_key_and_size_label_keep_identity_and_display_independent() {
    let at = Timestamp::from_second(100).expect("a time");
    let entry = DirEntry::file("duplicate.txt", 4_800, at)
        .value("raw-42")
        .size_label("4.8 kB caller text");

    assert_eq!(entry.name().as_ref(), "duplicate.txt");
    assert_eq!(entry.key().as_ref(), "raw-42");
    assert_eq!(entry.formatted_size(), "4.8 kB caller text");
    assert_eq!(DirEntry::folder("folder", at).key().as_ref(), "folder");
    assert_eq!(DirEntry::folder("folder", at).formatted_size(), "—");
    assert!(DirEntry::file("file", 1, at).icon_glyph.is_none());
}

#[test]
fn sort_cycles_restore_original_only_when_the_policy_allows_it() {
    let ascending = DirectorySort::Ascending(DirectorySortColumn::Name);
    let descending = DirectorySort::Descending(DirectorySortColumn::Name);

    assert_eq!(
        next_sort(
            ascending,
            DirectorySortColumn::Name,
            DirectorySortPolicy::Toggle
        ),
        descending
    );
    assert_eq!(
        next_sort(
            descending,
            DirectorySortColumn::Name,
            DirectorySortPolicy::Toggle
        ),
        ascending
    );
    assert_eq!(
        next_sort(
            descending,
            DirectorySortColumn::Name,
            DirectorySortPolicy::RestoreOriginal,
        ),
        DirectorySort::Original
    );
    assert_eq!(
        next_sort(
            descending,
            DirectorySortColumn::Size,
            DirectorySortPolicy::RestoreOriginal,
        ),
        DirectorySort::Ascending(DirectorySortColumn::Size)
    );
}

#[test]
fn natural_name_sort_compares_digit_runs_without_parsing_them() {
    assert_eq!(
        super::natural_name("file02", "file2"),
        std::cmp::Ordering::Equal
    );
    assert_eq!(
        super::natural_name("file000", "file0"),
        std::cmp::Ordering::Equal
    );
    assert_eq!(
        super::natural_name("file02a", "file2b"),
        std::cmp::Ordering::Less
    );
    let at = Timestamp::from_second(1).expect("a time");
    let long_nines = format!("file{}", "9".repeat(256));
    let long_ten = format!("file1{}", "0".repeat(256));
    let entries = vec![
        DirEntry::file("file10", 1, at),
        DirEntry::file("file2", 1, at),
        DirEntry::file("file02", 1, at),
        DirEntry::file(long_ten.clone(), 1, at),
        DirEntry::file(long_nines.clone(), 1, at),
    ];

    assert_eq!(
        names(sorted_with_name(
            entries,
            DirectorySortColumn::Name,
            true,
            true
        )),
        vec![
            "file2".into(),
            "file02".into(),
            "file10".into(),
            long_nines,
            long_ten,
        ]
    );
}

#[test]
fn natural_name_sort_keeps_folders_first_in_both_directions() {
    let at = Timestamp::from_second(1).expect("a time");
    let entries = vec![
        DirEntry::file("file10", 1, at),
        DirEntry::folder("folder10", at),
        DirEntry::file("file2", 1, at),
        DirEntry::folder("folder2", at),
    ];

    assert_eq!(
        names(sorted_with_name(
            entries.clone(),
            DirectorySortColumn::Name,
            true,
            true,
        )),
        ["folder2", "folder10", "file2", "file10"]
    );
    assert_eq!(
        names(sorted_with_name(
            entries,
            DirectorySortColumn::Name,
            false,
            true
        )),
        ["folder10", "folder2", "file10", "file2"]
    );
}
