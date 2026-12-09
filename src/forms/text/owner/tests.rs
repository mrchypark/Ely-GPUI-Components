use std::{cell::Cell, rc::Rc};

use gpui::{
    AppContext as _, Bounds, Context, ElementInputHandler, Entity, IntoElement, ParentElement,
    PlatformInputHandler, Render, Styled, TestAppContext, VisualTestContext, Window, div, px,
};

use super::{TextInput, TextInputOwner, focused_text_input_bounds};
use crate::{forms::Input, theme::Theme};

#[derive(Clone, Default)]
struct Probe {
    active: Rc<Cell<bool>>,
    owner: Rc<Cell<Option<TextInputOwner>>>,
}

impl Probe {
    fn report(&self, owner: TextInputOwner) {
        if self.active.get() {
            assert!(self.owner.replace(Some(owner)).is_none());
        }
    }

    fn query(&self, handler: &mut PlatformInputHandler) -> Option<TextInputOwner> {
        self.owner.set(None);
        self.active.set(true);
        let accepts = handler.query_accepts_text_input();
        self.active.set(false);
        assert!(accepts, "the hook preserves the default acceptance result");
        self.owner.take()
    }
}

struct Fields(Vec<Entity<TextInput>>);

struct RawField(Entity<TextInput>);

struct RightAlignedRawField(Entity<TextInput>, bool);

struct CenterAlignedRawField(Entity<TextInput>);

struct RightAlignedFields {
    wrapped: Entity<TextInput>,
    long: Entity<TextInput>,
}

struct PlaceholderFields {
    single: Entity<TextInput>,
    multi: Entity<TextInput>,
}

impl Render for RawField {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_64().h_16().child(self.0.clone())
    }
}

impl Render for RightAlignedRawField {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(160.))
            .h(if self.1 { px(128.) } else { px(32.) })
            .text_right()
            .child(self.0.clone())
    }
}

impl Render for CenterAlignedRawField {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(160.))
            .h(px(32.))
            .text_center()
            .child(self.0.clone())
    }
}

impl Render for RightAlignedFields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_col()
            .child(
                div()
                    .w(px(160.))
                    .h(px(128.))
                    .text_right()
                    .child(self.wrapped.clone()),
            )
            .child(
                div()
                    .w(px(160.))
                    .h(px(32.))
                    .text_right()
                    .child(self.long.clone()),
            )
    }
}

impl Render for PlaceholderFields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_col()
            .child(div().w(px(88.)).h(px(32.)).child(self.single.clone()))
            .child(div().w(px(88.)).h(px(96.)).child(self.multi.clone()))
    }
}

#[gpui::test]
fn single_line_placeholder_fits_while_raw_value_and_editing_stay_intact(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let raw = "Find caller sample dataset";
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let single = cx.new(|cx| TextInput::new(window, cx).placeholder(raw));
        let multi = cx.new(|cx| TextInput::new(window, cx).placeholder(raw).multi_line(2, 4));
        PlaceholderFields { single, multi }
    });
    vcx.run_until_parked();
    let (single, multi) = view.read_with(vcx, |view, _| (view.single.clone(), view.multi.clone()));
    let a11y = vcx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("text input accessibility tree")
    });
    assert!(
        a11y.contains(raw),
        "accessibility retains the raw placeholder"
    );

    for rem in [px(16.), px(16. * 53. / 17.)] {
        vcx.update(|window, _| window.set_rem_size(rem));
        paint(vcx);
        single.read_with(vcx, |field, _| {
            let layout = field
                .layout
                .as_ref()
                .expect("single-line placeholder layout");
            let line = &layout.lines[0].1;
            assert!(layout.placeholder);
            assert!(
                line.len() < raw.len(),
                "placeholder is shaped as a fitted line"
            );
            assert!(
                line.width() <= layout.bounds.size.width,
                "fitted line stays inside the field"
            );
            assert_eq!(
                field.placeholder_text(),
                raw,
                "accessibility keeps the raw placeholder"
            );
            assert!(field.text().is_empty());
        });
    }

    multi.read_with(vcx, |field, _| {
        let layout = field.layout.as_ref().expect("multiline placeholder layout");
        assert!(layout.placeholder);
        assert!(
            layout
                .lines
                .iter()
                .any(|(_, line)| !line.wrap_boundaries().is_empty()),
            "multiline placeholders still wrap into soft lines"
        );
        assert_eq!(
            layout.lines[0].1.len(),
            raw.len(),
            "multiline text is not elided"
        );
        assert_eq!(field.placeholder_text(), raw);
    });

    single.update(vcx, |field, cx| field.set_text(raw, cx));
    paint(vcx);
    single.read_with(vcx, |field, _| {
        let layout = field.layout.as_ref().expect("typed text layout");
        assert!(
            !layout.placeholder,
            "typed text bypasses placeholder fitting"
        );
        assert_eq!(field.text(), raw);
    });
}

