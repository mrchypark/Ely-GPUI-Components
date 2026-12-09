use std::collections::BTreeSet;

use gpui::{
    Context, FocusHandle, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::{press, settle};
use crate::{
    menus::{ContextMenu, Menu, MenuItem, MenuSelection, SplitButton},
    primitives::FocusScope,
};

struct Hosts {
    root: FocusHandle,
    disabled: bool,
    manual: bool,
    primary_calls: usize,
    menu_calls: usize,
}

struct SelectionProbe {
    seed: BTreeSet<String>,
    selection: Option<MenuSelection>,
}

impl Render for SelectionProbe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.selection = Some(MenuSelection::seeded(
            "menu-selection",
            self.seed.clone(),
            window,
            cx,
        ));
        div()
    }
}

impl Render for Hosts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        let menu = Menu::new().item(MenuItem::new("Menu action").on_click(move |_, cx| {
            owner.update(cx, |view, _| view.menu_calls += 1);
        }));
        let split_owner = cx.entity();
        div().size_full().child(
            FocusScope::new(&self.root)
                .size_full()
                .child(
                    SplitButton::new("split", "Primary", menu.clone())
                        .disabled(self.disabled)
                        .on_click(move |_, _, cx| {
                            split_owner.update(cx, |view, _| view.primary_calls += 1)
                        }),
                )
                .child(
                    ContextMenu::new("context", menu)
                        .disabled(self.disabled)
                        .manual(self.manual.then_some((1, point(px(40.), px(40.)))))
                        .child(div().w(px(100.)).h(px(40.))),
                ),
        )
    }
}

fn settle_hosts(cx: &mut VisualTestContext) {
    settle(cx);
}

#[gpui::test]
fn disabled_split_and_context_hosts_do_not_open_or_run(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let (view, vcx) = cx.add_window_view(|_, cx| Hosts {
        root: cx.focus_handle(),
        disabled: true,
        manual: true,
        primary_calls: 0,
        menu_calls: 0,
    });
    settle_hosts(vcx);
    vcx.update(|window, cx| {
        window.activate_window();
        window.focus_next(cx);
    });
    press("enter", vcx);
    vcx.update(|window, cx| window.focus_next(cx));
    press("enter", vcx);
    assert!(vcx.debug_bounds("menu-row-Menu action").is_none());
    assert_eq!(
        view.read_with(vcx, |view, _| (view.primary_calls, view.menu_calls)),
        (0, 0)
    );

    view.update(vcx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    settle_hosts(vcx);
    let row = vcx.debug_bounds("menu-row-Menu action").unwrap();
    vcx.simulate_click(row.center(), Modifiers::none());
    vcx.run_until_parked();
    assert_eq!(
        view.read_with(vcx, |view, _| (view.primary_calls, view.menu_calls)),
        (0, 1)
    );

    view.update(vcx, |view, cx| {
        view.disabled = true;
        view.manual = false;
        cx.notify();
    });
    settle_hosts(vcx);
    view.update(vcx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    settle_hosts(vcx);
    vcx.update(|window, cx| {
        window.activate_window();
        window.focus_next(cx);
    });
    press("enter", vcx);
    vcx.update(|window, cx| window.focus_next(cx));
    press("enter", vcx);
    let row = vcx.debug_bounds("menu-row-Menu action").unwrap();
    vcx.simulate_click(row.center(), Modifiers::none());
    vcx.run_until_parked();
    assert_eq!(
        view.read_with(vcx, |view, _| (view.primary_calls, view.menu_calls)),
        (1, 2)
    );
}

#[gpui::test]
fn seeded_menu_selection_resets_only_when_the_caller_seed_changes(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let (probe, vcx) = cx.add_window_view(|_, _| SelectionProbe {
        seed: BTreeSet::from(["pinned".into()]),
        selection: None,
    });
    settle_hosts(vcx);

    let selection = probe.read_with(vcx, |probe, _| probe.selection.clone().unwrap());
    vcx.update(|_, cx| selection.toggle("grid".into(), cx));
    probe.update(vcx, |_, cx| cx.notify());
    settle_hosts(vcx);
    let selection = probe.read_with(vcx, |probe, _| probe.selection.clone().unwrap());
    vcx.update(|_, cx| {
        assert!(selection.contains("pinned", cx));
        assert!(selection.contains("grid", cx));
    });

    probe.update(vcx, |probe, cx| {
        probe.seed = BTreeSet::from(["compact".into()]);
        cx.notify();
    });
    settle_hosts(vcx);
    let selection = probe.read_with(vcx, |probe, _| probe.selection.clone().unwrap());
    vcx.update(|_, cx| {
        assert!(!selection.contains("pinned", cx));
        assert!(!selection.contains("grid", cx));
        assert!(selection.contains("compact", cx));
    });

    vcx.update(|_, cx| {
        selection.select(
            "root/@density:",
            "root/@density:root/comfortable#0".into(),
            cx,
        );
        selection.select(
            "root/nested/@density:",
            "root/nested/@density:root/nested/compact#0".into(),
            cx,
        );
        selection.select("root/@density:", "root/@density:root/compact#0".into(), cx);
    });
    vcx.update(|_, cx| {
        assert!(selection.contains("root/@density:root/compact#0", cx));
        assert!(selection.contains("root/nested/@density:root/nested/compact#0", cx));
    });
}
