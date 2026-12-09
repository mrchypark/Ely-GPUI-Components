use gpui::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, TextRun,
    Window, div, point, px, rems, size,
};

use super::{DataTable, Row, settle};
use crate::{
    tables::{Cell, Column},
    theme::{ActiveTheme, AvatarSize, TextSize, Theme},
};

struct Fitted {
    explicit: bool,
}

struct CallerName;

struct ColumnTools;

struct Reachable;

struct VirtualReachable;

impl Render for Reachable {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(402.)).child(
            DataTable::new(
                "reachable",
                [
                    Column::new("title", "Title").width(rems(7.)),
                    Column::new("owner", "Owner").width(rems(7.)),
                    Column::new("city", "City").width(rems(7.)),
                ],
            )
            .rows(vec![Row::new(
                "project",
                [
                    Cell::Text("Project title".into()),
                    Cell::Text("Barbara Liskov".into()),
                    Cell::Text("Cambridge".into()),
                ],
            )]),
        )
    }
}

impl Render for VirtualReachable {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        DataTable::new(
            "virtual-reachable",
            [
                Column::new("title", "Title").width(rems(7.)),
                Column::new("owner", "Owner").width(rems(7.)),
                Column::new("city", "City").width(rems(7.)),
            ],
        )
        .rows(
            (0..40)
                .map(|row| {
                    Row::new(
                        format!("row-{row}"),
                        [
                            Cell::Text(format!("Project {row}").into()),
                            Cell::Text("Barbara Liskov".into()),
                            Cell::Text("Cambridge".into()),
                        ],
                    )
                })
                .collect::<Vec<_>>(),
        )
        .virtualized()
        .w_full()
        .h(px(240.))
    }
}

impl Render for ColumnTools {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        DataTable::new(
            "column-tools-width",
            [Column::new("name", "Name"), Column::new("status", "Status")],
        )
        .rows(vec![Row::new(
            "row",
            [Cell::Text("Ada".into()), Cell::Text("Ready".into())],
        )])
        .w_full()
    }
}

impl Render for CallerName {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        DataTable::new(
            "caller-name",
            [Column::new("name", "Name"), Column::new("status", "Status")],
        )
        .rows(vec![Row::new(
            "alice",
            [
                Cell::Text("Caller Alice".into()),
                Cell::Text("Ready".into()),
            ],
        )])
        .fit_content(true)
    }
}

impl Render for Fitted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let person = Column::new("person", "Person").width(rems(5.0));
        let person = if self.explicit {
            person
        } else {
            Column::new("person", "Person")
        };
        DataTable::new("fit", [person, Column::new("total", "Total")])
            .rows(vec![Row::new(
                "r",
                [
                    Cell::PersonWithInitials {
                        name: "Alexandria Catherine Montgomery".into(),
                        initials: "ACM".into(),
                    },
                    Cell::Number(12.5),
                ],
            )])
            .footer_cells(vec!["Footer total".into(), "Summary".into()])
            .fit_content(true)
            .w_full()
    }
}

#[gpui::test]
fn fit_content_keeps_person_and_footer_cells_wide_enough_at_phone_widths(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|_, _| Fitted { explicit: false });
    for (width, scale) in [(320., 1.), (402., 1.), (320., 53. / 17.), (402., 53. / 17.)] {
        cx.update(|window, _| window.set_rem_size(px(16. * scale)));
        cx.simulate_resize(size(px(width), px(900.)));
        settle(cx);
        let person = cx.debug_bounds("table-cell r person").expect("person cell");
        let footer = cx.debug_bounds("table-footer person").expect("footer cell");
        let required = cx.update(|window, cx| {
            let name = "Alexandria Catherine Montgomery";
            let style = window.text_style();
            let rem = window.rem_size();
            let run = TextRun {
                len: name.len(),
                font: style.font(),
                color: style.color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let label = window
                .text_system()
                .shape_line(
                    name.into(),
                    cx.theme().text_size(TextSize::Sm).to_pixels(rem),
                    &[run],
                    None,
                )
                .width;
            label
                + cx.theme().avatar_size(AvatarSize::Xs).to_pixels(rem)
                + rems(2.0).to_pixels(rem)
                + px(2.)
        });
        assert!(
            person.size.width >= required,
            "complete name, avatar and cell chrome must fit at {width}/{scale}: {person:?}, required {required:?}"
        );
        assert!(
            footer.size.width >= person.size.width,
            "{width}/{scale}: {footer:?}, {person:?}"
        );
    }
}