#[gpui::test]
fn default_left_alignment_keeps_existing_geometry(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let (view, vcx) = cx.add_window_view(|window, cx| {
        RawField(cx.new(|cx| {
            let mut field = TextInput::new(window, cx);
            field.set_text("unchanged left text", cx);
            field
        }))
    });
    vcx.run_until_parked();
    let field = view.read_with(vcx, |view, _| view.0.clone());
    field.read_with(vcx, |field, _| {
        let layout = field.layout.as_ref().expect("text input was laid out");
        assert_eq!(layout.text_align, gpui::TextAlign::Left);
        let start = field.bounds_for(0).expect("start has bounds");
        assert_eq!(start.left(), layout.bounds.left());
        assert_eq!(field.offset_for_point(start.origin), 0);
    });
}

#[gpui::test]
fn inherited_right_alignment_round_trips_mixed_rtl_text(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let text = "שלום مرحبا abc";
    let (view, vcx) = cx.add_window_view(|window, cx| {
        RightAlignedRawField(
            cx.new(|cx| {
                let mut field = TextInput::new(window, cx);
                field.set_text(text, cx);
                field
            }),
            false,
        )
    });
    vcx.run_until_parked();
    let field = view.read_with(vcx, |view, _| view.0.clone());
    let offsets = [0, "שלום ".len(), text.len()];
    field.read_with(vcx, |field, _| {
        let layout = field.layout.as_ref().expect("text input was laid out");
        assert_eq!(layout.text_align, gpui::TextAlign::Right);
        for offset in offsets {
            let at = field.bounds_for(offset).expect("offset has bounds").origin;
            assert_eq!(
                field.offset_for_point(at),
                offset,
                "hit-testing preserves the logical offset at {offset}"
            );
        }
    });
}

#[gpui::test]
fn inherited_right_alignment_keeps_wrapped_and_long_text_geometry_reachable(
    cx: &mut TestAppContext,
) {
    cx.update(crate::init_for_tests);
    let wrapped = "مرحبا بالعالم هذا سطر عربي طويل يلتف داخل الحقل";
    let long = "אבגדהוזחטיכלמנסעפצקרשת ".repeat(12);
    let long_len = long.len();
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let wrapped_field = cx.new(|cx| {
            let mut field = TextInput::new(window, cx).multi_line(2, 6);
            field.set_text(wrapped, cx);
            field
        });
        let long_field = cx.new(|cx| {
            let mut field = TextInput::new(window, cx);
            field.set_text(long.clone(), cx);
            field
        });
        RightAlignedFields {
            wrapped: wrapped_field,
            long: long_field,
        }
    });
    vcx.run_until_parked();
    let (wrapped_field, long_field) =
        view.read_with(vcx, |view, _| (view.wrapped.clone(), view.long.clone()));
    wrapped_field.read_with(vcx, |field, _| {
        let layout = field.layout.as_ref().expect("wrapped text was laid out");
        assert_eq!(layout.text_align, gpui::TextAlign::Right);
        let boxes = field.bounds_for_range(0..wrapped.len());
        assert!(boxes.len() > 1, "the test text wraps into multiple rows");
        assert!(boxes.iter().all(|bounds| {
            bounds.left() >= layout.bounds.left() && bounds.right() <= layout.bounds.right()
        }));
        for offset in [0, "مرحبا ".len(), wrapped.len()] {
            let at = field
                .bounds_for(offset)
                .expect("wrapped offset has bounds")
                .origin;
            assert_eq!(field.offset_for_point(at), offset);
        }
    });
    focus(&long_field, vcx);
    long_field.update(vcx, |field, cx| field.move_to(0, cx));
    paint(vcx);
    long_field.read_with(vcx, |field, _| {
        let layout = field.layout.as_ref().expect("long text was laid out");
        assert!(
            field.scroll.x < gpui::Pixels::ZERO,
            "right-aligned long text uses a signed scroll range"
        );
        let caret = field.caret_bounds().expect("start caret has bounds");
        assert!(
            caret.left() >= layout.bounds.left(),
            "the logical start is visible"
        );
    });
    long_field.update(vcx, |field, cx| field.move_to(long_len, cx));
    paint(vcx);
    long_field.read_with(vcx, |field, _| {
        assert_eq!(
            field.scroll.x,
            gpui::Pixels::ZERO,
            "the logical end returns to the right edge"
        );
    });
}

