use std::{cell::Cell, rc::Rc};

use gpui::{
    Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext, Window, canvas,
    div, px,
};
use serde_json::Value;

use super::settle;
use crate::{
    chat::{SuggestionChips, WelcomeScreen},
    primitives::IconName,
    theme::Theme,
};

struct Chips {
    disabled: bool,
    picked: Rc<Cell<usize>>,
}

impl Render for Chips {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        div().child(
            SuggestionChips::new(
                "chips",
                [
                    ("Summarize", IconName::Sparkles),
                    ("Explain", IconName::Sparkles),
                ],
                move |_, _, _| picked.set(picked.get() + 1),
            )
            .disabled(self.disabled),
        )
    }
}

#[gpui::test]
fn disabled_suggestion_chips_remain_visible_ax_disabled_and_inert(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let picked = Rc::new(Cell::new(0));
    let seen = picked.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Chips {
        disabled: true,
        picked: seen,
    });
    settle(cx);

    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("a tree was captured")),
    )
    .expect("accessibility tree JSON");
    let chips: Vec<_> = tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .filter(|node| node["aria"]["label"] == "Summarize" || node["aria"]["label"] == "Explain")
        .map(|node| {
            (
                node["accesskit_id"]
                    .as_str()
                    .expect("suggestion node ID")
                    .parse::<u64>()
                    .expect("numeric suggestion node ID"),
                node["aria"]["description"] == "Unavailable",
                node["aria"]["on_action"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(chips.len(), 2, "disabled chips remain visible: {tree}");
    assert!(
        chips.iter().all(|(_, disabled, actions)| {
            *disabled
                && !actions
                    .iter()
                    .any(|action| action == "Click" || action == "Focus")
        }),
        "disabled suggestion semantics: {chips:?}"
    );
    assert!(!chips.is_empty());
    assert!(chips.iter().all(|(_, disabled, actions)| {
        *disabled && !actions.iter().any(|a| a == "Click" || a == "Focus")
    }));
    cx.run_until_parked();
    assert_eq!(
        picked.get(),
        0,
        "disabled suggestions must ignore accessibility Click"
    );
}

/// A welcome screen of `height` over a tall body, noting where its first child sits.
struct Welcome {
    height: Pixels,
    top: Rc<Cell<Pixels>>,
}

impl Render for Welcome {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let top = self.top.clone();
        div().w(px(600.0)).h(self.height).child(
            WelcomeScreen::new("welcome", 9)
                .child(
                    canvas(move |bounds, _, _| top.set(bounds.top()), |_, _, _, _| {}).h(px(10.0)),
                )
                .child(div().h(px(400.0))),
        )
    }
}

#[gpui::test]
fn the_welcome_centers_what_fits_and_scrolls_what_does_not(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let top = Rc::new(Cell::new(Pixels::ZERO));
    let seen = top.clone();
    let (view, cx) = cx.add_window_view(|_, _| Welcome {
        height: px(1200.0),
        top: seen,
    });
    settle(cx);
    assert!(
        top.get() > px(300.0),
        "centered in a tall space, not at {:?}",
        top.get()
    );
    view.update(cx, |view, cx| {
        view.height = px(200.0);
        cx.notify();
    });
    settle(cx);
    assert!(
        top.get() > Pixels::ZERO,
        "a short space keeps the start in reach, not at {:?}",
        top.get()
    );
}
