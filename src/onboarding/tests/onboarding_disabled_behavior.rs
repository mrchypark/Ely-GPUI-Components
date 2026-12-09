use super::{bench, edit, said, tab, tap};
use crate::{
    onboarding::{
        FeatureHighlight, HelpArticle, HelpPanel, Hotspot, OnboardingStep, OnboardingWizard,
        SetupChecklist, SetupTask,
    },
    primitives::IconName,
};
use gpui::{AnyElement, Entity, IntoElement, ParentElement, TestAppContext, div};

fn disabled(bench: &super::super::Bench, owner: Entity<super::super::Bench>) -> AnyElement {
    let owner_for_checklist = owner.clone();
    let owner_for_help = owner.clone();
    let owner_for_wizard = owner.clone();
    let owner_for_highlight = owner.clone();
    let owner_for_hotspot = owner.clone();
    let search = bench.search.clone();
    div()
        .child(
            SetupChecklist::new(
                "disabled-checklist",
                "Checklist",
                [
                    SetupTask {
                        key: "one".into(),
                        title: "One".into(),
                        body: "".into(),
                        done: false,
                    },
                    SetupTask {
                        key: "two".into(),
                        title: "Two".into(),
                        body: "".into(),
                        done: false,
                    },
                ],
                move |_, _, cx| super::super::say(&owner_for_checklist, "checklist".into(), cx),
            )
            .disabled(true),
        )
        .child(
            HelpPanel::new(
                "disabled-help",
                [HelpArticle {
                    key: "one".into(),
                    title: "One".into(),
                    summary: "".into(),
                    body: "".into(),
                }],
                &search,
                None,
                move |_, _, cx| super::super::say(&owner_for_help, "help".into(), cx),
            )
            .disabled(true),
        )
        .child(
            OnboardingWizard::new(
                "disabled-wizard",
                [
                    OnboardingStep {
                        key: "one".into(),
                        title: "One".into(),
                        body: "".into(),
                    },
                    OnboardingStep {
                        key: "two".into(),
                        title: "Two".into(),
                        body: "".into(),
                    },
                ],
                0,
                move |_, _, cx| super::super::say(&owner_for_wizard, "wizard".into(), cx),
                |_, _| {},
            )
            .disabled(true),
        )
        .child(
            FeatureHighlight::new(
                "disabled-highlight",
                IconName::Sparkles,
                "Highlight",
                "Body",
                move |_, cx| super::super::say(&owner_for_highlight, "highlight".into(), cx),
                |_, _| {},
            )
            .disabled(true),
        )
        .child(
            Hotspot::new("disabled-hotspot", "Hotspot", "Body", move |_, cx| {
                super::super::say(&owner_for_hotspot, "hotspot".into(), cx)
            })
            .disabled(true),
        )
        .into_any_element()
}

#[gpui::test]
fn disabled_onboarding_controls_keep_content_and_emit_no_callbacks(cx: &mut TestAppContext) {
    let (host, cx) = bench(disabled, cx);
    assert!(
        cx.debug_bounds("hotspot-dot").is_some(),
        "disabled hotspot stays visible"
    );
    assert!(host.read_with(cx, |bench, cx| bench.search.read(cx).is_disabled()));
    tab(1, cx);
    tap("space", cx);
    tab(2, cx);
    tap("enter", cx);
    assert_eq!(said(&host, cx), Vec::<String>::new());
    assert!(
        cx.debug_bounds("hotspot-tip").is_none(),
        "disabled hotspot stays closed"
    );
}

fn toggled_hotspot(bench: &super::super::Bench, owner: Entity<super::super::Bench>) -> AnyElement {
    Hotspot::new("toggle-hotspot", "Hotspot", "Body", move |_, cx| {
        super::super::say(&owner, "hotspot".into(), cx)
    })
    .disabled(bench.busy)
    .into_any_element()
}

#[gpui::test]
fn disabling_an_open_hotspot_closes_it_and_removes_keyboard_activation(cx: &mut TestAppContext) {
    let (host, cx) = bench(toggled_hotspot, cx);
    tab(1, cx);
    tap("enter", cx);
    assert!(
        cx.debug_bounds("hotspot-tip").is_some(),
        "enabled hotspot opens"
    );
    edit(&host, cx, |bench| bench.busy = true);
    assert!(
        cx.debug_bounds("hotspot-tip").is_none(),
        "disabled hotspot closes"
    );
    tab(1, cx);
    tap("space", cx);
    assert!(
        said(&host, cx).is_empty(),
        "disabled hotspot invoked a callback"
    );
    assert!(
        cx.debug_bounds("hotspot-tip").is_none(),
        "disabled hotspot reopened"
    );
}
