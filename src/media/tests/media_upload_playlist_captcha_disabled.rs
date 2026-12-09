use std::time::Duration;

use gpui::{
    Context, IntoElement, Modifiers, ParentElement, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};
use serde_json::Value;

use super::{picture, press, settle, setup};
use crate::{
    media::{ImageUpload, Playlist, Track},
    misc::Captcha,
};

struct UploadProbe {
    disabled: bool,
    picked: usize,
}

impl Render for UploadProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        div().w(px(320.0)).child(
            ImageUpload::new("upload", None, None)
                .disabled(self.disabled)
                .on_pick(move |_, _, cx| owner.update(cx, |view, _| view.picked += 1)),
        )
    }
}

fn choose_picture(name: &'static str, cx: &mut VisualTestContext) {
    let chosen = picture(name, 24, 24);
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen]));
    settle(cx);
}

fn browse_upload(cx: &mut VisualTestContext) {
    let browse = cx
        .debug_bounds("drop-zone-browse")
        .expect("upload browse control")
        .center();
    cx.simulate_click(browse, Modifiers::none());
}

#[gpui::test]
fn upload_picker_rejects_disabled_choices_and_resumes_after_reenable(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| UploadProbe {
        disabled: false,
        picked: 0,
    });
    settle(cx);
    browse_upload(cx);
    assert!(
        cx.did_prompt_for_paths(),
        "the enabled upload opens the fake picker"
    );
    choose_picture("enabled-upload", cx);
    assert_eq!(view.read_with(cx, |view, _| view.picked), 1);
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    settle(cx);
    browse_upload(cx);
    assert!(
        !cx.did_prompt_for_paths(),
        "disabled upload does not open the picker"
    );
    view.update(cx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    settle(cx);
    browse_upload(cx);
    assert!(
        cx.did_prompt_for_paths(),
        "reenabled upload opens the fake picker"
    );
    choose_picture("reenabled-upload", cx);
    assert_eq!(view.read_with(cx, |view, _| view.picked), 2);
    browse_upload(cx);
    assert!(cx.did_prompt_for_paths(), "the fake picker stays pending");
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    settle(cx);
    choose_picture("late-disabled-upload", cx);
    assert_eq!(view.read_with(cx, |view, _| view.picked), 2);
    view.update(cx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    settle(cx);
    browse_upload(cx);
    choose_picture("resumed-upload", cx);
    assert_eq!(view.read_with(cx, |view, _| view.picked), 3);
}

struct FixedUpload {
    disabled: bool,
    removed: usize,
}

impl Render for FixedUpload {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        div().w(px(320.0)).child(
            ImageUpload::new(
                "fixed-upload",
                Some(picture("disabled-upload", 60, 40)),
                None,
            )
            .disabled(self.disabled)
            .on_remove(move |_, cx| owner.update(cx, |view, _| view.removed += 1)),
        )
    }
}

#[gpui::test]
fn picture_remove_rejects_disabled_clicks_and_resumes_after_reenable(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|_, _| FixedUpload {
        disabled: false,
        removed: 0,
    });
    settle(cx);
    assert!(
        cx.debug_bounds("image-upload-remove").is_some(),
        "Remove remains visible"
    );
    click("image-upload-remove", cx);
    assert_eq!(view.read_with(cx, |view, _| view.removed), 1);
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    settle(cx);
    click("image-upload-remove", cx);
    assert_eq!(view.read_with(cx, |view, _| view.removed), 1);
    view.update(cx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    settle(cx);
    click("image-upload-remove", cx);
    assert_eq!(view.read_with(cx, |view, _| view.removed), 2);
}

fn track(key: &str, title: &str) -> Track {
    Track {
        key: key.into(),
        title: title.into(),
        artist: "Test Artist".into(),
        length: Duration::from_secs(180),
    }
}

struct DisabledActions {
    disabled: bool,
    played: Vec<SharedString>,
    answers: Vec<SharedString>,
    refreshed: usize,
}

impl Render for DisabledActions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        let playlist_owner = owner.clone();
        let answer_owner = owner.clone();
        div()
            .w(px(360.0))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Playlist::new(
                    "disabled-playlist",
                    [track("a", "First"), track("b", "Second")],
                )
                .disabled(self.disabled)
                .on_play(move |key, _, cx| {
                    playlist_owner.update(cx, |view, _| view.played.push(key.clone()))
                }),
            )
            .child(
                Captcha::new(
                    "disabled-captcha",
                    picture("disabled-captcha", 80, 30),
                    8.0 / 3.0,
                    move |answer, _, cx| {
                        answer_owner.update(cx, |view, _| view.answers.push(answer.clone()))
                    },
                )
                .disabled(self.disabled)
                .on_refresh(move |_, cx| owner.update(cx, |view, _| view.refreshed += 1)),
            )
    }
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let point = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_click(point, Modifiers::none());
    settle(cx);
}

fn captcha_value(cx: &mut VisualTestContext) -> String {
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
        .expect("captcha text input value")
        .to_owned()
}

fn answer_captcha(value: &str, cx: &mut VisualTestContext) {
    let input = cx
        .debug_bounds("input-root")
        .expect("captcha text input")
        .center();
    cx.simulate_click(input, Modifiers::none());
    settle(cx);
    assert!(cx.update(|window, cx| window.focused(cx)).is_some());
    cx.simulate_input(value);
    assert_eq!(captcha_value(cx), value);
    press("enter", cx);
}

#[gpui::test]
fn playlist_and_captcha_gate_actions_then_resume_after_reenable(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| crate::forms::bind_keys(cx));
    cx.update(|cx| crate::theme::Theme::update(cx, |theme| theme.touch_mode = true));
    let (view, cx) = cx.add_window_view(|_, _| DisabledActions {
        disabled: false,
        played: Vec::new(),
        answers: Vec::new(),
        refreshed: 0,
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    click("list-item-Second", cx);
    click("captcha-refresh", cx);
    answer_captcha("W7XK", cx);
    let (played, answers, refreshed) = view.read_with(cx, |view, _| {
        (view.played.clone(), view.answers.clone(), view.refreshed)
    });
    assert_eq!(played, ["b"]);
    assert_eq!(answers, ["W7XK"]);
    assert_eq!(refreshed, 1);
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    settle(cx);
    click("list-item-Second", cx);
    click("captcha-verify", cx);
    click("captcha-refresh", cx);
    press("tab", cx);
    cx.simulate_input("W7XK");
    press("enter", cx);
    assert!(cx.update(|window, cx| window.focused(cx)).is_none());
    let (played, answers, refreshed) = view.read_with(cx, |view, _| {
        (view.played.clone(), view.answers.clone(), view.refreshed)
    });
    assert_eq!(played, ["b"]);
    assert_eq!(answers, ["W7XK"]);
    assert_eq!(refreshed, 1);
    view.update(cx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    settle(cx);
    click("list-item-Second", cx);
    click("captcha-refresh", cx);
    answer_captcha("NEXT", cx);
    let (played, answers, refreshed) = view.read_with(cx, |view, _| {
        (view.played.clone(), view.answers.clone(), view.refreshed)
    });
    assert_eq!(played, ["b", "b"]);
    assert_eq!(answers, ["W7XK", "NEXT"]);
    assert_eq!(refreshed, 2);
}
