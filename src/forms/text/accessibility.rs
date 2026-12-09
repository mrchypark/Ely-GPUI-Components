//! Additional semantics for the same text-input element and focus owner.
use gpui::{
    App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    Role, SharedString, Stateful, Window,
};

#[derive(Clone, Default)]
pub(crate) struct Semantics {
    pub identifier: SharedString,
    pub description: SharedString,
    pub required: bool,
    pub invalid: bool,
    pub disabled: bool,
    pub read_only: bool,
    pub role: Option<Role>,
}

pub(crate) struct AccessibleElement {
    pub body: Stateful<Div>,
    pub semantics: Semantics,
}

impl Element for AccessibleElement {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;
    fn id(&self) -> Option<ElementId> {
        self.body.id()
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        self.body.source_location()
    }
    fn a11y_role(&self) -> Option<Role> {
        self.semantics.role.or_else(|| self.body.a11y_role())
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.body.write_a11y_info(node);
        if !self.semantics.identifier.is_empty() {
            node.set_author_id(self.semantics.identifier.to_string());
        }
        if !self.semantics.description.is_empty() {
            node.set_description(self.semantics.description.to_string());
        }
        if self.semantics.disabled {
            node.set_disabled();
        }
        if self.semantics.read_only {
            node.set_read_only();
        }
        if self.semantics.required {
            node.set_required();
        }
        if self.semantics.invalid {
            node.set_invalid(gpui::accesskit::Invalid::True);
        }
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.body.request_layout(id, inspector, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.body.prepaint(id, inspector, bounds, state, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.body
            .paint(id, inspector, bounds, state, prepaint, window, cx)
    }
}
