use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, EntityId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window, canvas, div, prelude::*,
};

use super::TabOverflowMenu;
use crate::{
    buttons::{ButtonVariant, IconButton},
    forms::{A11yDisabled, Choice, Select},
    i18n,
    primitives::{DragGhost, Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize, TextSize},
};

/// One open document: its id, title and state.
#[path = "editor_tabs_model.rs"]
mod model;
pub use model::{EditorTab, EditorTabs};
use model::{TabDrag, run};
#[path = "editor_tabs_compact.rs"]
mod compact;
use compact::compact_controls;

impl RenderOnce for EditorTabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let all_tabs = self.tabs;
        let focuses: Vec<_> = all_tabs
            .iter()
            .map(|tab| {
                window
                    .use_keyed_state(
                        (self.id.clone(), format!("focus-{}", tab.id)),
                        cx,
                        |_, cx| cx.focus_handle(),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        let owner = window
            .use_keyed_state((self.id.clone(), "drag"), cx, |_, _| ())
            .entity_id();
        let scroll = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let chosen = self
            .selected
            .as_ref()
            .and_then(|id| all_tabs.iter().position(|tab| tab.id == *id));
        let followed = window.use_keyed_state((self.id.clone(), "followed"), cx, |_, _| {
            None::<Option<SharedString>>
        });
        let follow = (followed.read(cx).as_ref() != Some(&self.selected))
            .then(|| (followed, self.selected.clone(), scroll.clone()));
        let theme = cx.theme();
        let colors = &theme.colors;
        let wide = theme.tab_width().1;
        let disabled = self.disabled;
        let compact = theme.touch_mode
            && window.viewport_size().width
                < theme.touch_compact_width().max(window.rem_size() * 37.5);
        let tabs: Vec<AnyElement> = all_tabs
            .iter()
            .enumerate()
            .map(|(ix, tab)| {
                let disabled = disabled || tab.disabled;
                let on = chosen == Some(ix);
                let group = SharedString::from(format!("editor-tab-{}", tab.id));
                let fg = if on { colors.fg } else { colors.fg_muted };
                let (select, keep, close) = (
                    self.on_select.clone(),
                    self.on_keep.clone(),
                    self.on_close.clone(),
                );
                let middle_close = close.clone();
                let (id, middle_id, preview) = (tab.id.clone(), tab.id.clone(), tab.preview);
                let pin_slot_id = tab.id.clone();
                let pin_slot = tab.pinnable.then(|| {
                    let pin = self.on_pin.clone();
                    let pin_id = tab.id.clone();
                    let pin_action = if tab.pinned { "unpin" } else { "pin" };
                    div()
                        .flex_none()
                        .size(theme.control_height(ControlSize::Sm))
                        .when(theme.touch_mode, |slot| {
                            slot.size(
                                theme.touch_minimum(
                                    theme
                                        .control_height(ControlSize::Sm)
                                        .to_pixels(window.rem_size()),
                                ),
                            )
                        })
                        .debug_selector(move || format!("editor-pin-{pin_id}"))
                        .child(
                            IconButton::new(("pin", ix), IconName::Pin)
                                .size(ControlSize::Sm)
                                .variant(ButtonVariant::Ghost)
                                .tooltip(if tab.pinned { "Unpin" } else { "Pin" })
                                .disabled(disabled)
                                .when(!disabled, |button| {
                                    button.on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        run(&pin, pin_action, &pin_slot_id, window, cx);
                                    })
                                }),
                        )
                });
                let close_slot = tab.closable.then(|| {
                    let close_slot_id = tab.id.clone();
                    let close_button = {
                        let close = self.on_close.clone();
                        IconButton::new(("close", ix), IconName::X)
                            .size(ControlSize::Sm)
                            .variant(ButtonVariant::Ghost)
                            .tooltip(i18n::text(cx, "dialog.close", &[]))
                            .disabled(disabled)
                            .when(!disabled, |button| {
                                button.on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    run(&close, "close", &close_slot_id, window, cx);
                                })
                            })
                    };
                    let hidden = !theme.touch_mode && (tab.dirty || !on);
                    let close_id = tab.id.clone();
                    let dot_id = tab.id.clone();
                    div()
                        .relative()
                        .flex_none()
                        .size(theme.control_height(ControlSize::Sm))
                        .when(theme.touch_mode, |slot| {
                            slot.size(
                                theme.touch_minimum(
                                    theme
                                        .control_height(ControlSize::Sm)
                                        .to_pixels(window.rem_size()),
                                ),
                            )
                        })
                        .debug_selector(move || format!("editor-close-{close_id}"))
                        .when(tab.dirty && !theme.touch_mode, |slot| {
                            slot.child(
                                div()
                                    .absolute()
                                    .size_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .group_hover(group.clone(), |style| style.invisible())
                                    .child(
                                        div()
                                            .debug_selector(move || {
                                                format!("editor-dirty-{dot_id}")
                                            })
                                            .size(theme.status_dot())
                                            .rounded_full()
                                            .bg(fg),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .size_full()
                                // Clear, not hidden: it still takes a press.
                                .when(hidden, |cover| {
                                    cover
                                        .opacity(0.)
                                        .group_hover(group.clone(), |style| style.opacity(1.))
                                })
                                .child(close_button),
                        )
                        .into_any_element()
                });
                let slot = div()
                    .flex()
                    .flex_none()
                    .children(pin_slot)
                    .children(close_slot);
                let reorder = self.on_reorder.clone();
                let keyboard_reorder = reorder.clone();
                let tab_count = all_tabs.len();
                let focus = focuses[ix].clone();
                let (title, icon, edge) = (tab.title.clone(), tab.icon, colors.focus);
                let tab_id = tab.id.clone();
                let tab_group_id = tab.id.clone();
                let primary = div()
                    .id(tab.id.clone())
                    .debug_selector(move || format!("editor-tab-{tab_id}"))
                    .role(Role::Tab)
                    .aria_selected(on)
                    .aria_label(tab.title.clone())
                    .flex()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .gap_1p5()
                    .pl_3()
                    .when(theme.touch_mode, |el| {
                        el.min_w(
                            theme.touch_minimum(
                                theme
                                    .control_height(ControlSize::Lg)
                                    .to_pixels(window.rem_size()),
                            ),
                        )
                    })
                    .when(!disabled, |el| {
                        el.track_focus(&focus)
                            .tab_index(if on { 0 } else { -1 })
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                window.focus(&focus, cx);
                                window.prevent_default()
                            })
                            .when_some(keyboard_reorder, |el, reorder| {
                                el.on_key_down(move |event, window, cx| {
                                    if !event.keystroke.modifiers.alt {
                                        return;
                                    }
                                    let target = match event.keystroke.key.as_str() {
                                        "left" => ix.checked_sub(1),
                                        "right" => (ix + 1 < tab_count).then_some(ix + 1),
                                        _ => None,
                                    };
                                    if let Some(target) = target {
                                        cx.stop_propagation();
                                        reorder(ix, target, window, cx);
                                    }
                                })
                            })
                            .when(tab.closable, |el| {
                                el.on_mouse_down(MouseButton::Middle, move |_, window, cx| {
                                    run(&middle_close, "close", &middle_id, window, cx)
                                })
                            })
                            .on_click(move |event, window, cx| {
                                if preview && event.click_count() == 2 {
                                    run(&keep, "keep", &id, window, cx);
                                } else {
                                    run(&select, "select", &id, window, cx);
                                }
                            })
                            .when_some(reorder, |el, reorder| {
                                el.on_drag(TabDrag { owner, from: ix }, move |_, _, _, cx| {
                                    DragGhost::new(title.clone(), icon, cx)
                                })
                                .drag_over::<TabDrag>(move |style, drag, _, _| {
                                    if drag.owner == owner {
                                        style.border_color(edge)
                                    } else {
                                        style
                                    }
                                })
                                .on_drop(
                                    move |drag: &TabDrag, window, cx| {
                                        if drag.owner == owner && drag.from != ix {
                                            log::info!("editor tabs: move {} -> {ix}", drag.from);
                                            reorder(drag.from, ix, window, cx);
                                        }
                                    },
                                )
                            })
                    })
                    .when_some(tab.icon, |el, icon| {
                        el.child(Icon::new(icon).size(IconSize::Sm).color(fg))
                    })
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(tab.title.clone()),
                    )
                    .when(theme.touch_mode && tab.dirty, |el| {
                        el.child(
                            div()
                                .flex_none()
                                .debug_selector(move || format!("editor-touch-dirty-{}", tab.id))
                                .size(theme.status_dot())
                                .rounded_full()
                                .bg(fg),
                        )
                    });
                let primary = if disabled {
                    A11yDisabled::new(primary).into_any_element()
                } else {
                    primary.into_any_element()
                };
                div()
                    .id((self.id.clone(), format!("tab-group-{}", tab.id)))
                    .debug_selector(move || format!("editor-tab-group-{tab_group_id}"))
                    .role(Role::Group)
                    .aria_label(format!("{} controls", tab.title))
                    .group(group)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1p5()
                    .max_w(wide)
                    .h(theme.control_height(ControlSize::Lg))
                    .when(theme.touch_mode, |el| {
                        el.min_h(
                            theme.touch_minimum(
                                theme
                                    .control_height(ControlSize::Lg)
                                    .to_pixels(window.rem_size()),
                            ),
                        )
                    })
                    .pr_1()
                    .border_r_1()
                    .border_color(colors.border)
                    .text_size(theme.text_size(TextSize::Sm))
                    .text_color(fg)
                    .map(|el| {
                        if on {
                            el.bg(colors.bg).child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .right_0()
                                    .h(theme.tab_indicator())
                                    .bg(colors.accent),
                            )
                        } else {
                            el.when(!disabled, |el| {
                                el.hover(|style| style.text_color(colors.fg))
                            })
                        }
                    })
                    .when(preview, |el| el.italic())
                    .child(primary)
                    .child(slot)
                    .map(|tab| {
                        if disabled {
                            A11yDisabled::new(tab).into_any_element()
                        } else {
                            tab.into_any_element()
                        }
                    })
            })
            .collect();
        let listed: Vec<Choice> = all_tabs
            .iter()
            .map(|tab| {
                let choice = Choice::new(tab.id.clone(), tab.title.clone());
                let choice = if tab.disabled {
                    choice.disabled()
                } else {
                    choice
                };
                match tab.icon {
                    Some(icon) => choice.icon(icon),
                    None => choice,
                }
            })
            .collect();
        let content = chosen
            .and_then(|ix| all_tabs.get(ix))
            .and_then(|tab| tab.content.clone());
        let (overflow, compact_tabs, compact_actions, compact_add) = compact_controls(
            &self.id,
            &self.selected,
            &self.on_select,
            &self.on_pin,
            &self.on_close,
            &self.add_label,
            &self.on_add,
            &listed,
            chosen,
            &all_tabs,
            disabled,
            window,
            cx,
        );
        let add = self.add_label.clone().map(|label| {
            let add = self.on_add.clone();
            IconButton::new((self.id.clone(), "add"), IconName::Plus)
                .size(ControlSize::Sm)
                .variant(ButtonVariant::Ghost)
                .tooltip(label)
                .debug_selector(|| "editor-add".into())
                .disabled(disabled)
                .when(!disabled, move |button| {
                    button.on_click(move |_, window, cx| {
                        if let Some(add) = &add {
                            add(window, cx);
                        }
                    })
                })
                .into_any_element()
        });
        let strip = div()
            .id(self.id.clone())
            .flex()
            .items_center()
            .bg(colors.sunken)
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .id("strip")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .track_scroll(&scroll)
                    .children(tabs)
                    .children(follow.map(|(followed, selected, scroll)| {
                        canvas(
                            move |_, window, cx| {
                                if scroll.bounds().size.width <= Pixels::ZERO {
                                    return;
                                }
                                followed.update(cx, |followed, _| *followed = Some(selected));
                                if let Some(ix) = chosen {
                                    scroll.scroll_to_item(ix);
                                    window.request_animation_frame();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                    })),
            )
            .children(add.map(|button| div().flex_none().px_1().child(button)))
            .children(overflow.map(|menu| div().flex_none().px_1().child(menu)));
        let navigation: AnyElement = if compact {
            div()
                .id(self.id.clone())
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .min_w_0()
                .p_2()
                .bg(colors.sunken)
                .border_b_1()
                .border_color(colors.border)
                .child(
                    div()
                        .debug_selector(|| "editor-compact-select".into())
                        .w_full()
                        .min_w_0()
                        .children(compact_tabs),
                )
                .child(
                    div()
                        .debug_selector(|| "editor-compact-actions".into())
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(compact_actions)
                        .children(compact_add),
                )
                .into_any_element()
        } else {
            strip.into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .child(navigation)
            .when_some(content, |root, content| {
                root.child(
                    div()
                        .id((self.id.clone(), "panel"))
                        .role(Role::TabPanel)
                        .w_full()
                        .min_w_0()
                        .p_3()
                        .when(theme.touch_mode, |pane| pane.p_2())
                        .child(
                            div()
                                .id((self.id.clone(), "panel-text"))
                                .debug_selector(|| "editor-selected-content".into())
                                .role(Role::Label)
                                .aria_label(content.clone())
                                .child(content),
                        ),
                )
            })
    }
}
