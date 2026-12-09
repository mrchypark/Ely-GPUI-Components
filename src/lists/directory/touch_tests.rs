use super::{DirEntry, DirectoryListing, DirectorySort, DirectorySortColumn, DirectorySortPolicy};
use crate::lists::ListItem;
use crate::primitives::FocusScope;
use crate::theme::Theme;
use gpui::{
    Context, Entity, FocusHandle, IntoElement, Modifiers, ParentElement, Render, SharedString,
    Styled, TestAppContext, VisualTestContext, Window, div, px, size,
};

struct Host {
    entries: Vec<DirEntry>,
    selected: Option<SharedString>,
    enabled: bool,
    disabled: bool,
    open_on_click: bool,
    selected_calls: Vec<SharedString>,
    sort: DirectorySort,
    sort_policy: DirectorySortPolicy,
    sort_calls: Vec<(DirectorySortColumn, DirectorySort)>,
    opened: Vec<DirEntry>,
}

struct GlyphHost;

struct MetadataFontHost;

impl Render for MetadataFontHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let at = jiff::Timestamp::from_second(1_700_000_000).unwrap();
        DirectoryListing::new(
            "metadata-font-listing",
            std::iter::empty::<SharedString>(),
            [DirEntry::file("r.md", 48 * 1024, at).modified_label("Now")],
        )
    }
}

#[gpui::test]
fn touch_metadata_does_not_outgrow_the_single_line_filename(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (_, cx) = cx.add_window_view(|_, _| MetadataFontHost);
    for width in [320., 402.] {
        for scale in [1., 53. / 17.] {
            cx.update(|window, _| window.set_rem_size(px(16. * scale)));
            cx.simulate_resize(size(px(width), px(900.)));
            settle(cx);
            let title = cx.debug_bounds("list-title-r.md").expect("filename");
            for selector in ["directory-size-r.md", "directory-modified-r.md"] {
                let field = cx.debug_bounds(selector).expect("metadata text");
                assert!(
                    field.size.height <= title.size.height,
                    "auxiliary metadata must not use larger type than its single-line filename at {width}/{scale}: {selector}={field:?}, title={title:?}"
                );
            }
        }
    }
}

impl Render for GlyphHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let at = jiff::Timestamp::from_second(1_700_000_000).unwrap();
        DirectoryListing::new(
            "glyph-listing",
            ["Home", "Projects"],
            [DirEntry::file("README", 4_800, at).icon_glyph("▣")],
        )
        .path_icons(vec![Some(SharedString::from("⌂")), None])
    }
}

struct TabbableItemHost {
    root: FocusHandle,
    disabled: bool,
    activations: usize,
}

impl Render for TabbableItemHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        FocusScope::new(&self.root).root().size_full().child(
            ListItem::new("tabbable-list-item", "Keyboard row")
                .tabbable(true)
                .disabled(self.disabled)
                .on_click(move |_, _, cx| {
                    owner.update(cx, |host, cx| {
                        host.activations += 1;
                        cx.notify();
                    });
                }),
        )
    }
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (pick, sort, open) = (cx.entity(), cx.entity(), cx.entity());
        let mut list = DirectoryListing::new("listing", ["Home"], self.entries.clone())
            .disabled(self.disabled)
            .open_on_click(self.open_on_click)
            .sort(self.sort)
            .sort_policy(self.sort_policy)
            .on_select(move |name, _, cx| {
                pick.update(cx, |host, cx| {
                    host.selected = Some(name.clone());
                    host.selected_calls.push(name.clone());
                    cx.notify();
                })
            })
            .on_sort(move |column, order, _, cx| {
                sort.update(cx, |host, cx| {
                    host.sort_calls.push((column, order));
                    cx.notify();
                })
            });
        if let Some(name) = &self.selected {
            list = list.selected(name.clone());
        }
        if self.enabled {
            list = list.on_open(move |entry, _, cx| {
                open.update(cx, |host, _| host.opened.push(entry.clone()))
            });
        }
        div().w_full().child(list)
    }
}
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
    }
    cx.run_until_parked();
}
fn fixture_with_sort(
    cx: &mut TestAppContext,
    touch: bool,
    sort: DirectorySort,
    sort_policy: DirectorySortPolicy,
) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(|cx| {
        crate::init_for_tests(cx);
        Theme::update(cx, |theme| {
            theme.touch_mode = touch;
            theme.reduced_motion = true;
        });
    });
    let at = jiff::Timestamp::from_second(1_700_000_000).unwrap();
    let (view, cx) = cx.add_window_view(|_, _| Host {
        entries: vec![DirEntry::file("a", 10, at), DirEntry::file("b", 20, at)],
        selected: None,
        enabled: true,
        disabled: false,
        open_on_click: false,
        selected_calls: vec![],
        sort,
        sort_policy,
        sort_calls: vec![],
        opened: vec![],
    });
    cx.simulate_resize(size(px(390.), px(844.)));
    settle(cx);
    (view, cx)
}