#[gpui::test]
fn fit_content_keeps_caller_text_unelided_after_layout_snapping(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|_, _| CallerName);
    cx.update(|window, _| window.set_rem_size(px(16. * 53. / 17.)));
    cx.simulate_resize(size(px(402.), px(900.)));
    settle(cx);

    let name = cx.debug_bounds("table-cell alice name").expect("name cell");
    let line = cx.update(|window, cx| {
        let style = window.text_style();
        let run = TextRun {
            len: "Caller Alice".len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(
                "Caller Alice".into(),
                cx.theme()
                    .text_size(TextSize::Sm)
                    .to_pixels(window.rem_size()),
                &[run],
                None,
            )
            .width
    });
    let content = name.size.width - rems(1.5).to_pixels(px(16. * 53. / 17.)) - px(2.);
    assert!(
        content >= line,
        "Caller Alice must reach Ellipsis without clipping: content {content:?}, line {line:?}"
    );
}

#[gpui::test]
fn fit_content_does_not_override_an_explicit_column_width(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|_, _| Fitted { explicit: true });
    cx.update(|window, _| window.set_rem_size(px(16.)));
    cx.simulate_resize(size(px(402.), px(900.)));
    settle(cx);
    assert_eq!(
        cx.debug_bounds("table-cell r person")
            .expect("person cell")
            .size
            .width,
        px(80.)
    );
}

#[gpui::test]
fn adjust_columns_fills_phone_width_without_clipping_at_maximum_font(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (_, cx) = cx.add_window_view(|_, _| ColumnTools);
    for width in [320., 402.] {
        cx.update(|window, _| window.set_rem_size(px(16. * 53. / 17.)));
        cx.simulate_resize(size(px(width), px(900.)));
        settle(cx);
        let toggle = cx
            .debug_bounds("table-columns-toggle")
            .expect("adjust columns toggle");
        let label = cx
            .debug_bounds("full-width-button-label")
            .expect("adjust columns label");
        assert!(
            label.left() >= toggle.left()
                && label.right() <= toggle.right()
                && label.top() >= toggle.top()
                && label.bottom() <= toggle.bottom(),
            "label fits toggle at {width}: {label:?}, {toggle:?}"
        );
        assert!(
            toggle.size.height >= label.size.height && toggle.size.height >= px(48.),
            "toggle has room for its full label at {width}: {toggle:?}, {label:?}"
        );
        cx.simulate_click(toggle.center(), Modifiers::none());
        settle(cx);
        assert!(
            cx.debug_bounds("table-column-Previous").is_some(),
            "toggle remains operable at {width}"
        );
        cx.simulate_click(toggle.center(), Modifiers::none());
        settle(cx);
    }
}

#[gpui::test]
fn configured_columns_remain_reachable_through_the_phone_table_viewport(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|window, _| {
        window.set_rem_size(px(16. * 53. / 17.));
        Reachable
    });
    cx.simulate_resize(size(px(402.), px(900.)));
    settle(cx);

    let viewport = cx
        .debug_bounds("table-sideways")
        .expect("sideways viewport");
    let last = cx
        .debug_bounds("table-head city")
        .expect("last configured header");
    assert!(
        last.right() > viewport.right(),
        "the constrained viewport overflows horizontally: {viewport:?}, {last:?}"
    );
    cx.simulate_event(gpui::ScrollEvent {
        position: viewport.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(-10_000.), px(0.))),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        source: Default::default(),
    });
    settle(cx);
    let last = cx
        .debug_bounds("table-head city")
        .expect("last configured header after scrolling");
    assert!(
        last.left() >= viewport.left() && last.right() <= viewport.right(),
        "the final header is reachable at maximum font: {last:?}, {viewport:?}"
    );
}

#[gpui::test]
fn virtual_table_reaches_the_final_row_at_maximum_text(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (_, cx) = cx.add_window_view(|window, _| {
        window.set_rem_size(px(16. * 53. / 17.));
        VirtualReachable
    });
    cx.simulate_resize(size(px(402.), px(900.)));
    settle(cx);

    let viewport = cx
        .debug_bounds("table-sideways")
        .expect("virtual table viewport");
    cx.simulate_event(gpui::ScrollEvent {
        position: viewport.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-10_000.))),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        source: Default::default(),
    });
    settle(cx);

    let last = cx
        .debug_bounds("table-row row-39")
        .expect("the final virtual row after scrolling");
    assert!(
        last.top() >= viewport.top() && last.bottom() <= viewport.bottom(),
        "the final row stays inside the caller viewport: {last:?}, {viewport:?}"
    );
}
