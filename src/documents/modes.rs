use std::{ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, AppContext as _, ElementId, Entity, Focusable, InteractiveElement,
    IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Styled, Subscription,
    Window, div, prelude::*,
};

use super::{
    counts::{ReadingTime, WordCount},
    markdown::{block_ranges, markdown_highlights},
    render::MarkdownRenderer,
    rich::RichTextEditor,
    suggest::offers,
    toolbar::FixedFormatToolbar,
};
use crate::{
    buttons::SegmentedControl,
    forms::{Choice, Down, InputEvent, Select, TextInput, Up},
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
};

/// How a markdown editor shows its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownMode {
    /// The document as it reads; a pressed block opens as its source.
    Visual,
    /// The markdown, styled as it is typed.
    Source,
    /// The source beside the document it makes.
    Split,
}

impl MarkdownMode {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Visual, "Visual"),
        (Self::Source, "Source"),
        (Self::Split, "Split"),
    ];

    fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(mode, _)| *mode == self)
            .map(|(_, name)| *name)
            .expect("every mode is named")
    }
}

type OnMode = Rc<dyn Fn(MarkdownMode, &mut Window, &mut App)>;

/// The block open as its source: the document it opened in, where, its own field, and whether it adds a block at the end.
struct Open {
    document: String,
    range: Range<usize>,
    input: Entity<TextInput>,
    append: bool,
    _blur: Subscription,
}

#[derive(Default)]
struct Visual {
    open: Option<Open>,
}

/// `range` moved by an edit that wrote `written` bytes over `replaced`, when it lies after it.
fn shifted(range: Range<usize>, replaced: &Range<usize>, written: usize) -> Range<usize> {
    if range.start < replaced.end {
        return range;
    }
    let (start, end) = (
        range.start - replaced.len() + written,
        range.end - replaced.len() + written,
    );
    start..end
}

/// What joins a block added at the end to the text before it.
fn joint(document: &str) -> &'static str {
    if document.is_empty() || document.ends_with("\n\n") {
        ""
    } else if document.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    }
}

/// Writes the open block back over its range as one undo step, and closes it; the range replaced and the bytes written, none when the text left the range.
fn commit(
    state: &Entity<Visual>,
    field: &Entity<TextInput>,
    cx: &mut App,
) -> Option<(Range<usize>, usize)> {
    let open = state.update(cx, |visual, cx| {
        cx.notify();
        visual.open.take()
    })?;
    let written = open.input.read(cx).text().to_string();
    let document = field.read(cx).text().to_string();
    if document != open.document {
        log::error!(
            "markdown editor: the text changed under block {:?}; its edit is dropped",
            open.range
        );
        return None;
    }
    let written = match open.append {
        true if written.is_empty() => return Some((open.range, 0)),
        true => format!("{}{written}", joint(&document)),
        false => written,
    };
    if document[open.range.clone()] != written {
        log::info!("markdown editor: block {:?} written back", open.range);
        field.update(cx, |document, cx| {
            document.select(open.range.clone(), cx);
            document.insert(&written, cx);
        });
    }
    Some((open.range, written.len()))
}

/// Opens the block at `range` in a field of its own, so undo stays with it; the caret at its start or end.
fn open(
    state: &Entity<Visual>,
    field: &Entity<TextInput>,
    range: Range<usize>,
    append: bool,
    at_start: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let document = field.read(cx).text().to_string();
    let source = document[range.clone()].to_string();
    log::info!("markdown editor: block {range:?} opens");
    let input = cx.new(|cx| {
        TextInput::new(window, cx)
            .multi_line(1, usize::MAX)
            .highlighter(markdown_highlights)
    });
    input.update(cx, |input, cx| {
        input.set_text(source, cx);
        if at_start {
            input.select(0..0, cx);
        }
    });
    window.focus(&input.focus_handle(cx), cx);
    let blur = {
        let (state, field) = (state.clone(), field.clone());
        cx.subscribe(&input, move |_, event: &InputEvent, cx| {
            if *event == InputEvent::Blur {
                commit(&state, &field, cx);
            }
        })
    };
    state.update(cx, |visual, cx| {
        visual.open = Some(Open {
            document,
            range,
            input,
            append,
            _blur: blur,
        });
        cx.notify();
    });
}

