use gpui::{
    AppContext as _, Context, Entity, InteractiveElement, IntoElement, Modifiers, ParentElement,
    Render, TestAppContext, VisualTestContext, Window, div, point, px,
};

use super::{Input, PasswordInput, TextInput};
use crate::{forms::bind_keys, theme::Theme};

#[derive(Clone, Copy)]
enum Mode {
    Password,
    Hidden,
    Plain,
}

struct Password {
    input: Entity<TextInput>,
    mode: Mode,
}

impl Render for Password {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match self.mode {
            Mode::Password => div()
                .child(PasswordInput::new(&self.input))
                .into_any_element(),
            Mode::Hidden => div()
                .debug_selector(|| "password-hidden".into())
                .into_any_element(),
            Mode::Plain => div().child(Input::new(&self.input)).into_any_element(),
        }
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
fn ordinary_text_state_becomes_secure_on_first_password_render(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        bind_keys(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| Password {
        input: cx.new(|cx| TextInput::new(window, cx)),
        mode: Mode::Password,
    });
    let input = view.read_with(cx, |view, _| view.input.clone());
    cx.update(|window, _| window.activate_window());
    draw(cx);

    assert!(input.read_with(cx, |input, _| input.is_masked()));
    assert!(input.read_with(cx, |input, _| input.is_secure()));

    let eye = cx
        .debug_bounds("password-visibility")
        .expect("password eye");
    cx.simulate_click(eye.center(), Modifiers::none());
    assert!(!input.read_with(cx, |input, _| input.is_masked()));
    assert!(input.read_with(cx, |input, _| input.is_secure()));

    view.update(cx, |view, cx| {
        view.mode = Mode::Hidden;
        cx.notify();
    });
    draw(cx);
    view.update(cx, |view, cx| {
        view.mode = Mode::Password;
        cx.notify();
    });
    draw(cx);
    assert!(input.read_with(cx, |input, _| input.is_masked()));
    assert!(input.read_with(cx, |input, _| input.is_secure()));

    view.update(cx, |view, cx| {
        view.mode = Mode::Plain;
        cx.notify();
    });
    draw(cx);
    assert!(!input.read_with(cx, |input, _| input.is_masked()));
    assert!(!input.read_with(cx, |input, _| input.is_secure()));
}

#[gpui::test]
fn explicit_masked_state_survives_plain_input_render(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        bind_keys(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| Password {
        input: cx.new(|cx| TextInput::new(window, cx).masked()),
        mode: Mode::Password,
    });
    let input = view.read_with(cx, |view, _| view.input.clone());
    draw(cx);

    assert!(input.read_with(cx, |input, _| input.is_masked()));
    assert!(input.read_with(cx, |input, _| input.is_secure()));
    view.update(cx, |view, cx| {
        view.mode = Mode::Plain;
        cx.notify();
    });
    draw(cx);
    assert!(input.read_with(cx, |input, _| input.is_masked()));
    assert!(input.read_with(cx, |input, _| input.is_secure()));
}

#[gpui::test]
fn explicitly_set_masked_state_survives_password_and_plain_roles(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::init(cx);
        bind_keys(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| TextInput::new(window, cx));
        input.update(cx, |input, cx| input.set_masked(true, cx));
        Password {
            input,
            mode: Mode::Password,
        }
    });
    let input = view.read_with(cx, |view, _| view.input.clone());
    draw(cx);
    view.update(cx, |view, cx| {
        view.mode = Mode::Plain;
        cx.notify();
    });
    draw(cx);

    assert!(input.read_with(cx, |input, _| input.is_masked()));
    assert!(input.read_with(cx, |input, _| input.is_secure()));
}

#[test]
fn frame_tap_requests_keyboard_only_for_an_enabled_focused_field() {
    assert!(super::should_request_keyboard(true, false, false));
    assert!(!super::should_request_keyboard(false, false, false));
    assert!(!super::should_request_keyboard(true, true, false));
    assert!(!super::should_request_keyboard(true, false, true));
}

#[gpui::test]
fn padding_tap_reopens_an_already_focused_field(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let (view, cx) = cx.add_window_view(|window, cx| Password {
        input: cx.new(|cx| TextInput::new(window, cx)),
        mode: Mode::Plain,
    });
    let input = view.read_with(cx, |view, _| view.input.clone());
    draw(cx);
    let root = cx.debug_bounds("input-root").expect("input frame");
    cx.simulate_click(root.center(), Modifiers::none());
    cx.update(|window, _| window.dismiss_virtual_keyboard());
    cx.simulate_click(
        point(root.left() + px(1.), root.center().y),
        Modifiers::none(),
    );
    assert!(cx.update(|window, cx| input.read(cx).focus().is_focused(window)));
}
