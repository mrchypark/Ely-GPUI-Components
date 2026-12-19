use std::ops::Range;

use gpui::{
    App, ClipboardItem, CursorStyle, ElementId, FocusHandle, HighlightStyle, InteractiveElement,
    IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Styled, StyledText,
    TextLayout, Window, div,
};

use super::{line_end, line_start, word_at};
use crate::theme::ActiveTheme;

struct Selection {
    text: SharedString,
    focus: FocusHandle,
    anchor: usize,
    head: usize,
    dragging: bool,
    /// The glyph a multiple click pressed; a drag starts once the pointer leaves it.
    held: Option<usize>,
}

impl Selection {
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
}

fn index_at(layout: &TextLayout, position: gpui::Point<gpui::Pixels>) -> usize {
    match layout.index_for_position(position) {
        Ok(ix) | Err(ix) => ix,
    }
}

/// Read-only text the pointer can select and copy.
#[derive(IntoElement)]
pub struct SelectableText {
    id: ElementId,
    text: SharedString,
}

impl SelectableText {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

impl RenderOnce for SelectableText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| Selection {
            text: self.text.clone(),
            focus: cx.focus_handle(),
            anchor: 0,
            head: 0,
            dragging: false,
            held: None,
        });
        if state.read(cx).text != self.text {
            state.update(cx, |selection, _| {
                selection.text = self.text.clone();
                selection.anchor = 0;
                selection.head = 0;
            });
        }
        let (focus, range) = {
            let selection = state.read(cx);
            (selection.focus.clone(), selection.range())
        };
        let highlight = HighlightStyle {
            background_color: Some(cx.theme().colors.selection),
            ..Default::default()
        };
        let styled = StyledText::new(self.text.clone())
            .with_highlights((!range.is_empty()).then_some((range, highlight)));
        let layout = styled.layout().clone();
        let (down, drag, up, keys) = (state.clone(), state.clone(), state.clone(), state);
        let (down_layout, drag_layout) = (layout.clone(), layout);
        let text = self.text;

        div()
            .id(self.id)
            .debug_selector(|| "selection-text".into())
            .track_focus(&focus)
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let ix = index_at(&down_layout, event.position);
                down.update(cx, |selection, cx| {
                    window.focus(&selection.focus, cx);
                    let range = match event.click_count {
                        2 => Some(word_at(&selection.text, ix)),
                        3.. => Some(line_start(&selection.text, ix)..line_end(&selection.text, ix)),
                        _ => None,
                    };
                    selection.held = range.is_some().then_some(ix);
                    if let Some(range) = range {
                        selection.anchor = range.start;
                        selection.head = range.end;
                    } else {
                        if !event.modifiers.shift {
                            selection.anchor = ix;
                        }
                        selection.head = ix;
                    }
                    selection.dragging = true;
                    cx.notify();
                });
            })
            .on_mouse_move(move |event, _, cx| {
                drag.update(cx, |selection, cx| {
                    if selection.dragging && event.dragging() {
                        let head = index_at(&drag_layout, event.position);
                        if selection.held == Some(head) {
                            return;
                        }
                        selection.held = None;
                        if selection.head != head {
                            selection.head = head;
                            cx.notify();
                        }
                    }
                })
            })
            .on_mouse_up(MouseButton::Left, {
                let up = up.clone();
                move |_, _, cx| up.update(cx, |selection, _| selection.dragging = false)
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                up.update(cx, |selection, _| selection.dragging = false)
            })
            .on_key_down(move |event, _, cx| {
                let stroke = &event.keystroke;
                if !stroke.modifiers.secondary(cx) {
                    return;
                }
                match stroke.key.as_str() {
                    "c" => {
                        let range = keys.read(cx).range();
                        if !range.is_empty() {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                text[range].to_string(),
                            ));
                        }
                    }
                    "a" => keys.update(cx, |selection, cx| {
                        selection.anchor = 0;
                        selection.head = text.len();
                        cx.notify();
                    }),
                    _ => {}
                }
            })
            .child(styled)
    }
}

#[cfg(test)]
#[cfg(feature = "test-support")]
mod tests {
    use gpui::{
        Context, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
        ParentElement, Pixels, Point, Render, Styled, TestAppContext, VisualTestContext, Window,
        div, point, px,
    };

    use super::SelectableText;
    use crate::theme::Theme;

    struct Words;

    impl Render for Words {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(320.0))
                .h(px(120.0))
                .child(SelectableText::new("words", "alpha beta"))
        }
    }

    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    fn press(cx: &mut VisualTestContext, at: Point<Pixels>, count: usize) {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: count,
            first_mouse: false,
        });
        cx.simulate_event(MouseMoveEvent {
            position: at + point(px(0.5), px(0.5)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::none(),
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: count,
        });
    }

    fn copied(cx: &mut VisualTestContext) -> Option<String> {
        cx.update(|_, cx| cx.read_from_clipboard())
            .and_then(|item| item.text())
    }

    #[gpui::test]
    fn double_and_triple_click_select_words_and_lines(cx: &mut TestAppContext) {
        cx.update(Theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Words);
        cx.update(|window, _| window.activate_window());
        settle(cx);
        let bounds = cx
            .debug_bounds("selection-text")
            .expect("selectable text draws");
        let at = point(bounds.left() + px(1.0), bounds.center().y);
        press(cx, at, 2);
        settle(cx);
        cx.simulate_keystrokes("secondary-c");
        assert_eq!(copied(cx).as_deref(), Some("alpha"));
        press(cx, at, 3);
        settle(cx);
        cx.simulate_keystrokes("secondary-c");
        assert_eq!(copied(cx).as_deref(), Some("alpha beta"));
    }
}
