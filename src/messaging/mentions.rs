use std::{ops::Range, rc::Rc};

use gpui::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*,
};

use crate::{
    forms::OnValue,
    primitives::FocusRing,
    theme::{ActiveTheme, Radius},
};

fn handle_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == '.'
}

/// Byte ranges of `@handle` mentions in message text (supporting Unicode handles).
pub(crate) fn mention_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut prev_ok = true;
    let mut chars = text.char_indices().peekable();
    while let Some((ix, ch)) = chars.next() {
        if prev_ok && ch == '@' {
            let mut end = ix + 1;
            while let Some(&(at, next)) = chars.peek() {
                if !handle_char(next) {
                    break;
                }
                end = at + next.len_utf8();
                chars.next();
            }
            while end > ix + 1 && text[..end].ends_with(['.', '-']) {
                end -= 1;
            }
            if end > ix + 1 {
                ranges.push(ix..end);
            }
            prev_ok = false;
            continue;
        }
        prev_ok =
            ch.is_whitespace() || matches!(ch, '(' | '[' | '{' | '"' | '\'' | ',' | ':' | ';');
    }
    ranges
}

/// Message text with interactive `@handle` mention pills; clicking or activating one passes the handle (without `@`) to `on_mention`.
#[derive(IntoElement)]
pub struct MentionText {
    id: ElementId,
    text: SharedString,
    on_mention: Option<OnValue>,
}

impl MentionText {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            on_mention: None,
        }
    }

    pub fn on_mention(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_mention = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for MentionText {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let text = self.text.as_ref();
        let ranges = mention_ranges(text);
        if ranges.is_empty() {
            return div().child(self.text).into_any_element();
        }
        let mut row = div().flex().flex_wrap().items_baseline().gap_x_0p5();
        let mut cursor = 0;
        for (ix, range) in ranges.into_iter().enumerate() {
            if range.start > cursor {
                row = row.child(SharedString::from(text[cursor..range.start].to_string()));
            }
            let pill_text = SharedString::from(text[range.clone()].to_string());
            let handle = SharedString::from(text[range.start + 1..range.end].to_string());
            let id = self.id.clone();
            let pill = div()
                .id((id.clone(), format!("mention-{ix}")))
                .debug_selector(move || format!("mention-pill {handle}"))
                .px_1()
                .rounded(theme.radius(Radius::Sm))
                .bg(colors.link.opacity(0.1))
                .text_color(colors.link)
                .font_weight(FontWeight::MEDIUM)
                .when_some(self.on_mention.clone(), |pill, on_mention| {
                    let handle = SharedString::from(text[range.start + 1..range.end].to_string());
                    pill.cursor_pointer()
                        .tab_index(0)
                        .border_1()
                        .border_color(gpui::transparent_black())
                        .focus_ring(cx)
                        .hover(|style| style.bg(colors.link.opacity(0.18)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            log::info!("mention pill: {handle}");
                            on_mention(&handle, window, cx);
                        })
                })
                .child(pill_text);
            row = row.child(pill);
            cursor = range.end;
        }
        if cursor < text.len() {
            row = row.child(SharedString::from(text[cursor..].to_string()));
        }
        row.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::mention_ranges;

    #[test]
    fn parses_ascii_and_unicode_mentions_without_trailing_punctuation() {
        let text = "Hi @김대리, ping @ana_1 and (@ben-2). Not email a@b.com";
        let got: Vec<&str> = mention_ranges(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(got, vec!["@김대리", "@ana_1", "@ben-2"]);
    }
}
