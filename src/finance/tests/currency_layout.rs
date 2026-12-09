use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, px,
};
use serde_json::Value;

use crate::{
    finance::CurrencyConverter,
    forms::Choice,
    theme::{ActiveTheme, TextSize, Theme},
    typography::text_width,
};

struct ResponsiveConverter;

impl Render for ResponsiveConverter {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().child(CurrencyConverter::new(
            "responsive",
            1000.0,
            ("USD", "EUR"),
            0.9174,
        ))
    }
}

#[gpui::test]
fn currency_converter_keeps_both_currency_slots_wide_at_touch_sizes(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let (_, cx) = cx.add_window_view(|_, _| ResponsiveConverter);
    for scale in [1.0, 3.1176472] {
        for width in [320.0, 390.0, 402.0, 820.0] {
            cx.update(|window, cx| {
                window.set_rem_size(px(16.0 * scale));
                window.resize(gpui::size(px(width), px(900.)));
                window.refresh();
                window.draw(cx).clear(cx);
            });
            cx.run_until_parked();
            let from = cx
                .debug_bounds("currency-from-slot")
                .expect("from currency slot");
            let to = cx
                .debug_bounds("currency-to-slot")
                .expect("to currency slot");
            assert!(
                from.size.width >= px(156.),
                "from slot at {width}px, scale {scale}"
            );
            assert!(
                to.size.width >= px(156.),
                "to slot at {width}px, scale {scale}"
            );
            if scale > 1.0 {
                assert!(
                    from.size.width >= px(width - 1.0),
                    "maximum scale gives the from selector its own full-width row at {width}px"
                );
                assert!(
                    to.size.width >= px(width - 1.0),
                    "maximum scale gives the to selector its own full-width row at {width}px"
                );
            }
            if (scale - 3.1176472).abs() < f32::EPSILON && width == 402.0 {
                let preview = cx
                    .debug_bounds("input-unfocused-preview")
                    .expect("visible selected-currency preview");
                let ellipsis = cx.update(|window, cx| {
                    text_width(
                        "…",
                        cx.theme()
                            .text_size(TextSize::Base)
                            .to_pixels(window.rem_size()),
                        window,
                    )
                });
                assert!(
                    preview.size.width >= ellipsis,
                    "the selected-currency preview can paint a visible ellipsis"
                );
                let values = text_input_values(cx);
                assert!(values.contains(&"United States dollar".to_owned()));
                assert!(values.contains(&"Euro".to_owned()));
            }
        }
    }
}

struct SwapConverter {
    calls: Rc<RefCell<Vec<(String, String)>>>,
}

impl Render for SwapConverter {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let calls = self.calls.clone();
        CurrencyConverter::new("swap", 1000.0, ("USD", "EUR"), 0.9174).on_change(
            move |_, from, to, _, _| calls.borrow_mut().push((from.to_string(), to.to_string())),
        )
    }
}

#[gpui::test]
fn currency_converter_swap_calls_once_at_max_rem(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.touch_mode = true);
    });
    let calls = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let calls = calls.clone();
        move |_, _| SwapConverter { calls }
    });
    cx.update(|window, cx| {
        window.set_rem_size(px(16.0 * 3.1176472));
        window.resize(gpui::size(px(402.0), px(900.0)));
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    let swap = cx.debug_bounds("currency-swap").expect("swap control");
    cx.simulate_click(swap.center(), Modifiers::none());
    assert_eq!(*calls.borrow(), [("EUR".into(), "USD".into())]);
}

struct CallerCurrencies {
    choices: Vec<Choice>,
}

fn text_input_values(cx: &mut gpui::VisualTestContext) -> Vec<String> {
    let tree: Value = serde_json::from_str(
        &cx.update(|window, _| window.debug_a11y_tree_json().expect("accessibility tree")),
    )
    .expect("valid accessibility JSON");
    tree["nodes"]
        .as_object()
        .expect("accessibility nodes")
        .values()
        .filter(|node| node["aria"]["role"] == "TextInput")
        .filter_map(|node| node["aria"]["value"].as_str().map(str::to_owned))
        .collect()
}

impl Render for CallerCurrencies {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CurrencyConverter::new("caller-currencies", 1000.0, ("usd", "eur"), 0.9174)
            .currencies(self.choices.clone())
    }
}

#[gpui::test]
fn currency_converter_uses_caller_choices_including_an_empty_list(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (view, cx) = cx.add_window_view(|_, _| CallerCurrencies {
        choices: vec![
            Choice::new("usd", "Caller dollar"),
            Choice::new("eur", "Caller euro"),
        ],
    });
    cx.run_until_parked();
    let values = text_input_values(cx);
    assert!(values.contains(&"Caller dollar".to_owned()));
    assert!(values.contains(&"Caller euro".to_owned()));
    let from = cx
        .debug_bounds("currency-from-slot")
        .expect("caller from currency slot");
    cx.simulate_click(from.center(), Modifiers::none());
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("caller euro");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("option-list").is_none(),
        "caller list accepts its caller-provided label"
    );

    view.update(cx, |view, cx| {
        view.choices.clear();
        cx.notify();
    });
    cx.run_until_parked();
    let from = cx
        .debug_bounds("currency-from-slot")
        .expect("empty caller from currency slot");
    cx.simulate_click(from.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("option-list").is_none(),
        "an empty caller list does not fall back to the ISO catalog"
    );
}