fn fixture(cx: &mut TestAppContext, touch: bool) -> (Entity<Host>, &mut VisualTestContext) {
    fixture_with_sort(
        cx,
        touch,
        DirectorySort::Ascending(DirectorySortColumn::Name),
        DirectorySortPolicy::Toggle,
    )
}

fn tabbable_item(cx: &mut TestAppContext) -> (Entity<TabbableItemHost>, &mut VisualTestContext) {
    cx.update(crate::init_for_tests);
    let (view, cx) = cx.add_window_view(|_, cx| TabbableItemHost {
        root: cx.focus_handle(),
        disabled: false,
        activations: 0,
    });
    cx.simulate_resize(size(px(390.), px(844.)));
    settle(cx);
    (view, cx)
}
fn tap(selector: &'static str, control: bool, cx: &mut VisualTestContext) {
    let hit = cx.debug_bounds(selector).expect(selector);
    let viewport = cx.update(|window, _| window.viewport_size());
    assert!(
        hit.left() >= px(0.)
            && hit.top() >= px(0.)
            && hit.right() <= viewport.width
            && hit.bottom() <= viewport.height,
        "{selector}: {hit:?}"
    );
    if control {
        assert!(
            hit.size.width >= px(48.) && hit.size.height >= px(48.),
            "{selector}: {hit:?}"
        );
    }
    cx.simulate_click(hit.center(), Modifiers::none());
    settle(cx);
}
#[gpui::test]
fn touch_open_tracks_selected_identity_across_sort_and_owner_updates(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx, true);
    for width in [390., 320.] {
        cx.simulate_resize(size(px(width), px(844.)));
        settle(cx);
        tap("directory-open", true, cx);
    }
    view.read_with(cx, |host, _| assert!(host.opened.is_empty()));
    tap("directory-entry-a", false, cx);
    let before = cx.debug_bounds("directory-entry-a").unwrap();
    tap("directory-sort-Name", true, cx);
    assert!(cx.debug_bounds("directory-entry-a").unwrap().top() > before.top());
    view.read_with(cx, |host, _| {
        assert!(host.opened.is_empty());
        assert_eq!(host.selected_calls, [SharedString::from("a")]);
    });
    tap("directory-open", true, cx);
    view.update(cx, |host, cx| {
        host.entries.reverse();
        host.entries
            .iter_mut()
            .find(|entry| entry.name().as_ref() == "a")
            .unwrap()
            .size = Some(99);
        cx.notify();
    });
    settle(cx);
    tap("directory-open", true, cx);
    view.read_with(cx, |host, _| {
        assert_eq!(
            host.opened
                .iter()
                .map(|entry| (entry.name().as_ref(), entry.size()))
                .collect::<Vec<_>>(),
            [("a", Some(10)), ("a", Some(99))]
        );
        assert_eq!(host.selected_calls, [SharedString::from("a")]);
    });
}