/// Whether the caret sits on the field's first line, or with `last` its last.
pub(crate) fn at_edge(input: &TextInput, last: bool) -> bool {
    let edge = if last { input.text().len() } else { 0 };
    match (input.bounds_for(input.cursor()), input.bounds_for(edge)) {
        (Some(caret), Some(edge)) => caret.top() == edge.top(),
        _ => false,
    }
}

/// Markdown written three ways: visual, where the document reads as it will and a pressed block opens as its source; source, styled as it is typed; and split, the source beside the document. The toolbar, links, suggestions and counts come with each.
#[derive(IntoElement)]
pub struct MarkdownEditor {
    id: ElementId,
    field: Entity<TextInput>,
    mode: MarkdownMode,
    people: Vec<SharedString>,
    on_mode: Option<OnMode>,
    disabled: bool,
}

impl MarkdownEditor {
    /// Give the field several lines and `markdown_highlights` as its highlighter.
    pub fn new(id: impl Into<ElementId>, field: &Entity<TextInput>, mode: MarkdownMode) -> Self {
        Self {
            id: id.into(),
            field: field.clone(),
            mode,
            people: Vec::new(),
            on_mode: None,
            disabled: false,
        }
    }

    /// Handles `@` suggests.
    pub fn people(mut self, handles: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.people = handles.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_mode(
        mut self,
        handler: impl Fn(MarkdownMode, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_mode = Some(Rc::new(handler));
        self
    }

    /// Keeps source and preview visible while preventing mode and text changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for MarkdownEditor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.field.read(cx).is_disabled() != self.disabled {
            self.field
                .update(cx, |field, cx| field.set_disabled(self.disabled, cx));
        }
        let state =
            window.use_keyed_state((self.id.clone(), "visual"), cx, |_, _| Visual::default());
        let switch = {
            let (state, field, on_mode) = (state.clone(), self.field.clone(), self.on_mode.clone());
            let on_change = move |name: &SharedString, window: &mut Window, cx: &mut App| {
                let (mode, _) = MarkdownMode::ALL
                    .into_iter()
                    .find(|(_, named)| *named == name.as_ref())
                    .expect("a segment names a mode");
                commit(&state, &field, cx);
                log::info!("markdown editor: {name}");
                if let Some(on_mode) = &on_mode {
                    on_mode(mode, window, cx);
                }
            };
            let compact =
                cx.theme().touch_mode && window.viewport_size().width < window.rem_size() * 16.;
            let control = if compact {
                Select::new(
                    (self.id.clone(), "mode"),
                    MarkdownMode::ALL.map(|(_, name)| Choice::new(name, name)),
                )
                .selected(self.mode.name())
                .label("Document mode")
                .size(ControlSize::Sm)
                .disabled(self.disabled)
                .on_change(on_change)
                .into_any_element()
            } else {
                MarkdownMode::ALL
                    .iter()
                    .fold(
                        SegmentedControl::new((self.id.clone(), "mode"), self.mode.name())
                            .size(ControlSize::Sm)
                            .disabled(self.disabled),
                        |switch, (_, name)| switch.segment(*name, *name, None),
                    )
                    .on_change(on_change)
                    .into_any_element()
            };
            div()
                .debug_selector(|| "markdown-mode-choice".into())
                .min_w_0()
                .max_w_full()
                .when(compact, |choice| choice.w_full())
                .child(control)
                .into_any_element()
        };
        match self.mode {
            MarkdownMode::Source => RichTextEditor::new(self.id, &self.field)
                .people(self.people)
                .disabled(self.disabled)
                .toolbar_end(switch)
                .into_any_element(),
            MarkdownMode::Split => {
                let text = SharedString::from(self.field.read(cx).text().to_string());
                RichTextEditor::new(self.id.clone(), &self.field)
                    .people(self.people)
                    .disabled(self.disabled)
                    .toolbar_end(switch)
                    .beside(MarkdownRenderer::new((self.id, "preview"), text))
                    .into_any_element()
            }
            MarkdownMode::Visual => visual(self, state, switch, window, cx),
        }
    }
}

/// The visual body: each block rendered, the open one as its source.
#[path = "modes_visual.rs"]
mod visual;
use visual::visual;

#[cfg(test)]
mod tests;
