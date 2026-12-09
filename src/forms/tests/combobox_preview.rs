use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, ParentElement, Render, SharedString,
    Styled, TestAppContext, VisualTestContext, Window, div, px,
};
use serde_json::Value;

use super::setup;
use crate::forms::{Combobox, Input, TextInput};

struct CurrencyPreview {
    field: Entity<TextInput>,
    selected: SharedString,
    picked: Vec<SharedString>,
}

impl Render for CurrencyPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div().w_full().child(
            Combobox::currencies("currency-preview", &self.field)
                .selected(self.selected.clone())
                .on_change(move |value, _, cx| {
                    view.update(cx, |view, cx| {
                        view.selected = value.clone();
                        view.picked.push(value.clone());
                        cx.notify();
                    });
                }),
        )
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn ax_value(cx: &mut VisualTestContext) -> String {
    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("accessibility tree")),
    )
    .expect("valid accessibility JSON");
    tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .find(|node| node["aria"]["role"] == "TextInput")
        .and_then(|node| node["aria"]["value"].as_str())
        .expect("currency text input value")
        .to_owned()
}

fn open(cx: &mut TestAppContext) -> (Entity<CurrencyPreview>, &mut VisualTestContext) {
    setup(cx);
    cx.add_window_view(|window, cx| CurrencyPreview {
        field: cx.new(|cx| TextInput::new(window, cx)),
        selected: "USD".into(),
        picked: Vec::new(),
    })
}

fn preview_preserves_input(width: f32, rem: f32, cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(|window, _| {
        window.set_rem_size(px(rem));
        window.resize(gpui::size(px(width), px(180.)));
        window.activate_window();
    });
    draw(cx);
    let field = view.read_with(cx, |view, _| view.field.clone());
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_owned()),
        "United States dollar"
    );
    assert_eq!(ax_value(cx), "United States dollar");
    let preview = cx
        .debug_bounds("input-unfocused-preview")
        .expect("elided preview");
    let input = cx.debug_bounds("input-root").expect("input frame");
    assert!(preview.left() >= input.left() && preview.right() <= input.right());
    assert!(
        preview.size.width >= px(rem),
        "preview has room to paint an ellipsis"
    );

    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert!(cx.update(|window, cx| field.read(cx).focus().is_focused(window)));
    assert!(cx.debug_bounds("input-unfocused-preview").is_none());
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_owned()),
        "United States dollar"
    );

    cx.update(|window, cx| window.blur(cx));
    draw(cx);
    let preview = cx
        .debug_bounds("input-unfocused-preview")
        .expect("preview returns on blur");
    cx.simulate_click(preview.center(), Modifiers::none());
    draw(cx);
    assert!(cx.update(|window, cx| field.read(cx).focus().is_focused(window)));
    assert!(cx.debug_bounds("input-unfocused-preview").is_none());

    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("yen");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("option-list").is_some(),
        "typing filters currencies"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.picked.last().cloned()),
        Some("JPY".into())
    );
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_owned()),
        "Japanese yen"
    );

    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("not a currency");
    cx.update(|window, cx| window.blur(cx));
    draw(cx);
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_owned()),
        "Japanese yen"
    );
}

#[gpui::test]
fn currency_combobox_preview_preserves_normal_input(cx: &mut TestAppContext) {
    preview_preserves_input(156.0, 16.0, cx);
}

#[gpui::test]
fn currency_combobox_preview_preserves_max_input(cx: &mut TestAppContext) {
    preview_preserves_input(402.0, 16.0 * 3.1176472, cx);
}

struct DisabledCurrencyPreview {
    field: Entity<TextInput>,
    next: Entity<TextInput>,
}

impl Render for DisabledCurrencyPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(156.))
            .child(Combobox::currencies("disabled-currency", &self.field).selected("USD"))
            .child(Input::new(&self.next))
    }
}

#[gpui::test]
fn disabled_currency_combobox_preview_is_inert(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let field = cx.new(|cx| {
            let mut field = TextInput::new(window, cx);
            field.set_disabled(true, cx);
            field
        });
        DisabledCurrencyPreview {
            field,
            next: cx.new(|cx| TextInput::new(window, cx)),
        }
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let field = view.read_with(cx, |view, _| view.field.clone());
    let preview = cx
        .debug_bounds("input-unfocused-preview")
        .expect("disabled preview");
    cx.simulate_click(preview.center(), Modifiers::none());
    cx.update(|window, cx| window.focus_next(cx));
    assert!(!cx.update(|window, cx| field.read(cx).focus().is_focused(window)));
    assert!(cx.update(|window, cx| view.read(cx).next.read(cx).focus().is_focused(window)));
    assert!(cx.debug_bounds("option-list").is_none());
}
