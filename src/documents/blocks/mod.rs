mod content;
mod edit;
mod export;
mod import;
mod keys;
mod kind;
mod media;
mod span;
mod table;
#[cfg(all(test, feature = "test-support"))]
mod tests;
mod view;

use std::{collections::HashMap, rc::Rc};

use gpui::{
    App, AppContext as _, Context, Entity, EntityId, EventEmitter, Focusable, Global, ScrollHandle,
    SharedString, Subscription, Window,
};

pub use kind::{Align, BlockKind, Media};
pub(crate) use kind::{matching, shortcut};
pub(crate) use media::source;

use super::markdown::markdown_highlights;
use crate::forms::{History, InputEvent, TextInput, code_highlights};

mod data;
pub(super) use data::Block;
pub use data::{BlockData, BlockEvent};
use data::{RenderDiagram, Snapshot, SyncedTexts};
mod ops;

/// A document of blocks, Notion-like, that fills its box and scrolls, keeping the caret in view: prose, lists and to-dos, quotes and callouts, toggles, code, math, diagrams, dividers, tables, media, columns and synced blocks. Markdown at a paragraph's start changes its kind; `/` offers every kind; `@` and `:` suggest people and emoji; blocks drag by their handle. Undo covers text and structure alike.
pub struct BlockEditor {
    pub(crate) blocks: Vec<Block>,
    pub(super) next: u64,
    history: History<Snapshot>,
    current: Snapshot,
    /// The field that last held focus, as block and field.
    caret: Option<(u64, usize)>,
    /// The selection the last edit in a field replaced.
    typed_from: Option<(u64, usize, std::ops::Range<usize>)>,
    pub(crate) people: Vec<SharedString>,
    pub(crate) diagram: Option<RenderDiagram>,
    pub(super) disabled: bool,
    scroll: ScrollHandle,
    across: span::Across,
    /// The caret last brought into view: field, selection and length.
    revealed: Option<(EntityId, std::ops::Range<usize>, usize)>,
    _synced: Subscription,
}

impl EventEmitter<BlockEvent> for BlockEditor {}

impl BlockEditor {
    pub fn new(blocks: Vec<BlockData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let synced = cx.observe_global_in::<SyncedTexts>(window, |editor, _, cx| editor.pull(cx));
        let mut editor = Self {
            blocks: Vec::new(),
            next: 0,
            history: History::default(),
            current: Snapshot {
                blocks: Vec::new(),
                caret: None,
            },
            caret: None,
            typed_from: None,
            people: Vec::new(),
            diagram: None,
            disabled: false,
            scroll: ScrollHandle::new(),
            across: span::Across::default(),
            revealed: None,
            _synced: synced,
        };
        for data in blocks {
            let key = editor.fresh_key();
            let block = editor.build(data, key, window, cx);
            editor.blocks.push(block);
        }
        editor.current = editor.snapshot(cx);
        editor
    }

    /// Handles `@` suggests.
    pub fn people(mut self, handles: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.people = handles.into_iter().map(Into::into).collect();
        self
    }

    /// Draws diagram blocks: their source to SVG, or an error to show in its place.
    pub fn diagrams(
        mut self,
        render: impl Fn(&str, &App) -> Result<String, String> + 'static,
    ) -> Self {
        self.diagram = Some(Rc::new(render));
        self
    }

    /// Prevents user edits while keeping the document scrollable.
    pub fn disabled(mut self, disabled: bool, cx: &mut Context<Self>) -> Self {
        self.set_disabled(disabled, cx);
        self
    }

