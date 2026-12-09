use super::*;

impl BlockEditor {
    /// Adds a block after `after`, or first, and puts the caret in it.
    pub fn insert(
        &mut self,
        after: Option<u64>,
        data: BlockData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> u64 {
        if self.disabled {
            return 0;
        }
        let at = match after {
            None => 0,
            Some(after) => self
                .found(after, "insert after")
                .map_or(self.blocks.len(), |ix| ix + 1),
        };
        self.before_change(cx);
        let key = self.fresh_key();
        let block = self.build(data, key, window, cx);
        log::info!("block editor: {} block at {at}", block.kind.label());
        let end = block
            .fields
            .first()
            .map(|field| field.read(cx).text().len());
        self.blocks.insert(at, block);
        self.after_change(cx);
        self.focus_field(key, 0, end, window, cx);
        key
    }

    /// Changes a block's kind, keeping its first field's text; fields the new kind needs start empty.
    pub fn turn_into(
        &mut self,
        key: u64,
        kind: BlockKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let Some(ix) = self.found(key, "turn") else {
            return;
        };
        self.before_change(cx);
        let first = self.blocks[ix]
            .fields
            .first()
            .map(|field| field.read(cx).text().to_string())
            .unwrap_or_default();
        let mut texts = vec![String::new(); kind.fields()];
        if let Some(text) = texts.first_mut() {
            *text = first;
        }
        log::info!("block editor: block {key} turns into {}", kind.label());
        let mut data = BlockData::new(kind, texts);
        if let Some(id) = self.blocks[ix].id.clone() {
            data = data.id(id);
        }
        if let Some(label) = self.blocks[ix].label.clone() {
            data = data.label(label);
        }
        let block = self.build(data, key, window, cx);
        self.blocks[ix] = block;
        self.after_change(cx);
        self.focus_field(key, 0, None, window, cx);
    }

    /// Changes a block's kind in place, as a to-do's box or a toggle's state does.
    pub fn set_kind(&mut self, key: u64, kind: BlockKind, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let Some(ix) = self.found(key, "set the kind of") else {
            return;
        };
        assert!(
            kind.accepts(self.blocks[ix].fields.len()),
            "set_kind keeps the fields; turn_into changes them"
        );
        self.before_change(cx);
        self.blocks[ix].kind = kind;
        self.after_change(cx);
    }

    pub fn remove(&mut self, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let Some(ix) = self.found(key, "remove") else {
            return;
        };
        self.before_change(cx);
        log::info!("block editor: block {key} removed");
        self.blocks.remove(ix);
        self.after_change(cx);
        if let Some(previous) = ix.checked_sub(1).and_then(|ix| self.blocks.get(ix)) {
            let key = previous.key;
            let end = previous
                .fields
                .first()
                .map(|field| field.read(cx).text().len());
            self.focus_field(key, 0, end, window, cx);
        }
    }

    pub fn duplicate(&mut self, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.found(key, "duplicate") else {
            return;
        };
        let data = self.snapshot(cx).blocks[ix].1.clone();
        self.insert(Some(key), data, window, cx);
    }

    /// Moves the block at `from` to place `to`.
    pub fn move_block(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        if from >= self.blocks.len() {
            log::error!(
                "block editor: no block at {from} of {} to move",
                self.blocks.len()
            );
            return;
        }
        self.before_change(cx);
        log::info!("block editor: block moved from {from} to {to}");
        let block = self.blocks.remove(from);
        self.blocks.insert(to.min(self.blocks.len()), block);
        self.after_change(cx);
    }

    /// Whether `key`'s field `field` holds focus.
    pub(crate) fn focused(&self, window: &Window, cx: &App) -> Option<(u64, usize)> {
        self.blocks.iter().find_map(|block| {
            block
                .fields
                .iter()
                .position(|field| field.focus_handle(cx).is_focused(window))
                .map(|ix| (block.key, ix))
        })
    }
}
