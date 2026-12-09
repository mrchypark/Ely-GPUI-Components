use gpui::{
    Context, Entity, InteractiveElement, IntoElement, Modifiers, ParentElement, Render,
    ScrollDelta, ScrollEvent, ScrollHandle, StatefulInteractiveElement, Styled, TestAppContext,
    TouchPhase, VisualTestContext, Window, div, point, px, size,
};

use super::{settle, setup, then};
use crate::{
    files::{FileExplorer, FileView},
    lists::DirEntry,
    theme::Theme,
};

const LABELS: [&str; 4] = [
    "Documents with a full readable caller name",
    "Research",
    "Archive",
    "Atrium",
];

struct ColumnsHost {
    outer: ScrollHandle,
}

impl Render for ColumnsHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let root = vec![DirEntry::folder("Projects", then())];
        let here = LABELS
            .into_iter()
            .map(|name| DirEntry::folder(name, then()))
            .chain((0..32).map(|ix| {
                DirEntry::file(
                    format!("File row {ix} that needs a vertical scroll"),
                    10,
                    then(),
                )
            }))
            .collect::<Vec<_>>();
        let explorer = FileExplorer::new(
            "columns-explorer",
            ["Home", "Projects"],
            [root, here],
            FileView::Columns,
        );
        div()
            .id("columns-outer")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.outer)
            .child(div().h(px(960.)).w_full().child(explorer))
    }
}

fn fixture(cx: &mut TestAppContext) -> (Entity<ColumnsHost>, &mut VisualTestContext) {
    setup(cx);
    cx.update(|cx| Theme::update(cx, |theme| theme.touch_mode = true));
    let (host, cx) = cx.add_window_view(|_, _| ColumnsHost {
        outer: ScrollHandle::new(),
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    (host, cx)
}

fn contains(outer: gpui::Bounds<gpui::Pixels>, inner: gpui::Bounds<gpui::Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.right() <= outer.right()
        && inner.top() >= outer.top()
        && inner.bottom() <= outer.bottom()
}

#[gpui::test]
fn touch_columns_wrap_full_folder_names_inside_the_revealed_phone_column(cx: &mut TestAppContext) {
    let (_, cx) = fixture(cx);
    for (width, rem_scale) in [(320., 1.), (402., 1.), (320., 53. / 17.), (402., 53. / 17.)] {
        cx.update(|window, cx| {
            Theme::update(cx, |theme| theme.font_scale = 1.);
            window.set_rem_size(px(16. * rem_scale));
        });
        cx.simulate_resize(size(px(width), px(1_180.)));
        settle(cx);

        let columns = cx.debug_bounds("file-columns").expect("columns");
        let level = cx
            .debug_bounds("file-columns-level-1")
            .expect("deepest column");
        assert!(
            level.left() >= columns.left()
                && level.right() <= columns.right() + px(1.)
                && level.top() >= columns.top()
                && level.bottom() <= columns.bottom(),
            "{width}px/{rem_scale}: {level:?}, {columns:?}"
        );
        for (name, row_selector, title_selector) in [
            (
                "Documents with a full readable caller name",
                "list-item-Documents with a full readable caller name",
                "list-title-Documents with a full readable caller name",
            ),
            ("Research", "list-item-Research", "list-title-Research"),
            ("Archive", "list-item-Archive", "list-title-Archive"),
            ("Atrium", "list-item-Atrium", "list-title-Atrium"),
        ] {
            let row = cx.debug_bounds(row_selector).expect("folder row");
            let title = cx.debug_bounds(title_selector).expect("folder title");
            assert!(contains(level, row), "{name} row: {row:?}, {level:?}");
            assert!(contains(row, title), "{name} title: {title:?}, {row:?}");
            assert!(
                title.size.width > px(24.),
                "{name} retains readable width: {title:?}"
            );
            if rem_scale > 1. && name.starts_with("Documents") {
                assert!(
                    title.size.height > px(13. * rem_scale * 1.4 * 1.5),
                    "{name} wraps instead of truncating: {title:?}"
                );
            }
        }
    }
}

#[gpui::test]
fn touch_columns_keep_vertical_row_scroll_inside_the_horizontal_columns_view(
    cx: &mut TestAppContext,
) {
    let (host, cx) = fixture(cx);
    cx.simulate_resize(size(px(320.), px(480.)));
    settle(cx);

    let level = cx
        .debug_bounds("file-columns-level-1")
        .expect("deepest column");
    let selector = "list-item-File row 31 that needs a vertical scroll";
    let before = cx.debug_bounds(selector).expect("last row");
    let outer = host.read_with(cx, |host, _| host.outer.offset());
    cx.simulate_event(ScrollEvent {
        position: point(level.center().x, level.bottom() - px(12.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-600.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    settle(cx);

    let after = cx.debug_bounds(selector).expect("last row after scroll");
    assert_eq!(host.read_with(cx, |host, _| host.outer.offset()), outer);
    assert!(
        after.top() < before.top(),
        "the column scrolls its own rows"
    );
    for distance in [-50_000., -100., 50_000., 100.] {
        cx.simulate_event(ScrollEvent {
            position: point(level.center().x, level.bottom() - px(12.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(distance))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Started,
            source: gpui::ScrollSource::Touch,
        });
        settle(cx);
        assert_eq!(
            host.read_with(cx, |host, _| host.outer.offset()),
            outer,
            "the inner list owns vertical input at both boundaries"
        );
    }
}

#[gpui::test]
fn touch_columns_route_horizontal_pan_past_the_inner_vertical_list(cx: &mut TestAppContext) {
    let (host, cx) = fixture(cx);
    cx.simulate_resize(size(px(320.), px(480.)));
    settle(cx);
    let level = cx
        .debug_bounds("file-columns-level-1")
        .expect("deepest column");
    let position = point(level.center().x, level.bottom() - px(12.));
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-120.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Started,
        source: gpui::ScrollSource::Touch,
    });
    settle(cx);
    let row = cx
        .debug_bounds("list-item-File row 31 that needs a vertical scroll")
        .expect("row");
    let level = cx
        .debug_bounds("file-columns-level-1")
        .expect("deepest column");
    let outer = host.read_with(cx, |host, _| host.outer.offset());
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(100.), px(0.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Started,
        source: gpui::ScrollSource::Touch,
    });
    settle(cx);
    let after_row = cx
        .debug_bounds("list-item-File row 31 that needs a vertical scroll")
        .expect("row");
    let after_level = cx
        .debug_bounds("file-columns-level-1")
        .expect("deepest column");
    assert!(
        after_level.left() > level.left(),
        "the columns move horizontally"
    );
    assert_eq!(
        after_row.top() - after_level.top(),
        row.top() - level.top(),
        "a horizontal pan must not move the inner rows vertically"
    );
    assert_eq!(host.read_with(cx, |host, _| host.outer.offset()), outer);
}
