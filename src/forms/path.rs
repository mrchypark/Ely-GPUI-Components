use std::path::PathBuf;

use gpui::{
    App, ElementId, Entity, IntoElement, ParentElement, PathPromptOptions, RenderOnce,
    SharedString, Styled, Window, div,
};

use super::{Input, TextInput};
use crate::{
    buttons::{Button, ButtonVariant},
    primitives::{Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize},
};

/// Opens the system's file dialog; `then` gets the chosen paths back in the window.
pub(crate) fn choose(
    what: SharedString,
    options: PathPromptOptions,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(Vec<PathBuf>, &mut Window, &mut App) + 'static,
) {
    let chosen = cx.prompt_for_paths(options);
    log::info!("{what}: dialog opened");
    window
        .spawn(cx, async move |cx| {
            let paths = match chosen.await {
                Ok(Ok(Some(paths))) => paths,
                Ok(Ok(None)) => {
                    log::info!("{what}: dialog cancelled");
                    return;
                }
                Ok(Err(error)) => {
                    log::error!("{what}: dialog failed: {error:#}");
                    return;
                }
                Err(_) => {
                    log::error!("{what}: dialog closed without an answer");
                    return;
                }
            };
            if paths.is_empty() {
                log::error!("{what}: dialog chose nothing");
                return;
            }
            log::info!("{what}: chose {} paths", paths.len());
            if let Err(error) = cx.update(|window, cx| then(paths, window, cx)) {
                log::error!("{what}: window closed first: {error:#}");
            }
        })
        .detach();
}

/// A path field with Browse, which opens the system's file dialog.
#[derive(IntoElement)]
pub struct PathInput {
    id: ElementId,
    state: Entity<TextInput>,
    directories: bool,
    disabled: bool,
}

impl PathInput {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TextInput>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            directories: false,
            disabled: false,
        }
    }

    /// Chooses folders instead of files.
    pub fn directories(mut self) -> Self {
        self.directories = true;
        self
    }

    /// Shows the path without allowing text or browse changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for PathInput {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.state.read(cx).is_disabled() != self.disabled {
            self.state
                .update(cx, |input, cx| input.set_disabled(self.disabled, cx));
        }
        let subtle = cx.theme().colors.fg_subtle;
        let (state, directories, disabled) = (self.state.clone(), self.directories, self.disabled);
        let icon = if directories {
            IconName::Folder
        } else {
            IconName::File
        };
        div().w_full().min_w_0().max_w_full().child(
            Input::new(&self.state)
                .prefix(Icon::new(icon).size(IconSize::Sm).color(subtle))
                .suffix(
                    div().flex_none().child(
                        Button::new(self.id, "Browse…")
                            .debug_selector(|| "path-input-browse".into())
                            .size(ControlSize::Sm)
                            .variant(ButtonVariant::Ghost)
                            .disabled(disabled)
                            .on_click(move |_, window, cx| {
                                let state = state.clone();
                                let options = PathPromptOptions {
                                    files: !directories,
                                    directories,
                                    multiple: false,
                                    prompt: Some(SharedString::from("Choose")),
                                };
                                choose(
                                    "path input".into(),
                                    options,
                                    window,
                                    cx,
                                    move |paths, _, cx| {
                                        if state.read(cx).is_disabled() {
                                            return;
                                        }
                                        let shown = paths[0].display().to_string();
                                        state.update(cx, |input, cx| input.set_text(shown, cx));
                                    },
                                );
                            }),
                    ),
                ),
        )
    }
}
