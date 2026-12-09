use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, Point, RenderOnce, SharedString, Stateful, StyleRefinement,
    Styled, Window, div, prelude::*,
};
use smallvec::SmallVec;

use super::{
    menu::{Open, Spot, hang, measure_host},
    model::Menu,
};
use crate::{
    buttons::{Button, ButtonGroup, ButtonVariant, IconButton},
    forms::TextInput,
    primitives::{IconName, Pressable},
    theme::ActiveTheme,
};

pub(crate) type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

fn state(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Open> {
    window.use_keyed_state((id.clone(), "menu"), cx, |_, _| Open::default())
}

/// Toggles the menu under the host; a keyboard press marks its first row.
fn toggle(state: &Entity<Open>, menu: &Menu, spot: Spot, cx: &App) -> Click {
    let (state, menu, open) = (state.clone(), menu.clone(), state.read(cx).is_open());
    Rc::new(move |event, window, cx| {
        if open {
            Open::close(&state, window, cx);
        } else {
            Open::show(&state, &menu, spot, event.is_keyboard(), cx);
        }
    })
}

/// A trigger, the canvas that measures it, and its menu while open.
fn host(
    id: ElementId,
    trigger: impl IntoElement,
    menu: &Menu,
    state: &Entity<Open>,
    field: Option<&Entity<TextInput>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    div()
        .id(id.clone())
        .relative()
        .flex_none()
        .child(trigger)
        .child(measure_host(state.clone(), true))
        .children(hang(&id, menu, state, field, window, cx))
}

/// A menu under a trigger of the caller's making, which runs `click` when pressed.
pub(crate) fn menu_under(
    id: ElementId,
    menu: &Menu,
    trigger: impl FnOnce(Click) -> AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let state = state(&id, window, cx);
    let click = toggle(&state, menu, Spot::Under, cx);
    host(id, trigger(click), menu, &state, None, window, cx)
}

/// A button that opens a menu under it.
#[derive(IntoElement)]
pub struct DropdownMenu {
    close_when_unusable: bool,
    disabled: bool,
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    prefer_above: bool,
    variant: ButtonVariant,
    menu: Menu,
}

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, menu: Menu) -> Self {
        Self {
            close_when_unusable: false,
            disabled: false,
            id: id.into(),
            label: label.into(),
            icon: None,
            prefer_above: false,
            variant: ButtonVariant::Secondary,
            menu,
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

    /// Prefer placing the menu above its trigger when there is room.
    pub fn prefer_above(mut self, prefer_above: bool) -> Self {
        self.prefer_above = prefer_above;
        self
    }

    pub(crate) fn close_when_unusable(mut self) -> Self {
        self.close_when_unusable = true;
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = state(&self.id, window, cx);
        let unavailable = self.close_when_unusable
            && self
                .menu
                .usable_bounds
                .map(|bounds| super::placement::area(bounds, window.viewport_size()))
                .is_some_and(|bounds| {
                    bounds.size.width <= Pixels::ZERO || bounds.size.height <= Pixels::ZERO
                });
        if self.disabled && state.read(cx).is_open() {
            Open::close_disabled(&state, window, cx);
        } else if unavailable && state.read(cx).is_open() {
            Open::close(&state, window, cx);
        }
        let spot = if self.prefer_above {
            Spot::Above
        } else {
            Spot::Under
        };
        let click = toggle(&state, &self.menu, spot, cx);
        let button = Button::new((self.id.clone(), "button"), self.label)
            .disabled(self.disabled || unavailable)
            .variant(self.variant)
            .trailing_icon(IconName::ChevronDown)
            .when_some(self.icon, |button, icon| button.icon(icon))
            .on_click(move |event, window, cx| click(event, window, cx));
        host(self.id, button, &self.menu, &state, None, window, cx)
    }
}

/// An icon button that opens a menu of what did not fit.
#[derive(IntoElement)]
pub struct OverflowMenu {
    id: ElementId,
    disabled: bool,
    menu: Menu,
    icon: IconName,
    tooltip: SharedString,
}

impl OverflowMenu {
    pub fn new(id: impl Into<ElementId>, menu: Menu) -> Self {
        Self {
            id: id.into(),
            disabled: false,
            menu,
            icon: IconName::Ellipsis,
            tooltip: "More".into(),
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = tooltip.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for OverflowMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = state(&self.id, window, cx);
        if self.disabled && state.read(cx).is_open() {
            Open::close_disabled(&state, window, cx);
        }
        let click = toggle(&state, &self.menu, Spot::Under, cx);
        let button = IconButton::new((self.id.clone(), "button"), self.icon)
            .disabled(self.disabled)
            .variant(ButtonVariant::Ghost)
            .tooltip(self.tooltip)
            .on_click(move |event, window, cx| click(event, window, cx));
        host(self.id, button, &self.menu, &state, None, window, cx)
    }
}

/// A button's main action, and related ones in a menu under its arrow.
#[derive(IntoElement)]
pub struct SplitButton {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    menu: Menu,
    disabled: bool,
    on_click: Option<Click>,
}

impl SplitButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, menu: Menu) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::Secondary,
            menu,
            disabled: false,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The main action.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = state(&self.id, window, cx);
        if self.disabled && state.read(cx).is_open() {
            Open::close_disabled(&state, window, cx);
        }
        let click = toggle(&state, &self.menu, Spot::Under, cx);
        let (shut, run) = (state.clone(), self.on_click);
        let disabled = self.disabled;
        let main = Button::new((self.id.clone(), "main"), self.label)
            .variant(self.variant)
            .disabled(disabled)
            .on_click(move |event, window, cx| {
                if disabled {
                    return;
                }
                if shut.read(cx).is_open() {
                    Open::close(&shut, window, cx);
                }
                if let Some(run) = &run {
                    run(event, window, cx);
                }
            });
        let more = Button::new((self.id.clone(), "more"), "")
            .variant(self.variant)
            .disabled(self.disabled)
            .icon(IconName::ChevronDown)
            .on_click(move |event, window, cx| click(event, window, cx));
        host(
            self.id,
            ButtonGroup::new().button(main).button(more),
            &self.menu,
            &state,
            None,
            window,
            cx,
        )
    }
}