#[gpui::test]
fn inherited_center_alignment_reaches_both_long_line_endpoints(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let text = "centered long text ".repeat(20);
    let text_len = text.len();
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        CenterAlignedRawField(cx.new(|cx| {
            let mut field = TextInput::new(window, cx);
            field.set_text(text, cx);
            field
        }))
    });
    vcx.run_until_parked();
    let field = view.read_with(vcx, |view, _| view.0.clone());
    focus(&field, vcx);
    field.update(vcx, |field, cx| field.move_to(0, cx));
    paint(vcx);
    field.read_with(vcx, |field, _| {
        let layout = field.layout.as_ref().expect("centered text was laid out");
        assert_eq!(layout.text_align, gpui::TextAlign::Center);
        assert!(
            field.scroll.x < gpui::Pixels::ZERO,
            "the logical start is reachable"
        );
        assert!(
            field.caret_bounds().expect("start caret has bounds").left() >= layout.bounds.left()
        );
    });
    field.update(vcx, |field, cx| field.move_to(text_len, cx));
    paint(vcx);
    field.read_with(vcx, |field, _| {
        let layout = field.layout.as_ref().expect("centered text was laid out");
        assert!(
            field.scroll.x > gpui::Pixels::ZERO,
            "the logical end is reachable"
        );
        assert!(
            field.caret_bounds().expect("end caret has bounds").right() <= layout.bounds.right()
        );
    });
}

#[gpui::test]
fn disabled_raw_editor_rejects_pointer_focus_without_an_input_shell(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let (view, vcx) = cx.add_window_view(|window, cx| {
        RawField(cx.new(|cx| {
            let mut field = TextInput::new(window, cx);
            field.set_text("Locked caller document", cx);
            field.set_disabled(true, cx);
            field
        }))
    });
    vcx.run_until_parked();
    let field = view.read_with(vcx, |view, _| view.0.clone());
    let bounds = field.read_with(vcx, |field, _| field.layout.as_ref().unwrap().bounds);
    vcx.simulate_click(bounds.center(), gpui::Modifiers::none());
    vcx.run_until_parked();
    assert!(vcx.update(|window, cx| window.focused(cx)).is_none());
    assert_eq!(
        field.read_with(vcx, |field, _| field.text().to_owned()),
        "Locked caller document"
    );
    field.update(vcx, |field, cx| field.set_disabled(false, cx));
    vcx.run_until_parked();
    vcx.simulate_click(bounds.center(), gpui::Modifiers::none());
    vcx.run_until_parked();
    assert!(vcx.update(|window, cx| window.focused(cx)).is_some());
    field.update(vcx, |field, cx| field.set_disabled(true, cx));
    vcx.run_until_parked();
    assert!(vcx.update(|window, cx| window.focused(cx)).is_none());
}

#[gpui::test]
fn disabling_a_focused_raw_editor_rejects_its_pending_submit_action(cx: &mut TestAppContext) {
    cx.update(crate::init_for_tests);
    let submits = Rc::new(Cell::new(0));
    let counted = submits.clone();
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let field = cx.new(|cx| TextInput::new(window, cx));
        cx.subscribe(&field, move |_, _, event, _| {
            if matches!(event, super::super::InputEvent::Submit) {
                counted.set(counted.get() + 1);
            }
        })
        .detach();
        RawField(field)
    });
    vcx.run_until_parked();
    let field = view.read_with(vcx, |view, _| view.0.clone());
    let bounds = field.read_with(vcx, |field, _| field.layout.as_ref().unwrap().bounds);
    vcx.simulate_click(bounds.center(), gpui::Modifiers::none());
    vcx.update(|window, cx| window.dispatch_action(Box::new(super::super::actions::Enter), cx));
    vcx.update(|window, cx| window.dispatch_action(Box::new(super::super::actions::Submit), cx));
    assert_eq!(
        submits.get(),
        2,
        "enabled editor calibrates the real action route"
    );
    vcx.update(|window, cx| {
        field.update(cx, |field, cx| field.set_disabled(true, cx));
        window.dispatch_action(Box::new(super::super::actions::Enter), cx);
        window.dispatch_action(Box::new(super::super::actions::Submit), cx);
    });
    assert_eq!(
        submits.get(),
        2,
        "disabled state must reject an action before the next repaint"
    );
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.0.iter().map(Input::new))
    }
}

fn open(cx: &mut TestAppContext) -> (Vec<Entity<TextInput>>, Probe, &mut VisualTestContext) {
    cx.update(|cx| {
        Theme::init(cx);
        Theme::update(cx, |theme| theme.reduced_motion = true);
    });
    let probe = Probe::default();
    let observer = probe.clone();
    let (root, cx) = cx.add_window_view(move |window, cx| {
        Fields(
            (0..2)
                .map(|_| {
                    let observer = observer.clone();
                    cx.new(|cx| {
                        TextInput::new(window, cx)
                            .input_owner_observer(move |owner| observer.report(owner))
                    })
                })
                .collect(),
        )
    });
    let fields = root.read_with(cx, |root, _| root.0.clone());
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (fields, probe, cx)
}

fn paint(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn focus(field: &Entity<TextInput>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    paint(cx);
}

// TestWindow's installed handler is private; use the same real entity-backed wrapper.
fn handler(field: &Entity<TextInput>, cx: &mut VisualTestContext) -> PlatformInputHandler {
    cx.update(|window, cx| {
        PlatformInputHandler::new(
            window.to_async(cx),
            Box::new(ElementInputHandler::new(Bounds::default(), field.clone())),
        )
    })
}

#[path = "tests_owner_probe.rs"]
mod owner_probe;
