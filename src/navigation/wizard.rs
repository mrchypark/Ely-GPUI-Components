use super::*;

#[derive(IntoElement)]
pub struct Wizard {
    id: ElementId,
    steps: Vec<Choice>,
    current: usize,
    content: Option<AnyElement>,
    ready: bool,
    completed: Vec<bool>,
    markers: Vec<Option<gpui::SharedString>>,
    vertical: bool,
    compact_steps: bool,
    disabled: bool,
    next_label: gpui::SharedString,
    debug_prefix: Option<SharedString>,
    headless: bool,
    on_step: OnStep,
    on_finish: Run,
}

impl Wizard {
    /// `on_step` runs with the step Back, Next or a finished step leads to; `on_finish` with Finish.
    pub fn new(
        id: impl Into<ElementId>,
        steps: impl IntoIterator<Item = Choice>,
        current: usize,
        on_step: impl Fn(usize, &mut Window, &mut App) + 'static,
        on_finish: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().collect(),
            current,
            content: None,
            ready: true,
            completed: Vec::new(),
            markers: Vec::new(),
            vertical: false,
            compact_steps: false,
            disabled: false,
            next_label: "Next".into(),
            debug_prefix: None,
            headless: false,
            on_step: Rc::new(on_step),
            on_finish: Rc::new(on_finish),
        }
    }

    /// Leaves out the numbered steps; the owner shows where the flow stands.
    pub(crate) fn headless(mut self) -> Self {
        self.headless = true;
        self
    }

    /// The current step's content.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// Whether Next may run; the step's fields decide.
    pub fn ready(mut self, ready: bool) -> Self {
        self.ready = ready;
        self
    }

    pub fn completed(mut self, completed: impl IntoIterator<Item = bool>) -> Self {
        self.completed = completed.into_iter().collect();
        self
    }

    pub fn markers(mut self, markers: impl IntoIterator<Item = Option<SharedString>>) -> Self {
        self.markers = markers.into_iter().collect();
        self
    }

    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Stacks the step header without removing the current content or footer.
    pub fn compact_steps(mut self, compact: bool) -> Self {
        self.compact_steps = compact;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn next_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.next_label = label.into();
        self
    }

    /// Names stage and footer hit areas for the host's rendered interaction checks.
    pub fn debug_prefix(mut self, prefix: impl Into<SharedString>) -> Self {
        self.debug_prefix = Some(prefix.into());
        self
    }
}

impl RenderOnce for Wizard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let current = self.current;
        let valid = current < self.steps.len();
        if !valid {
            log::error!(
                "wizard {:?}: step {current} of {}",
                self.id,
                self.steps.len()
            );
        }
        let turn = motion::changes((self.id.clone(), "content"), current, window, cx);
        let id = self.id.clone();
        let (on_step, on_finish) = (self.on_step, self.on_finish);
        let (vertical, compact_steps, disabled, headless, ready, next_label, debug_prefix) = (
            self.vertical,
            self.compact_steps,
            self.disabled,
            self.headless,
            self.ready,
            self.next_label,
            self.debug_prefix,
        );
        let previous = if valid {
            (0..current).rev().find(|&ix| !self.steps[ix].disabled)
        } else {
            None
        };
        let next_index = if valid {
            ((current + 1)..self.steps.len()).find(|&ix| !self.steps[ix].disabled)
        } else {
            None
        };
        let last_enabled = self.steps.iter().rposition(|step| !step.disabled);
        let step: OnStep = {
            let id = id.clone();
            Rc::new(move |to, window, cx| {
                log::info!("wizard {id:?}: step {to}");
                on_step(to, window, cx);
            })
        };
        let advance = tab_stop((id.clone(), "advance").into(), true, window, cx);
        let (back, advance_step, jump) = (step.clone(), step.clone(), step);
        let (to_advance, jumped) = (advance.clone(), advance.clone());
        let finish = {
            let id = id.clone();
            move |window: &mut Window, cx: &mut App| {
                log::info!("wizard {id:?}: finished");
                on_finish(window, cx);
            }
        };
        let content = self.content.map(|content| {
            div().child(content).with_animation(
                (id.clone(), format!("step-{turn}")),
                Animation::new(motion::duration(motion::BASE, cx))
                    .with_easing(motion::ease_out_cubic),
                move |content, t| {
                    if turn == 0 {
                        content
                    } else {
                        content.opacity(t).mt(motion::NUDGE * (1.0 - t))
                    }
                },
            )
        });
        let forward = Button::new(
            (id.clone(), "advance"),
            if Some(current) == last_enabled {
                "Finish".into()
            } else {
                next_label
            },
        )
        .primary()
        .debug_selector({
            let prefix = debug_prefix
                .clone()
                .unwrap_or_else(|| id.to_string().into());
            move || format!("wizard-next-{prefix}")
        })
        .disabled(
            !valid || !ready || disabled || (Some(current) != last_enabled && next_index.is_none()),
        )
        .focus_handle(&advance)
        .on_click(move |_, window, cx| match Some(current) == last_enabled {
            true => finish(window, cx),
            false => {
                if let Some(to) = next_index {
                    advance_step(to, window, cx);
                }
            }
        });
        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .gap_6()
            .when(!headless, |wizard| {
                let steps = Steps::new((id.clone(), "steps"), self.steps, current)
                    .completed(self.completed)
                    .markers(self.markers)
                    .disabled(disabled)
                    .debug_prefix(
                        debug_prefix
                            .clone()
                            .unwrap_or_else(|| id.to_string().into()),
                    )
                    .when(vertical || compact_steps, Steps::vertical)
                    .on_select(move |to, window, cx| {
                        window.focus(&jumped, cx);
                        jump(to, window, cx)
                    });
                wizard.child(steps)
            })
            .when(!vertical, |wizard| {
                wizard.children(content).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            Button::new((id.clone(), "back"), "Back")
                                .variant(ButtonVariant::Ghost)
                                .debug_selector({
                                    let prefix = debug_prefix
                                        .clone()
                                        .unwrap_or_else(|| id.to_string().into());
                                    move || format!("wizard-back-{prefix}")
                                })
                                .disabled(!valid || disabled || previous.is_none())
                                .on_click(move |_, window, cx| {
                                    if previous == Some(0) {
                                        window.focus(&to_advance, cx);
                                    }
                                    if let Some(to) = previous {
                                        back(to, window, cx);
                                    }
                                }),
                        )
                        .child(forward),
                )
            })
    }
}