#[gpui::test]
fn touch_listing_keeps_all_sort_actions_in_the_phone_viewport(cx: &mut TestAppContext) {
    let (_, cx) = fixture(cx, true);
    for rem in [8., 16., 16. * 53. / 17.] {
        cx.update(|window, _| window.set_rem_size(px(rem)));
        for width in [320., 390., 402., 820.] {
            cx.simulate_resize(size(px(width), px(1180.)));
            settle(cx);
            for selector in [
                "directory-sort-Name",
                "directory-sort-Size",
                "directory-sort-Modified",
            ] {
                let bounds = cx.debug_bounds(selector).expect(selector);
                assert!(
                    bounds.left() >= px(0.) && bounds.right() <= px(width),
                    "{selector}: {width}/{rem}: {bounds:?}"
                );
                assert!(bounds.size.height >= px(48.), "{selector}: {bounds:?}");
            }
            let metadata = cx.debug_bounds("directory-metadata-a").unwrap();
            assert!(metadata.right() <= px(width), "{width}/{rem}: {metadata:?}");
        }
    }
}

#[gpui::test]
fn touch_listing_maximum_font_keeps_date_content_inside_each_phone_and_tablet_width(
    cx: &mut TestAppContext,
) {
    let (_, cx) = fixture(cx, true);
    cx.update(|window, _| window.set_rem_size(px(16. * 53. / 17.)));
    for width in [320., 390., 402., 820.] {
        cx.simulate_resize(size(px(width), px(1_180.)));
        settle(cx);
        let date = cx
            .debug_bounds("directory-modified-a")
            .expect("entry date content");
        assert!(
            date.left() >= px(0.) && date.right() <= px(width),
            "date content remains inside the {width}px viewport: {date:?}"
        );
        for selector in [
            "directory-sort-Name",
            "directory-sort-Size",
            "directory-sort-Modified",
        ] {
            let sort = cx.debug_bounds(selector).expect(selector);
            assert!(
                sort.left() >= px(0.) && sort.right() <= px(width),
                "{selector} remains reachable at {width}px: {sort:?}"
            );
        }
    }
}

#[gpui::test]
fn touch_listing_keeps_normal_metadata_as_a_compact_secondary_row(cx: &mut TestAppContext) {
    let (_, cx) = fixture(cx, true);
    for width in [390., 402., 820.] {
        cx.update(|window, _| window.set_rem_size(px(16.)));
        cx.simulate_resize(size(px(width), px(1_180.)));
        settle(cx);
        let row = cx.debug_bounds("list-item-a").expect("entry row");
        let size = cx.debug_bounds("directory-size-a").expect("entry size");
        let date = cx.debug_bounds("directory-modified-a").expect("entry date");
        assert!(
            row.size.height <= px(80.),
            "normal touch metadata stays dense at {width}px: {row:?}"
        );
        assert!(
            size.top() >= cx.debug_bounds("list-title-a").unwrap().bottom()
                && date.top() >= cx.debug_bounds("list-title-a").unwrap().bottom(),
            "metadata remains in the secondary row at {width}px: {size:?}, {date:?}"
        );
        assert!(
            size.right() <= date.left(),
            "size precedes date at {width}px: {size:?}, {date:?}"
        );
    }
}

#[gpui::test]
fn directory_rows_announce_caller_metadata_without_visual_dash_placeholders(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx, true);
    let at = jiff::Timestamp::from_second(1_700_000_000).unwrap();
    view.update(cx, |host, cx| {
        host.entries = vec![
            DirEntry::file("Caller label", 1, at)
                .size_label("42 KB")
                .modified_label("Edited by Dana"),
            DirEntry::folder("123", at).modified_label("2026-12-06"),
            DirEntry::folder("Caller folder", at)
                .size_label("12 items")
                .modified_label("Edited by Dana"),
            DirEntry::folder("", at).modified_label("No modified date"),
        ];
        cx.notify();
    });
    settle(cx);

    let tree: serde_json::Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("directory accessibility tree")
    }))
    .expect("valid accessibility JSON");
    let description = |label: &str| {
        tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == label)
            .expect("directory row")["aria"]["description"]
            .as_str()
            .expect("row metadata description")
            .to_owned()
    };
    assert_eq!(description("Caller label"), "42 KB, Edited by Dana");
    assert_eq!(
        description("123"),
        "2026-12-06",
        "folders omit the visual dash from VoiceOver metadata"
    );
    assert_eq!(
        description("Caller folder"),
        "12 items, Edited by Dana",
        "folders retain an explicit caller size label in VoiceOver metadata"
    );
    assert_eq!(
        description(""),
        "No modified date",
        "blank caller labels retain their nonempty metadata description"
    );
}

