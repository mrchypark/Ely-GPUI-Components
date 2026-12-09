use super::*;

/// A block as the editor gives it out and takes it in: its kind and the text of each of its fields.
#[derive(Clone, Debug, PartialEq)]

pub struct BlockData {
    pub id: Option<SharedString>,
    pub label: Option<SharedString>,
    pub kind: BlockKind,
    pub texts: Vec<String>,
}

impl BlockData {
    pub fn new(kind: BlockKind, texts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let texts: Vec<String> = texts.into_iter().map(Into::into).collect();
        assert!(
            kind.accepts(texts.len()),
            "a {} block cannot hold {} fields",
            kind.label(),
            texts.len()
        );
        Self {
            id: None,
            label: None,
            kind,
            texts,
        }
    }

    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// What a block editor tells its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockEvent {
    Changed,
}

/// Renders a diagram's source to SVG, or says what is wrong with it.
pub(crate) type RenderDiagram = Rc<dyn Fn(&str, &App) -> Result<String, String>>;

/// Text shared by synced blocks, by name, across every editor in the app.
#[derive(Default)]
pub(super) struct SyncedTexts(pub(super) HashMap<SharedString, String>);

impl Global for SyncedTexts {}

pub(crate) struct Block {
    pub key: u64,
    pub id: Option<SharedString>,
    pub label: Option<SharedString>,
    pub kind: BlockKind,
    pub fields: Vec<Entity<TextInput>>,
    pub(super) _changes: Vec<Subscription>,
}

/// The whole document as undo keeps it, and where the caret was: block, field and selection.
#[derive(Clone, Debug)]
pub(super) struct Snapshot {
    pub(super) blocks: Vec<(u64, BlockData)>,
    pub(super) caret: Option<(u64, usize, std::ops::Range<usize>)>,
}
