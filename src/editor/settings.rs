use std::rc::Rc;

use gpui::{
    App, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div, prelude::*,
};

use crate::{
    buttons::{ButtonVariant, IconButton, SegmentedControl},
    forms::{
        AccessibleElement, Choice, Input, InputEvent, JsonInput, NumberInput, Select, Semantics,
        Switch, TextInput,
    },
    primitives::IconName,
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
    typography::format::decimals,
};

/// A setting's value and the form it takes.
#[path = "settings_model.rs"]
mod model;
use model::{OnChange, OnFlag, OnIndex};
pub use model::{Setting, SettingValue, settings_json};

/// Settings two ways: as rows of controls by section, each changed one marked with a way back, or as the JSON a settings file holds.
#[derive(IntoElement)]
pub struct SettingsEditor {
    id: ElementId,
    groups: Vec<(SharedString, Vec<Setting>)>,
    section: usize,
    json: Option<Entity<TextInput>>,
    on_change: Option<OnChange>,
    on_section: Option<OnIndex>,
    on_json: Option<OnFlag>,
    disabled: bool,
}

impl SettingsEditor {
    pub fn new(
        id: impl Into<ElementId>,
        groups: impl IntoIterator<Item = (impl Into<SharedString>, Vec<Setting>)>,
    ) -> Self {
        let groups: Vec<(SharedString, Vec<Setting>)> = groups
            .into_iter()
            .map(|(title, settings)| (title.into(), settings))
            .collect();
        assert!(!groups.is_empty(), "settings come in at least one section");
        Self {
            id: id.into(),
            groups,
            section: 0,
            json: None,
            on_change: None,
            on_section: None,
            on_json: None,
            disabled: false,
        }
    }

    pub fn section(mut self, section: usize) -> Self {
        self.section = section;
        self
    }

