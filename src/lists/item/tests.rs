use super::ListItem;
use crate::theme::Theme;
use gpui::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

const TITLE: &str = "Grace Hopper drafts for the compiler architecture review";
const DESCRIPTION: &str =
    "A detailed description remains visible when this touch row uses large text.";

struct Host {
    disabled: bool,
    clicks: usize,
}

struct FilenameHost;

impl Render for FilenameHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(160.))
            .child(ListItem::new("filename", "Budget.numbers").wrap_text(true))
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        div().w_full().child(
            ListItem::new("wrapped-item", TITLE)
                .wrap_text(true)
                .description(DESCRIPTION)
                .leading(
                    div()
                        .id("item-leading")
                        .debug_selector(|| "item-leading".into())
                        .size(px(24.)),
                )
                .trailing("09:41  •  Synced")
                .disabled(self.disabled)
                .on_click(move |_, _, cx| {
                    owner.update(cx, |host, _| host.clicks += 1);
                }),
        )
    }
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
    }
    cx.run_until_parked();
}

fn fixture(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(|cx| {
        crate::init_for_tests(cx);
        Theme::update(cx, |theme| {
            theme.touch_mode = true;
            theme.reduced_motion = true;
        });
    });
    let (view, cx) = cx.add_window_view(|_, _| Host {
        disabled: false,
        clicks: 0,
    });
    (view, cx)
}

fn contained(inner: gpui::Bounds<gpui::Pixels>, outer: gpui::Bounds<gpui::Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.right() <= outer.right()
        && inner.top() >= outer.top()
        && inner.bottom() <= outer.bottom()
}

#[gpui::test]
fn wrapped_touch_copy_keeps_trailing_metadata_below_at_large_font_without_overlap(
    cx: &mut TestAppContext,
) {
    let (_, cx) = fixture(cx);
    for (width, rem_scale) in [
        (320., 1.0),
        (402., 1.0),
        (320., 53. / 17.),
        (402., 53. / 17.),
    ] {
        cx.update(|window, cx| {
            Theme::update(cx, |theme| theme.font_scale = 1.0);
            window.set_rem_size(px(16. * rem_scale));
        });
        cx.simulate_resize(size(px(width), px(1_180.)));
        settle(cx);

        let row = cx
            .debug_bounds("list-item-Grace Hopper drafts for the compiler architecture review")
            .expect("row");
        let leading = cx.debug_bounds("item-leading").expect("leading glyph");
        let title = cx
            .debug_bounds("list-title-Grace Hopper drafts for the compiler architecture review")
            .expect("wrapped title");
        let description = cx
            .debug_bounds("item-description-A detailed description remains visible when this touch row uses large text.")
            .expect("wrapped description");
        let trailing = cx
            .debug_bounds("list-trailing-Grace Hopper drafts for the compiler architecture review")
            .expect("trailing metadata");
        for (label, bounds) in [
            ("leading", leading),
            ("title", title),
            ("description", description),
            ("trailing", trailing),
        ] {
            assert!(
                contained(bounds, row),
                "{label} stays inside {width}px: {bounds:?}, {row:?}"
            );
        }
        assert!(
            title.left() >= leading.right(),
            "copy retains usable width beside its leading glyph: {leading:?}, {title:?}"
        );
        assert!(
            title.size.width > px(24.),
            "copy retains usable width at {width}px: {title:?}"
        );
        assert!(
            title.bottom() <= description.top(),
            "title and description do not overlap: {title:?}, {description:?}"
        );
        if rem_scale > 1.0 {
            assert!(
                description.bottom() <= trailing.top(),
                "large-font trailing metadata stacks after copy: {description:?}, {trailing:?}"
            );
            assert!(
                title.size.height > px(16. * rem_scale),
                "large-font title uses more than one natural text line: {title:?}"
            );
        } else {
            assert!(
                title.right() <= trailing.left(),
                "normal-scale trailing metadata remains beside, not over copy: {title:?}, {trailing:?}"
            );
        }
    }
}

#[gpui::test]
fn disabled_wrapped_touch_row_is_inert(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |host, cx| {
        host.disabled = true;
        cx.notify();
    });
    cx.simulate_resize(size(px(320.), px(1_180.)));
    settle(cx);
    let row = cx
        .debug_bounds("list-item-Grace Hopper drafts for the compiler architecture review")
        .expect("disabled row");
    cx.simulate_click(row.center(), gpui::Modifiers::none());
    settle(cx);
    view.read_with(cx, |host, _| assert_eq!(host.clicks, 0));
}

#[gpui::test]
fn a_filename_never_wraps_inside_its_extension(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init_for_tests(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (_, cx) = cx.add_window_view(|window, _| {
        window.set_rem_size(px(16. * 53. / 17.));
        FilenameHost
    });
    cx.simulate_resize(size(px(160.), px(360.)));
    settle(cx);
    let title = cx
        .debug_bounds("list-title-Budget.numbers")
        .expect("filename title");
    assert!(
        title.size.height < px(16. * 53. / 17. * 2.),
        "the filename stays on one ellipsized line instead of splitting its extension: {title:?}"
    );
}
