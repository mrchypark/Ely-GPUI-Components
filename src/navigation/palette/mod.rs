mod chrome;
mod kinds;
mod launcher;
mod search;
#[cfg(all(test, feature = "test-support"))]
mod tests;
#[cfg(all(test, feature = "test-support"))]
mod touch_tests;
#[cfg(all(test, feature = "test-support"))]
mod wrapper_tests;

use std::rc::Rc;

use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, ElementId, Entity, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Point, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, WeakEntity, Window, div, prelude::*,
};

use crate::{
    buttons::IconButton,
    forms::{Down, Enter, OnValue, Pick, Run, TextInput, Up},
    motion,
    overlays::{tooltip_available, tooltip_has_room},
    primitives::{Backdrop, FocusScope, Icon, IconName, Takeover, give_back, take_focus},
    theme::{ActiveTheme, ControlSize, Elevation, IconSize, Radius, TextSize},
    typography::Kbd,
};

pub(crate) use chrome::PaletteChrome;
pub use kinds::{Command, CommandPalette, QuickOpen, QuickSwitcher, SearchFilter, SearchPalette};
pub use launcher::QuickLauncher;

mod fit;
pub(crate) use fit::{Fit, Group, Row, fuzzy, marked};

/// The row under the keyboard, the query/filter it was set for, and the list's scroll.
#[derive(Default)]
struct Cursor {
    at: usize,
    query: Option<String>,
    filter: Option<String>,
    scroll: ScrollHandle,
}

