use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px, size,
};

use super::{settle, setup, then};
use crate::{
    files::{FileExplorer, FileView},
    lists::DirEntry,
    theme::Theme,
};

struct HeaderExplorer;

impl Render for HeaderExplorer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let entries = (0..9)
            .map(|ix| DirEntry::file(format!("Document {ix}.txt"), 10, then()))
            .collect::<Vec<_>>();
        div().w_full().child(FileExplorer::new(
            "header-explorer",
            ["Home"],
            [entries],
            FileView::List,
        ))
    }
}

fn contains(outer: gpui::Bounds<gpui::Pixels>, inner: gpui::Bounds<gpui::Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.right() <= outer.right()
        && inner.top() >= outer.top()
        && inner.bottom() <= outer.bottom()
}

fn overlaps(one: gpui::Bounds<gpui::Pixels>, other: gpui::Bounds<gpui::Pixels>) -> bool {
    one.left() < other.right()
        && other.left() < one.right()
        && one.top() < other.bottom()
        && other.top() < one.bottom()
}

#[gpui::test]
fn explorer_header_wraps_inside_phone_widths_at_default_and_maximum_font(cx: &mut TestAppContext) {
    setup(cx);
    for (width, rem) in [
        (320., px(16.)),
        (402., px(16.)),
        (320., px(16. * 53. / 17.)),
        (402., px(16. * 53. / 17.)),
    ] {
        cx.update(|cx| {
            Theme::update(cx, |theme| {
                theme.touch_mode = true;
                theme.font_scale = 1.0;
            });
        });
        let (_, cx) = cx.add_window_view(move |window, _| {
            window.set_rem_size(rem);
            HeaderExplorer
        });
        cx.simulate_resize(size(px(width), px(844.)));
        settle(cx);

        let header = cx.debug_bounds("file-explorer-header").expect("header");
        let meta = cx
            .debug_bounds("file-explorer-meta")
            .expect("title and count");
        let title = cx.debug_bounds("file-explorer-title").expect("title");
        let count = cx.debug_bounds("file-explorer-count").expect("count");
        let switch = cx
            .debug_bounds("file-explorer-view-switch")
            .expect("view switch");
        for (label, selector) in [
            ("List", "segment-label list"),
            ("Icons", "segment-label icons"),
            ("Columns", "segment-label columns"),
        ] {
            assert!(
                cx.debug_bounds(selector).is_some(),
                "the {label} mode keeps its visible label at {width}/{rem:?}"
            );
        }
        for (name, bounds) in [("title", title), ("count", count), ("switch", switch)] {
            assert!(
                contains(header, bounds),
                "{name} at {width}/{rem:?}: {bounds:?}, {header:?}"
            );
        }
        assert!(
            !overlaps(title, count),
            "title/count at {width}/{rem:?}: {title:?}, {count:?}"
        );
        assert!(
            switch.top() >= meta.bottom(),
            "switch follows text at {width}/{rem:?}: {meta:?}, {switch:?}"
        );
    }
}
