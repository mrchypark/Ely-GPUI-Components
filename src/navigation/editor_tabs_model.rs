use super::*;

#[derive(Clone, Debug)]
pub struct EditorTab {
    pub(super) id: SharedString,
    pub(super) title: SharedString,
    pub(super) icon: Option<IconName>,
    pub(super) dirty: bool,
    pub(super) pinned: bool,
    pub(super) preview: bool,
    pub(super) closable: bool,
    pub(super) pinnable: bool,
    pub(super) content: Option<SharedString>,
    pub(super) disabled: bool,
}

impl EditorTab {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            dirty: false,
            pinned: false,
            preview: false,
            // Existing callers have always received a close affordance.
            closable: true,
            pinnable: false,
            content: None,
            disabled: false,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Unsaved work: a dot beside the touch close button, or replaced by it on desktop hover.
    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    /// A pin in place of the close button.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self.pinnable = pinned;
        self.closable = !pinned;
        self
    }

    /// A tab the next preview replaces, shown in italics.
    pub fn preview(mut self, preview: bool) -> Self {
        self.preview = preview;
        self
    }

    /// Whether this tab exposes its close control. Defaults to true for compatibility.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Whether this tab exposes a pin toggle independently from its close control.
    pub fn pinnable(mut self, pinnable: bool) -> Self {
        self.pinnable = pinnable;
        self
    }

    /// Optional selected-tab content. Tabs without content keep the compact strip-only layout.
    pub fn content(mut self, content: impl Into<SharedString>) -> Self {
        self.content = Some(content.into());
        self
    }
}

pub(super) struct TabDrag {
    pub(super) owner: EntityId,
    pub(super) from: usize,
}

pub(super) type OnTab = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OnReorder = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;
pub(super) type OnAdd = Rc<dyn Fn(&mut Window, &mut App)>;

/// Document tabs: close, pin, drag to reorder, keep a preview. Every tab is listed at the end.
#[derive(IntoElement)]
pub struct EditorTabs {
    pub(super) id: ElementId,
    pub(super) tabs: Vec<EditorTab>,
    pub(super) selected: Option<SharedString>,
    pub(super) on_select: Option<OnTab>,
    pub(super) on_close: Option<OnTab>,
    pub(super) on_pin: Option<OnTab>,
    pub(super) on_keep: Option<OnTab>,
    pub(super) on_reorder: Option<OnReorder>,
    pub(super) add_label: Option<SharedString>,
    pub(super) on_add: Option<OnAdd>,
    pub(super) disabled: bool,
}

impl EditorTabs {
    pub fn new(id: impl Into<ElementId>, tabs: impl IntoIterator<Item = EditorTab>) -> Self {
        Self {
            id: id.into(),
            tabs: tabs.into_iter().collect(),
            selected: None,
            on_select: None,
            on_close: None,
            on_pin: None,
            on_keep: None,
            on_reorder: None,
            add_label: None,
            on_add: None,
            disabled: false,
        }
    }

    pub fn selected(mut self, id: impl Into<SharedString>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Shows every tab without allowing selection, close, pin, or reorder actions.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// The close button, a middle click, or the button over a dirty dot.
    pub fn on_close(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// The pin on a pinned tab, which unpins it.
    pub fn on_pin(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pin = Some(Rc::new(handler));
        self
    }

    /// A double click on a preview tab, which keeps it open.
    pub fn on_keep(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_keep = Some(Rc::new(handler));
        self
    }

    /// Reports `(from, to)` when a tab is dropped on another.
    pub fn on_reorder(
        mut self,
        handler: impl Fn(usize, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(handler));
        self
    }

    /// Shows the web-contract new-file control. It is opt-in so existing callers keep their UI.
    pub fn add_label(mut self, label: impl Into<SharedString>) -> Self {
        self.add_label = Some(label.into());
        self
    }

    /// Invoked by the opt-in new-file control. Controlled callers own the new tab state.
    pub fn on_add(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }
}

pub(super) fn run(
    handler: &Option<OnTab>,
    what: &str,
    id: &SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    log::info!("editor tabs: {what} {id}");
    if let Some(handler) = handler {
        handler(id, window, cx);
    }
}