/// The query field kept for palette `id`.
pub(crate) fn query_field(
    id: &ElementId,
    placeholder: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Entity<TextInput> {
    window.use_keyed_state((id.clone(), "query"), cx, |window, cx| {
        TextInput::new(window, cx).placeholder(placeholder)
    })
}

/// A query field over grouped rows. Arrows move, Enter or a click picks, Escape closes.
pub(crate) struct Palette {
    pub id: ElementId,
    pub usable_bounds: Option<Bounds<Pixels>>,
    pub input: Entity<TextInput>,
    pub groups: Vec<Group>,
    /// The row marked whenever the query changes.
    pub start: usize,
    /// A caller-selected row takes precedence over `start` when it is enabled.
    pub selected: Option<SharedString>,
    /// Disabled values remain visible but cannot be focused or activated.
    pub disabled: Vec<SharedString>,
    /// A disabled host keeps dismissal available but suppresses result activation.
    pub enabled: bool,
    /// Said when no row fits.
    pub empty: SharedString,
    pub on_pick: Option<OnValue>,
    pub on_close: Run,
}

#[derive(Default)]
struct Visibility {
    suppressed: bool,
    takeover: Option<WeakEntity<Takeover>>,
}

impl Palette {
    /// Over a scrim; a click on it closes. Tab stays inside, and focus returns on every close.
    pub(crate) fn overlay(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.overlay_with(PaletteChrome::default(), window, cx)
    }

    pub(crate) fn overlay_with(
        mut self,
        chrome: PaletteChrome,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        self.usable_bounds = tooltip_available(self.usable_bounds, cx.theme().touch_mode, window);
        let visible = window.use_keyed_state((self.id.clone(), "visibility"), cx, |_, _| {
            Visibility::default()
        });
        if visible.read(cx).suppressed {
            return div().into_any_element();
        }
        // Keep the query, Close, and at least one complete result reachable.
        let row_height = cx.theme().touch_minimum(
            cx.theme()
                .control_height(ControlSize::Lg)
                .to_pixels(window.rem_size()),
        );
        let header =
            row_height + gpui::rems(2.5).to_pixels(window.rem_size()) + cx.theme().hairline() * 2.;
        let room = tooltip_has_room(
            self.usable_bounds,
            gpui::rems(1.),
            window,
            cx.theme().hairline(),
        ) && self.usable_bounds.is_none_or(|area| {
            area.size.height >= header + row_height && area.size.width > header * 2.
        });
        if !room {
            let previous = visible.update(cx, |state, _| {
                state.suppressed = true;
                state.takeover.take()
            });
            if let Some(previous) = previous.and_then(|weak| weak.upgrade()) {
                give_back(&previous, window, cx);
            }
            window.defer(cx, move |window, cx| (self.on_close)(window, cx));
            return div().into_any_element();
        }
        let takeover = take_focus((self.id.clone(), "takeover"), window, cx);
        visible.update(cx, |state, _| state.takeover = Some(takeover.downgrade()));
        let scope = takeover.read(cx).focus.clone();
        if scope.is_focused(window) {
            window.focus(&self.input.read(cx).focus().clone(), cx);
        }
        let close = self.on_close.clone();
        let close: Run = Rc::new(move |window, cx| {
            give_back(&takeover, window, cx);
            close(window, cx)
        });
        self.on_close = close.clone();
        Backdrop::new((self.id.clone(), "scrim"))
            .when_some(self.usable_bounds, |backdrop, area| {
                backdrop.content_bounds(area)
            })
            .on_dismiss(move |window, cx| close(window, cx))
            .child(
                FocusScope::new(&scope)
                    .trap()
                    .child(self.card_with(chrome, window, cx)),
            )
            .into_any_element()
    }

    /// The card alone, as in a window of its own.
    pub(crate) fn card(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.card_with(PaletteChrome::default(), window, cx)
    }

    pub(crate) fn card_with(
        self,
        chrome: PaletteChrome,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let cursor =
            window.use_keyed_state((self.id.clone(), "cursor"), cx, |_, _| Cursor::default());
        let values: Vec<SharedString> = self
            .groups
            .iter()
            .flat_map(|group| group.rows.iter().map(|row| row.value.clone()))
            .collect();
        let enabled: Vec<bool> = values
            .iter()
            .map(|value| self.enabled && !self.disabled.contains(value))
            .collect();
        let count = values.len();
        let text = self.input.read(cx).text().to_string();
        let active_filter = chrome.active_filter.as_ref().map(|v| v.to_string());
        if cursor.read(cx).query.as_deref() != Some(text.as_str())
            || cursor.read(cx).filter != active_filter
        {
            let fallback = self.start.min(count.saturating_sub(1));
            let start = self
                .selected
                .as_ref()
                .and_then(|value| values.iter().position(|candidate| candidate == value))
                .filter(|&ix| enabled[ix])
                .or_else(|| {
                    (0..count)
                        .map(|offset| (fallback + offset) % count)
                        .find(|&ix| enabled[ix])
                })
                .unwrap_or(fallback);
            cursor.update(cx, |cursor, _| {
                cursor.at = start;
                cursor.query = Some(text);
                cursor.filter = active_filter;
                cursor.scroll.set_offset(Point::default());
            });
        }
        let at = cursor.read(cx).at.min(count.saturating_sub(1));
        let scroll = cursor.read(cx).scroll.clone();
        let (mut slots, mut heads) = (Vec::with_capacity(count), Vec::new());
        let mut slot = 0;
        for group in &self.groups {
            if group.title.is_some() {
                slot += 1;
                heads.push(slots.len());
            }
            slots.extend(slot..slot + group.rows.len());
            slot += group.rows.len();
        }
        let slots = Rc::new((slots, heads));
        let go = {
            let (cursor, slots, enabled) = (cursor.clone(), slots.clone(), enabled.clone());
            move |by: isize, cx: &mut App| {
                if count == 0 || !enabled.iter().any(|enabled| *enabled) {
                    return;
                }
                cursor.update(cx, |cursor, cx| {
                    let at = cursor.at.min(count - 1) as isize;
                    let next = (1..=count)
                        .map(|step| (at + by * step as isize).rem_euclid(count as isize) as usize)
                        .find(|&ix| enabled[ix])
                        .unwrap_or(at as usize);
                    cursor.at = next;
                    let (slots, heads) = &*slots;
                    let head = heads.contains(&cursor.at) && (by < 0 || cursor.at == 0);
                    cursor
                        .scroll
                        .scroll_to_item(slots[cursor.at] - usize::from(head));
                    cx.notify();
                })
            }
        };
        let pick: Pick = {
            let (id, on_pick, close, enabled) = (
                self.id.clone(),
                self.on_pick,
                self.on_close.clone(),
                enabled.clone(),
            );
            Rc::new(move |ix, window, cx| {
                if !enabled.get(ix).copied().unwrap_or(false) {
                    return;
                }
                let value = &values[ix];
                log::info!("palette {id:?}: picked {value}");
                close(window, cx);
                if let Some(on_pick) = &on_pick {
                    on_pick(value, window, cx);
                }
            })
        };
        let theme = cx.theme();
        let touch = theme.touch_mode;
        let colors = &theme.colors;
        let polished_rows = chrome.polished_rows;
        let show_footer = chrome.footer && !touch;
        let row_base_height = theme
            .control_height(ControlSize::Lg)
            .to_pixels(window.rem_size());
        let row_height = theme.touch_minimum(if polished_rows {
            row_base_height.max(gpui::rems(2.5).to_pixels(window.rem_size()))
        } else {
            row_base_height
        });
        let mut children: Vec<AnyElement> = Vec::with_capacity(slot);
        let mut ix = 0;
        let mut first_group = true;
        for group in self.groups {
            if let Some(title) = group.title {
                children.push(chrome::group_heading(title, polished_rows, first_group, cx));
            }
            first_group = false;
            for row in group.rows {
                let (here, pick, hover) = (ix, pick.clone(), cursor.clone());
                let completed = pick.clone();
                let disabled = !enabled[ix];
                let active = ix == at && !disabled;
                children.push(
                    div()
                        .id(("row", ix))
                        .debug_selector(move || format!("palette-row-{here}"))
                        .role(Role::ListBoxOption)
                        .aria_selected(ix == at)
                        .aria_label(row.name.clone())
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_3()
                        .h(row_height)
                        .when(polished_rows, |row| row.pl_3().pr_2())
                        .when(!polished_rows, |row| row.px_2())
                        .rounded(theme.radius(Radius::Md))
                        .when(active, |row| row.bg(colors.hover))
                        .when(disabled, |row| row.opacity(0.5))
                        .when(!disabled, |row| row.cursor_pointer())
                        .on_mouse_move(move |_, _, cx| {
                            if disabled {
                                return;
                            }
                            if hover.read(cx).at != here {
                                hover.update(cx, |cursor, cx| {
                                    cursor.at = here;
                                    cx.notify();
                                });
                            }
                        })
                        .when(!disabled, |row| {
                            row.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                if !touch {
                                    pick(here, window, cx);
                                }
                            })
                        })
                        .when(touch && !disabled, |row| {
                            row.on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                completed(here, window, cx);
                            })
                        })
                        .when(polished_rows && active, |line| {
                            line.child(chrome::active_accent_bar(cx))
                        })
                        .when_some(row.icon, |line, icon| {
                            line.child(chrome::row_icon(icon, active, polished_rows, cx))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(div().flex_none().child(row.label))
                                .when_some(row.detail, |line, detail| {
                                    line.child(
                                        div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .text_color(colors.fg_subtle)
                                            .child(detail),
                                    )
                                }),
                        )
                        .when_some(row.end, |line, end| {
                            line.child(div().flex_none().text_color(colors.fg_subtle).child(end))
                        })
                        .into_any_element(),
                );
                ix += 1;
            }
        }
        let filter_bar = chrome::filter_bar(
            &self.id,
            chrome.filters,
            chrome.active_filter,
            chrome.on_filter,
            self.input.read(cx).focus().clone(),
            window,
            cx,
        );
        let footer_bar =
            show_footer.then(|| chrome::footer_bar(&self.id, self.on_close.clone(), cx));
        let dismiss = self.on_close.clone();
        let (up, down, escape) = (go.clone(), go, self.on_close);
        let (enter, chosen) = (pick, cursor.clone());
        let rem = window.rem_size();
        let area = crate::layout::overlay_bounds(
            self.usable_bounds,
            window.viewport_size(),
            theme.window_margin(),
        );
        let card = div()
            .id(self.id.clone())
            .debug_selector(|| "palette-card".into())
            .flex()
            .flex_col()
            .w(area
                .size
                .width
                .min(theme.palette_size().width.to_pixels(rem)))
            .h(area
                .size
                .height
                .min(theme.palette_size().height.to_pixels(rem)))
            .overflow_hidden()
            .rounded(theme.radius(Radius::Xl))
            .bg(colors.overlay)
            .border_1()
            .border_color(colors.border)
            .shadow(theme.elevation(Elevation::Modal))
            .text_size(theme.text_size(TextSize::Sm))
            .text_color(colors.fg)
            .capture_action(move |_: &Up, _, cx| {
                cx.stop_propagation();
                up(-1, cx);
            })
            .capture_action(move |_: &Down, _, cx| {
                cx.stop_propagation();
                down(1, cx);
            })
            .capture_action(move |_: &Enter, window, cx| {
                cx.stop_propagation();
                if count > 0 {
                    enter(chosen.read(cx).at.min(count - 1), window, cx);
                }
            })
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    escape(window, cx);
                }
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(colors.border)
                    .text_size(theme.text_size(TextSize::Md))
                    .child(
                        Icon::new(IconName::Search)
                            .size(IconSize::Sm)
                            .color(colors.fg_subtle),
                    )
                    .child(div().flex_1().min_w_0().child(self.input.clone()))
                    .when(show_footer, |header| {
                        header.child(div().flex().flex_none().child(Kbd::literal("Esc")))
                    })
                    .when(touch, |header| {
                        header.child(
                            div().flex().flex_none().child(
                                IconButton::new((self.id.clone(), "close"), IconName::X)
                                    .debug_selector(|| "palette-close".into())
                                    .tooltip("Close palette")
                                    .on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        dismiss(window, cx);
                                    }),
                            ),
                        )
                    }),
            )
            .when_some(filter_bar, |card, bar| card.child(bar))
            .child(
                div()
                    .id((self.id.clone(), "list"))
                    .role(Role::ListBox)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .children(children)
                    .when(count == 0, |list| {
                        list.child(
                            div()
                                .flex()
                                .flex_1()
                                .items_center()
                                .justify_center()
                                .text_color(colors.fg_subtle)
                                .child(self.empty),
                        )
                    }),
            )
            .when_some(footer_bar, |card, bar| card.child(bar));
        if self.usable_bounds.is_some() {
            return card.into_any_element();
        }
        // Padding grows the box the scrim centers only on the unbounded desktop path.
        div()
            .child(card)
            .with_animation(
                (self.id, "in"),
                Animation::new(motion::duration(motion::BASE, cx))
                    .with_easing(motion::ease_out_cubic),
                |card, t| card.opacity(t).pt(motion::NUDGE * (1.0 - t)),
            )
            .into_any_element()
    }
}