    /// Shows the JSON, held in `field`; seed it with `settings_json`.
    pub fn json(mut self, field: &Entity<TextInput>) -> Self {
        self.json = Some(field.clone());
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, SettingValue, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn on_section(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_section = Some(Rc::new(handler));
        self
    }

    /// Gets whether the JSON view is wanted.
    pub fn on_json(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_json = Some(Rc::new(handler));
        self
    }

    /// Shows settings but prevents all value, reset, and section changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

struct HeldTextInput {
    field: Entity<TextInput>,
    _subscription: Subscription,
}

impl RenderOnce for SettingsEditor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let (label_width, text_md, text_sm, text_xs, radius_sm, mono_family, touch_minimum) = (
            theme.label_width(),
            theme.text_size(TextSize::Md),
            theme.text_size(TextSize::Sm),
            theme.text_size(TextSize::Xs),
            theme.radius(Radius::Sm),
            theme.mono_family.clone(),
            theme.touch_minimum(gpui::Pixels::ZERO),
        );
        let viewport_width = window.viewport_size().width;
        let wide_minimum = theme
            .touch_compact_width()
            .max((label_width * 4.).to_pixels(window.rem_size()));
        let compact = viewport_width < wide_minimum;
        let control_host = |width| {
            div()
                .min_w_0()
                .when(compact, |host| {
                    host.w_full().max_w(viewport_width).max_w_full()
                })
                .when(!compact, |host| host.w(width))
        };
        let header = div()
            .debug_selector(|| "editor-settings-header".into())
            .flex()
            .items_center()
            .justify_between()
            .when(compact, |header| header.flex_col().items_start().gap_2())
            .child(
                div()
                    .text_size(text_md)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Settings"),
            );
        let header = if self.json.is_some() {
            if self.disabled {
                header.child(div().text_color(colors.fg_muted).child("JSON"))
            } else {
                let mode = SegmentedControl::new((self.id.clone(), "mode"), "json")
                    .size(ControlSize::Sm)
                    .segment("ui", "Settings", None)
                    .segment("json", "JSON", None);
                let mode = match self.on_json.clone() {
                    Some(on_json) => mode.on_change(move |key, window, cx| {
                        on_json(key.as_ref() == "json", window, cx)
                    }),
                    None => mode,
                };
                header.child(mode)
            }
        } else {
            header
        };
        if let Some(field) = self.json {
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .child(header)
                .child(JsonInput::new(&field))
                .into_any_element();
        }
        let section = self.section.min(self.groups.len() - 1);
        let nav = self
            .groups
            .iter()
            .enumerate()
            .map(|(ix, (title, settings))| {
                let pick = self.on_section.clone();
                let changed = settings.iter().filter(|setting| setting.modified()).count();
                div()
                    .id((self.id.clone(), format!("section-{ix}")))
                    .debug_selector(|| format!("editor-settings-section-{ix}"))
                    .role(Role::Button)
                    .aria_label(title.clone())
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_2()
                    .py_1()
                    .rounded(radius_sm)
                    // A finger needs a row it can land on.
                    .min_w(touch_minimum)
                    .min_h(touch_minimum)
                    .when(!self.disabled, |row| row.cursor_pointer())
                    .when(ix == section, |row| {
                        row.bg(colors.active).text_color(colors.fg)
                    })
                    .when(ix != section, |row| {
                        row.text_color(colors.fg_muted)
                            .hover(|row| row.bg(colors.hover))
                    })
                    .when_some(pick.filter(|_| !self.disabled), |row, pick| {
                        row.on_click(move |_, window, cx| pick(ix, window, cx))
                    })
                    .child(title.clone())
                    .when(changed > 0, |row| {
                        row.child(
                            div()
                                .text_size(text_xs)
                                .text_color(colors.accent)
                                .child(changed.to_string()),
                        )
                    })
                    .map(|body| AccessibleElement {
                        body,
                        semantics: Semantics {
                            disabled: self.disabled,
                            ..Default::default()
                        },
                    })
            });
        let rows = self.groups[section]
            .1
            .iter()
            .enumerate()
            .map(|(ix, setting)| {
                let id = ElementId::from((self.id.clone(), format!("{section}-{ix}")));
                let (change, key) = (self.on_change.clone(), setting.key.clone());
                let tell = move |value: SettingValue, window: &mut Window, cx: &mut App| {
                    log::info!("settings: {key} = {value:?}");
                    if let Some(change) = &change {
                        change(&key, value, window, cx);
                    }
                };
                let tell = Rc::new(tell);
                let control = match &setting.value {
                    SettingValue::Bool(on) => {
                        let tell = tell.clone();
                        Switch::new(id.clone(), *on)
                            .disabled(self.disabled)
                            .on_change(move |on, window, cx| {
                                tell(SettingValue::Bool(on), window, cx)
                            })
                            .into_any_element()
                    }
                    SettingValue::Number {
                        value,
                        min,
                        max,
                        step,
                    } => {
                        let (tell, min, max, step) = (tell.clone(), *min, *max, *step);
                        control_host(label_width)
                            .child(
                                NumberInput::new(id.clone(), *value)
                                    .range(min, max)
                                    .step(step)
                                    .precision(places(*value, step))
                                    .size(ControlSize::Sm)
                                    .disabled(self.disabled)
                                    .on_change(move |value, window, cx| {
                                        tell(
                                            SettingValue::Number {
                                                value,
                                                min,
                                                max,
                                                step,
                                            },
                                            window,
                                            cx,
                                        )
                                    }),
                            )
                            .into_any_element()
                    }
                    SettingValue::Choice { value, choices } => {
                        let (tell, all) = (tell.clone(), choices.clone());
                        control_host(label_width * 1.5)
                            .child(
                                Select::new(
                                    id.clone(),
                                    choices
                                        .iter()
                                        .map(|choice| Choice::new(choice.clone(), choice.clone())),
                                )
                                .selected(value.clone())
                                .size(ControlSize::Sm)
                                .disabled(self.disabled)
                                .on_change(
                                    move |picked, window, cx| {
                                        let value = SettingValue::Choice {
                                            value: picked.clone(),
                                            choices: all.clone(),
                                        };
                                        tell(value, window, cx)
                                    },
                                ),
                            )
                            .into_any_element()
                    }
                    SettingValue::Text { value, required } => {
                        let value = value.clone();
                        let required = *required;
                        let tell_for_input = tell.clone();
                        let title = setting.title.clone();
                        let disabled = self.disabled;
                        let field = window.use_keyed_state(
                            (self.id.clone(), format!("text-{section}-{ix}")),
                            cx,
                            |window, cx| {
                                let field = cx.new(|cx| {
                                    let mut field = TextInput::new(window, cx)
                                        .label(title.clone())
                                        .placeholder(title.clone());
                                    field.set_text(value.clone(), cx);
                                    field.set_disabled(disabled, cx);
                                    field
                                });
                                let subscription = cx.subscribe_in(
                                    &field,
                                    window,
                                    move |_, input, event: &InputEvent, window, cx| {
                                        if *event == InputEvent::Changed {
                                            tell_for_input(
                                                SettingValue::Text {
                                                    value: input.read(cx).text().into(),
                                                    required,
                                                },
                                                window,
                                                cx,
                                            );
                                        }
                                    },
                                );
                                HeldTextInput {
                                    field,
                                    _subscription: subscription,
                                }
                            },
                        );
                        let field = field.read(cx).field.clone();
                        if field.read(cx).text() != value.as_ref()
                            || field.read(cx).is_disabled() != self.disabled
                        {
                            field.update(cx, |field, cx| {
                                if field.text() != value.as_ref() {
                                    field.set_text(value.clone(), cx);
                                }
                                field.set_disabled(self.disabled, cx);
                            });
                        }
                        control_host(label_width * 1.5)
                            .debug_selector(|| format!("editor-settings-text-{section}-{ix}"))
                            .child(Input::new(&field).size(ControlSize::Sm))
                            .into_any_element()
                    }
                };
                let reset = setting.modified().then(|| {
                    let (tell, default) = (tell.clone(), setting.default.clone());
                    IconButton::new(
                        (self.id.clone(), format!("reset-{section}-{ix}")),
                        IconName::RotateCcw,
                    )
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .disabled(self.disabled)
                    .tooltip("Reset to default")
                    .on_click(move |_, window, cx| tell(default.clone(), window, cx))
                });
                div()
                    .flex()
                    .when(compact, |row| {
                        row.w_full().min_w_0().max_w_full().flex_col()
                    })
                    .items_start()
                    .gap_3()
                    .py_3()
                    .pl_3()
                    .border_l_2()
                    .border_color(if setting.modified() {
                        colors.accent
                    } else {
                        gpui::transparent_black()
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(compact, |info| info.w_full().max_w_full())
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .when(compact, |title| {
                                        title.w_full().min_w_0().max_w_full().flex_wrap()
                                    })
                                    .debug_selector(|| {
                                        format!("editor-settings-title-{section}-{ix}")
                                    })
                                    .items_baseline()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id((self.id.clone(), format!("title-{section}-{ix}")))
                                            .role(Role::Label)
                                            .aria_label(setting.title.clone())
                                            .when(compact, |label| {
                                                label.w_full().min_w_0().max_w_full()
                                            })
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(colors.fg)
                                            .child(setting.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .max_w_full()
                                            .when(compact, |key| {
                                                key.w_full().min_w_0().max_w_full()
                                            })
                                            .font_family(mono_family.clone())
                                            .text_size(text_xs)
                                            .text_color(colors.fg_subtle)
                                            .child(setting.key.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .debug_selector(|| {
                                        format!("editor-settings-description-{section}-{ix}")
                                    })
                                    .text_color(colors.fg_muted)
                                    .child(setting.description.clone()),
                            ),
                    )
                    .child(
                        div().flex().items_center().gap_1().children(reset).child(
                            div()
                                .debug_selector(|| {
                                    format!("editor-settings-control-{section}-{ix}")
                                })
                                .child(control),
                        ),
                    )
            });
        let content = if compact {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().flex().flex_wrap().gap_1().children(nav))
                .child(div().flex().flex_col().min_w_0().children(rows))
        } else {
            div()
                .flex()
                .gap_6()
                .child(
                    div()
                        .w(label_width * 1.25)
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .children(nav),
                )
                .child(div().flex_1().min_w_0().flex().flex_col().children(rows))
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .text_size(text_sm)
            .child(header)
            .child(content)
            .into_any_element()
    }
}

/// Places a number setting shows: enough for its step and its value.
fn places(value: f64, step: f64) -> usize {
    let own = if value == 0.0 {
        0
    } else {
        decimals(value.abs())
    };
    decimals(step).max(own)
}

#[path = "settings_tests.rs"]
#[cfg(test)]
mod tests;