    /// Changes editability after construction while keeping the document scrollable.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled == disabled {
            return;
        }
        self.disabled = disabled;
        for block in &self.blocks {
            for field in &block.fields {
                field.update(cx, |field, cx| field.set_disabled(disabled, cx));
            }
        }
        cx.notify();
    }

    /// Marks the editable fields required and, when present, exposes `error` as their invalid description.
    pub fn set_validation(&mut self, required: bool, error: Option<&str>, cx: &mut Context<Self>) {
        let invalid = error.is_some();
        let description: SharedString = error.unwrap_or_default().into();
        for block in &self.blocks {
            for (field_ix, field) in block.fields.iter().enumerate() {
                let identifier = format!("block-{}-{field_ix}", block.key).into();
                let description = description.clone();
                field.update(cx, |field, cx| {
                    field.set_accessibility(identifier, description, required, invalid, None, 0, cx)
                });
            }
        }
        cx.notify();
    }

    /// The document as it stands.
    pub fn blocks(&self, cx: &App) -> Vec<BlockData> {
        self.snapshot(cx)
            .blocks
            .into_iter()
            .map(|(_, data)| data)
            .collect()
    }

    /// A field for `kind`: inline markdown styled as typed, or code colored as code.
    fn field(
        kind: &BlockKind,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextInput> {
        let code = *kind == BlockKind::Code;
        let field = cx.new(|cx| {
            let hint = match kind {
                BlockKind::Paragraph | BlockKind::Table { .. } => "",
                kind => kind.placeholder(),
            };
            let field = TextInput::new(window, cx)
                .multi_line(1, usize::MAX)
                .placeholder(hint);
            match (code, kind.is_source()) {
                (true, _) => field.highlighter(code_highlights),
                (false, true) => field,
                (false, false) => field.highlighter(markdown_highlights),
            }
        });
        field.update(cx, |field, cx| field.set_text(text, cx));
        field
    }

    pub(super) fn fresh_key(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    pub(super) fn build(
        &mut self,
        data: BlockData,
        key: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Block {
        assert!(
            data.kind.accepts(data.texts.len()),
            "a {} block cannot hold {} fields",
            data.kind.label(),
            data.texts.len()
        );
        let mut texts = data.texts;
        if let BlockKind::Synced(name) = &data.kind {
            let shared = cx
                .try_global::<SyncedTexts>()
                .and_then(|synced| synced.0.get(name).cloned());
            match shared {
                Some(shared) => texts[0] = shared,
                None => {
                    cx.default_global::<SyncedTexts>()
                        .0
                        .insert(name.clone(), texts[0].clone());
                }
            }
        }
        let fields: Vec<Entity<TextInput>> = texts
            .iter()
            .map(|text| Self::field(&data.kind, text, window, cx))
            .collect();
        let changes = fields
            .iter()
            .map(|field| Self::watch(key, field, window, cx))
            .collect();
        let block = Block {
            key,
            id: data.id,
            label: data.label,
            kind: data.kind,
            fields,
            _changes: changes,
        };
        if self.disabled {
            for field in &block.fields {
                field.update(cx, |field, cx| field.set_disabled(true, cx));
            }
        }
        block
    }

    pub(super) fn watch(
        key: u64,
        field: &Entity<TextInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(field, window, move |editor, field, event, window, cx| {
            editor.on_field(key, field, *event, window, cx)
        })
    }

    /// Adds an empty field to a block, at `at` or last.
    pub(crate) fn add_field(
        &mut self,
        key: u64,
        at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.index(key) else {
            return;
        };
        let field = Self::field(&self.blocks[ix].kind, "", window, cx);
        let watched = Self::watch(key, &field, window, cx);
        let block = &mut self.blocks[ix];
        let at = at.unwrap_or(block.fields.len());
        block.fields.insert(at, field);
        block._changes.insert(at, watched);
    }

    pub(crate) fn remove_field(&mut self, key: u64, field: usize) {
        let Some(ix) = self.index(key) else {
            return;
        };
        let block = &mut self.blocks[ix];
        block.fields.remove(field);
        drop(block._changes.remove(field));
    }

    fn on_field(
        &mut self,
        key: u64,
        field: &Entity<TextInput>,
        event: InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.index(key) else {
            return;
        };
        match event {
            InputEvent::Changed => {
                let at = self.blocks[ix].fields.iter().position(|each| each == field);
                if at.is_some_and(|at| self.span_takes(key, at, window, cx)) {
                    return;
                }
                let typed = field.focus_handle(cx).is_focused(window);
                if typed
                    && self.blocks[ix].kind == BlockKind::Paragraph
                    && let Some((kind, length)) = shortcut(field.read(cx).text())
                    && field.read(cx).cursor() == length
                {
                    log::info!(
                        "block editor: markdown turns block {key} into {}",
                        kind.label()
                    );
                    field.update(cx, |field, cx| {
                        field.select(0..length, cx);
                        field.insert("", cx);
                    });
                    self.turn_into(key, kind, window, cx);
                    return;
                }
                if let BlockKind::Synced(name) = &self.blocks[ix].kind {
                    let text = field.read(cx).text().to_string();
                    let shared = cx
                        .try_global::<SyncedTexts>()
                        .and_then(|synced| synced.0.get(name));
                    if shared != Some(&text) {
                        log::info!("block editor: synced {name} written");
                        cx.default_global::<SyncedTexts>()
                            .0
                            .insert(name.clone(), text);
                    }
                }
                let at = self.blocks[ix].fields.iter().position(|each| each == field);
                self.typed_from = at.map(|at| (key, at, field.read(cx).edited_from()));
                self.settle(true, cx);
            }
            InputEvent::Focus => {
                self.caret = self.blocks[ix]
                    .fields
                    .iter()
                    .position(|each| each == field)
                    .map(|at| (key, at));
                if field.read(cx).is_empty() {
                    let hint = self.blocks[ix].kind.placeholder();
                    field.update(cx, |field, cx| field.set_placeholder(hint, cx));
                }
            }
            InputEvent::Blur if self.blocks[ix].kind == BlockKind::Paragraph => {
                field.update(cx, |field, cx| field.set_placeholder("", cx));
            }
            _ => {}
        }
    }

    /// Takes in synced text written elsewhere.
    pub(super) fn pull(&mut self, cx: &mut Context<Self>) {
        let shared: Vec<(Entity<TextInput>, String)> = self
            .blocks
            .iter()
            .filter_map(|block| match &block.kind {
                BlockKind::Synced(name) => cx
                    .try_global::<SyncedTexts>()
                    .and_then(|synced| synced.0.get(name))
                    .map(|text| (block.fields[0].clone(), text.clone())),
                _ => None,
            })
            .collect();
        for (field, text) in shared {
            if field.read(cx).text() != text {
                log::debug!("block editor: synced text arrived");
                field.update(cx, |field, cx| field.set_text(text, cx));
            }
        }
    }

    pub(crate) fn focus_field(
        &self,
        key: u64,
        field: usize,
        at: Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(ix) = self.index(key) else {
            return;
        };
        let Some(field) = self.blocks[ix].fields.get(field) else {
            return;
        };
        if let Some(at) = at {
            field.update(cx, |field, cx| field.select(at..at, cx));
        }
        window.focus(&field.focus_handle(cx), cx);
    }
}
