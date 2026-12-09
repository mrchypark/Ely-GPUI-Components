use gpui::{
    Context, IntoElement, Modifiers, ParentElement, Render, TestAppContext, VisualTestContext,
    Window, div, px,
};

use super::KeyValueInput;

struct Pairs;

impl Render for Pairs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(KeyValueInput::new(
            "pairs-timing",
            [("FIRST".to_string(), "1".to_string())],
        ))
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn added_pair_focus_waits_for_its_layout(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::theme::Theme::init(cx);
        crate::forms::bind_keys(cx);
    });
    let (_, cx) = cx.add_window_view(|_, _| Pairs);
    cx.run_until_parked();
    let add = cx.debug_bounds("pairs-add").expect("Add pair");
    cx.simulate_click(add.center(), Modifiers::none());
    cx.run_until_parked();

    assert_eq!(
        cx.update(|window, cx| window.focused(cx)),
        None,
        "the new pair must render before focus opens the keyboard"
    );
    draw(cx);
    let field = cx
        .debug_bounds("pairs-field-1-0")
        .expect("the new pair painted");
    assert!(field.size.height > px(0.));
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
    });
    draw(cx);
    assert!(
        cx.update(|window, cx| window.focused(cx)).is_some(),
        "the rendered new pair keeps autofocus"
    );
}

#[gpui::test]
fn key_value_fields_stack_at_maximum_font_before_their_values_clip(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::theme::Theme::init(cx);
        crate::forms::bind_keys(cx);
    });
    let (_, cx) = cx.add_window_view(|_, _| Pairs);
    cx.update(|window, _| {
        window.set_rem_size(px(16.0 * 3.1176472));
    });
    cx.simulate_resize(gpui::size(px(402.), px(844.)));
    draw(cx);
    let key = cx.debug_bounds("pairs-field-0-0").expect("key field");
    let value = cx.debug_bounds("pairs-field-0-1").expect("value field");
    assert!(
        value.top() >= key.bottom(),
        "maximum-font fields must stack instead of sharing a clipped row: {key:?} {value:?}"
    );
    assert!(
        value.right() <= px(402.),
        "value stays reachable: {value:?}"
    );
}