/// Its children, and a menu that opens at the pointer on a right click or touch long press. Styles size the host, so a list inside can fill it.
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    menu: Menu,
    disabled: bool,
    request: Option<Option<(u64, Point<Pixels>)>>,
    children: SmallVec<[AnyElement; 2]>,
    base: Div,
}

impl ContextMenu {
    pub fn new(id: impl Into<ElementId>, menu: Menu) -> Self {
        Self {
            id: id.into(),
            menu,
            disabled: false,
            request: None,
            children: SmallVec::new(),
            base: div(),
        }
    }

    /// Opens on the owner's numbered request, not a right click.
    pub fn manual(mut self, request: Option<(u64, Point<Pixels>)>) -> Self {
        self.request = Some(request);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = state(&self.id, window, cx);
        if self.disabled && state.read(cx).is_open() {
            Open::close_disabled(&state, window, cx);
        }
        if !self.disabled
            && let Some(Some((number, at))) = self.request
        {
            let asked = window.use_keyed_state((self.id.clone(), "asked"), cx, |_, _| None);
            if *asked.read(cx) != Some(number) {
                asked.update(cx, |asked, _| *asked = Some(number));
                log::info!("context menu {:?}: asked at {at:?}", self.id);
                Open::show(&state, &self.menu, Spot::At(at), false, cx);
            }
        }
        let (open, shut, menu) = (state.clone(), state.clone(), self.menu.clone());
        let touch = !self.disabled && cx.theme().touch_mode && self.request.is_none();
        let touch_open = open.clone();
        let touch_menu = menu.clone();
        self.base
            .id(self.id.clone())
            .relative()
            .when(!self.disabled && self.request.is_none(), |host| {
                host.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    window.prevent_default();
                    log::info!("context menu: at {:?}", event.position);
                    Open::show(&open, &menu, Spot::At(event.position), false, cx);
                })
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if shut.read(cx).is_open() {
                    window.prevent_default();
                    Open::close(&shut, window, cx);
                }
            })
            .when(touch, |host| {
                host.child(
                    Pressable::new((self.id.clone(), "touch"), |_, _, _| {
                        div().absolute().size_full().into_any_element()
                    })
                    .absolute()
                    .size_full()
                    .on_long_press(move |window, cx| {
                        let at = window.mouse_position();
                        log::info!("context menu: touch long press at {at:?}");
                        Open::show(&touch_open, &touch_menu, Spot::At(at), false, cx);
                    }),
                )
            })
            .children(self.children)
            .child(measure_host(state.clone(), false))
            .children(hang(&self.id, &self.menu, &state, None, window, cx))
    }
}

/// A button that opens a menu headed by a filter field. Typing narrows the rows, best first, and marks the letters that matched.
#[derive(IntoElement)]
pub struct SearchableMenu {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    placeholder: SharedString,
    menu: Menu,
    disabled: bool,
}

impl SearchableMenu {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, menu: Menu) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            placeholder: "Filter".into(),
            menu,
            disabled: false,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for SearchableMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = state(&self.id, window, cx);
        if self.disabled && state.read(cx).is_open() {
            Open::close(&state, window, cx);
        }
        let field = state.read(cx).is_open().then(|| {
            let placeholder = self.placeholder.clone();
            window.use_keyed_state((self.id.clone(), "filter"), cx, move |window, cx| {
                TextInput::new(window, cx).placeholder(placeholder)
            })
        });
        let query = field
            .as_ref()
            .map(|field| field.read(cx).text().trim().to_string());
        let shown = match &query {
            Some(query) => self.menu.filtered(query),
            None => self.menu.clone(),
        };
        let last = window.use_keyed_state((self.id.clone(), "query"), cx, |_, _| None::<String>);
        if *last.read(cx) != query {
            last.update(cx, |last, _| *last = query.clone());
            if query.is_some() {
                log::info!(
                    "searchable menu {:?}: {} rows fit",
                    self.id,
                    shown.entries.len()
                );
                Open::restart(&state, &shown, cx);
            }
        }
        let click = toggle(&state, &shown, Spot::Under, cx);
        let button = Button::new((self.id.clone(), "button"), self.label)
            .trailing_icon(IconName::ChevronDown)
            .when_some(self.icon, |button, icon| button.icon(icon))
            .disabled(self.disabled)
            .when(!self.disabled, |button| {
                button.on_click(move |event, window, cx| click(event, window, cx))
            });
        host(self.id, button, &shown, &state, field.as_ref(), window, cx)
    }
}