#[gpui::test]
fn caller_glyphs_keep_directory_rows_contained_and_name_the_custom_path(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init_for_tests(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (_, cx) = cx.add_window_view(|_, _| GlyphHost);
    cx.simulate_resize(size(px(390.), px(844.)));
    settle(cx);

    let row = cx.debug_bounds("list-item-README").expect("directory row");
    let glyph = cx
        .debug_bounds("directory-glyph-README")
        .expect("caller glyph");
    assert!(
        glyph.left() >= row.left()
            && glyph.right() <= row.right()
            && glyph.top() >= row.top()
            && glyph.bottom() <= row.bottom(),
        "caller glyph stays inside its row: {glyph:?}, {row:?}"
    );
    let tree: serde_json::Value = serde_json::from_str(&cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("directory accessibility tree")
    }))
    .expect("valid accessibility JSON");
    assert!(
        tree["nodes"].as_object().unwrap().values().any(|node| {
            node["aria"]["role"] == "Button" && node["aria"]["label"] == "⌂ Home"
        })
    );
    assert!(
        tree["nodes"].as_object().unwrap().values().any(|node| {
            node["aria"]["role"] == "ListItem" && node["aria"]["label"] == "README"
        })
    );
}

#[gpui::test]
fn touch_listing_wraps_wide_metadata_at_maximum_font_without_escaping_phone_width(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx, true);
    view.update(cx, |host, cx| {
        host.entries = vec![DirEntry::file(
            "wide-metadata.bin",
            u64::MAX,
            jiff::Timestamp::from_second(1_700_000_000).unwrap(),
        )];
        cx.notify();
    });
    cx.update(|window, _| window.set_rem_size(px(16. * 53. / 17.)));
    cx.simulate_resize(size(px(320.), px(1_180.)));
    settle(cx);
    let row = cx
        .debug_bounds("list-item-wide-metadata.bin")
        .expect("wide entry row");
    let metadata = cx
        .debug_bounds("directory-metadata-wide-metadata.bin")
        .expect("wide metadata");
    let size = cx
        .debug_bounds("directory-size-wide-metadata.bin")
        .expect("wide entry size");
    let date = cx
        .debug_bounds("directory-modified-wide-metadata.bin")
        .expect("wide entry date");
    for (label, bounds) in [
        ("row", row),
        ("metadata", metadata),
        ("size", size),
        ("date", date),
    ] {
        assert!(
            bounds.left() >= px(0.) && bounds.right() <= px(320.),
            "{label} remains contained at 320px maximum font: {bounds:?}"
        );
    }
    assert!(
        date.top() >= size.bottom(),
        "wide metadata wraps instead of overlapping: {size:?}, {date:?}"
    );
}

#[gpui::test]
fn touch_listing_keeps_name_size_and_modified_sorts_working(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx, true);
    view.update(cx, |host, cx| {
        host.entries = vec![
            DirEntry::file("a", 20, jiff::Timestamp::from_second(20).unwrap()),
            DirEntry::file("b", 10, jiff::Timestamp::from_second(10).unwrap()),
        ];
        cx.notify();
    });
    settle(cx);
    for (selector, first) in [
        ("directory-sort-Size", "directory-entry-b"),
        ("directory-sort-Name", "directory-entry-a"),
        ("directory-sort-Modified", "directory-entry-b"),
    ] {
        tap(selector, true, cx);
        let a = cx.debug_bounds("directory-entry-a").unwrap();
        let b = cx.debug_bounds("directory-entry-b").unwrap();
        assert_eq!(
            a.top() < b.top(),
            first == "directory-entry-a",
            "{selector}"
        );
    }
    view.read_with(cx, |host, _| {
        assert!(host.selected_calls.is_empty());
        assert!(host.opened.is_empty());
    });
}

#[path = "touch_tests_extra.rs"]
mod extra;
