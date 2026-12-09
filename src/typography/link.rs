use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*,
    transparent_black,
};

use crate::{
    forms::A11yDisabled,
    i18n,
    primitives::{FocusRing, Icon, IconName},
    theme::{ActiveTheme, IconSize, Radius},
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Inline link that runs `on_click`; `ExternalLink` opens an address.
#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    debug_selector: Option<String>,
    label: SharedString,
    on_click: ClickHandler,
    external: bool,
    disabled: bool,
}

impl Link {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            debug_selector: None,
            label: label.into(),
            on_click: Box::new(on_click),
            external: false,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn debug_selector(mut self, selector: impl FnOnce() -> String) -> Self {
        self.debug_selector = Some(selector());
        self
    }
}

impl RenderOnce for Link {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = if self.disabled {
            theme.colors.fg_disabled
        } else {
            theme.colors.link
        };
        let disabled = self.disabled;
        let body = div()
            .id(self.id)
            .when_some(self.debug_selector, |link, selector| {
                link.debug_selector(|| selector)
            })
            .role(gpui::Role::Link)
            .aria_label(self.label.clone())
            .flex()
            .min_w_0()
            .max_w_full()
            .items_center()
            .gap_0p5()
            .px_0p5()
            .rounded(theme.radius(Radius::Sm))
            .border_1()
            .border_color(transparent_black())
            .text_color(color)
            .when(!disabled, |link| {
                link.cursor_pointer()
                    .tab_index(0)
                    .focus_ring(cx)
                    .hover(|style| style.underline())
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(self.on_click)
            })
            .when(disabled, |link| {
                link.cursor_not_allowed()
                    .aria_description(i18n::text(cx, "state.unavailable", &[]))
            })
            .child(div().flex_shrink_1().min_w_0().child(self.label))
            .when(self.external, |link| {
                link.child(
                    Icon::new(IconName::ArrowUpRight)
                        .size(IconSize::Xs)
                        .color(color),
                )
            });
        if disabled {
            A11yDisabled::new(body).into_any_element()
        } else {
            body.into_any_element()
        }
    }
}

/// Link that leaves the app, marked with an arrow.
#[derive(IntoElement)]
pub struct ExternalLink(Link);

impl ExternalLink {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        url: impl Into<SharedString>,
    ) -> Self {
        let url: SharedString = url.into();
        let mut link = Link::new(id, label, move |_, _, cx| cx.open_url(&url));
        link.external = true;
        Self(link)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.0 = self.0.disabled(disabled);
        self
    }
}

impl RenderOnce for ExternalLink {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{
        Context, IntoElement, KeyUpEvent, Keystroke, ParentElement, Render, Styled, TestAppContext,
        Window, div, px, rems,
    };

    use super::{ExternalLink, Link};
    use crate::theme::Theme;

    struct Links(Rc<Cell<u32>>);

    struct NarrowLink;

    impl Render for NarrowLink {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(342.)).text_size(rems(1.)).child(
                Link::new("wrapped", "Forgot password?", |_, _, _| {})
                    .debug_selector(|| "wrapped-link".into()),
            )
        }
    }

    #[gpui::test]
    fn large_link_labels_wrap_within_the_available_width(cx: &mut TestAppContext) {
        cx.update(crate::init_for_tests);
        let (_, vcx) = cx.add_window_view(|window, _| {
            window.set_rem_size(px(16. * 53. / 17.));
            NarrowLink
        });
        vcx.run_until_parked();
        let link = vcx.debug_bounds("wrapped-link").expect("visible link");
        assert!(
            link.right() <= px(342.),
            "link stays in its content column: {link:?}"
        );
        assert!(
            link.size.height > px(80.),
            "large label wraps to two lines: {link:?}"
        );
    }

    impl Render for Links {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let presses = self.0.clone();
            div()
                .child(Link::new("guide", "guide", move |_, _, _| {
                    presses.set(presses.get() + 1)
                }))
                .child(ExternalLink::new("site", "site", "https://example.com"))
        }
    }

    #[gpui::test]
    fn a_link_runs_its_handler_and_an_external_link_opens_its_address(cx: &mut TestAppContext) {
        cx.update(Theme::init);
        let presses = Rc::new(Cell::new(0));
        let seen = presses.clone();
        let (_, cx) = cx.add_window_view(|_, _| Links(seen));
        for _ in 0..2 {
            cx.update(|window, cx| window.focus_next(cx));
            cx.simulate_keystrokes("enter");
            cx.simulate_event(KeyUpEvent {
                keystroke: Keystroke::parse("enter").expect("a key"),
            });
        }
        assert_eq!(presses.get(), 1);
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
    }
}
