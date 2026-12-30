use gpui::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div,
    px, size,
};

use super::super::{NavGroup, NavItem};
use super::setup;
use crate::{
    buttons::{ButtonVariant, IconButton},
    primitives::IconName,
    theme::ControlSize,
};

struct NestedNavView {
    panels_open: bool,
    sales_open: bool,
    action_clicks: usize,
    sub_action_clicks: usize,
    folded: bool,
}

impl Render for NestedNavView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view_toggle = cx.entity();
        let view_sub_toggle = cx.entity();
        let view_action = cx.entity();
        let view_sub_action = cx.entity();
        let folded = self.folded;
        div().w(px(240.0)).p_2().child(
            NavGroup::new("panels", "Panels", self.panels_open)
                .count("2")
                .folded(folded)
                .action(
                    IconButton::new("new-folder", IconName::FolderPlus)
                        .debug_selector(|| "test-new-folder".into())
                        .size(ControlSize::Sm)
                        .variant(ButtonVariant::Ghost)
                        .on_click(move |_, _, cx| {
                            view_action.update(cx, |state, cx| {
                                state.action_clicks += 1;
                                cx.notify();
                            });
                        }),
                )
                .on_toggle(move |open, _, cx| {
                    view_toggle.update(cx, |state, cx| {
                        state.panels_open = open;
                        cx.notify();
                    });
                })
                .child(
                    NavGroup::new("sales", "Sales Folder", self.sales_open)
                        .count("1")
                        .nested(true)
                        .folded(folded)
                        .action(
                            IconButton::new("share-sales", IconName::Share2)
                                .debug_selector(|| "test-share-sales".into())
                                .size(ControlSize::Sm)
                                .variant(ButtonVariant::Ghost)
                                .on_click(move |_, _, cx| {
                                    view_sub_action.update(cx, |state, cx| {
                                        state.sub_action_clicks += 1;
                                        cx.notify();
                                    });
                                }),
                        )
                        .on_toggle(move |open, _, cx| {
                            view_sub_toggle.update(cx, |state, cx| {
                                state.sales_open = open;
                                cx.notify();
                            });
                        })
                        .child(
                            NavItem::new("pipeline", IconName::FileText, "Pipeline Panel")
                                .folded(folded),
                        ),
                ),
        )
    }
}

#[gpui::test]
fn nav_group_supports_nested_subgroup_and_non_toggling_header_actions(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| NestedNavView {
        panels_open: true,
        sales_open: true,
        action_clicks: 0,
        sub_action_clicks: 0,
        folded: false,
    });
    cx.simulate_resize(size(px(320.0), px(480.0)));
    cx.run_until_parked();

    let subgroup = cx
        .debug_bounds("nav-subgroup")
        .expect("nested subgroup draws");
    let new_folder = cx
        .debug_bounds("test-new-folder")
        .expect("group header action draws");
    let share_sales = cx
        .debug_bounds("test-share-sales")
        .expect("subgroup header action draws");
    assert!(subgroup.left() > px(8.0), "nested subgroup should indent");
    assert!(new_folder.size.width > px(0.0));
    assert!(share_sales.size.width > px(0.0));

    // Clicking the parent group header action triggers only the action, without toggling the group.
    cx.simulate_click(new_folder.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.action_clicks), 1);
    assert!(view.read_with(cx, |v, _| v.panels_open));

    // Clicking the nested subgroup header action triggers only the subgroup action, without toggling.
    cx.simulate_click(share_sales.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.sub_action_clicks), 1);
    assert!(view.read_with(cx, |v, _| v.sales_open));
    assert!(view.read_with(cx, |v, _| v.panels_open));

    // Clicking the nested subgroup title toggles only the subgroup open/closed.
    let sub_title = cx
        .debug_bounds("nav-group-title")
        .expect("subgroup title draws");
    cx.simulate_click(sub_title.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.sales_open));
    assert!(view.read_with(cx, |v, _| v.panels_open));

    // Folded rail mode hides group headers and nested chrome cleanly.
    view.update(cx, |v, cx| {
        v.panels_open = true;
        v.sales_open = true;
        v.folded = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("nav-group-title").is_none());
    assert!(cx.debug_bounds("nav-subgroup").is_none());
}
