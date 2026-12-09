use super::*;
use gpui::Div;

#[allow(clippy::too_many_arguments)]
pub(super) fn compact_controls(
    bar_id: &ElementId,
    selected: &Option<SharedString>,
    on_select: &Option<model::OnTab>,
    on_pin: &Option<model::OnTab>,
    on_close: &Option<model::OnTab>,
    add_label: &Option<SharedString>,
    on_add: &Option<model::OnAdd>,
    listed: &[Choice],
    chosen: Option<usize>,
    all_tabs: &[EditorTab],
    disabled: bool,
    window: &mut Window,
    cx: &App,
) -> (Option<AnyElement>, Option<Select>, Option<Div>, Option<Div>) {
    let overflow = (!listed.is_empty()).then(|| {
        if disabled {
            return IconButton::new((bar_id.clone(), "overflow-disabled"), IconName::ChevronDown)
                .size(ControlSize::Sm)
                .variant(ButtonVariant::Ghost)
                .tooltip("More tabs")
                .disabled(true)
                .into_any_element();
        }
        let select = on_select.clone();
        let menu = TabOverflowMenu::new((bar_id.clone(), "overflow"), listed.to_vec())
            .on_select(move |id, window, cx| run(&select, "select", id, window, cx));
        let menu = match selected {
            Some(id) => menu.selected(id.clone()),
            None => menu,
        };
        menu.into_any_element()
    });
    let theme = cx.theme();
    let compact_tabs = (!listed.is_empty()).then(|| {
        let select = on_select.clone();
        let selector = Select::new((bar_id.clone(), "compact-select"), listed.to_vec())
            .label("Open tab")
            .disabled(disabled)
            .on_change(move |id, window, cx| run(&select, "select", id, window, cx));
        match &*selected {
            Some(id) => selector.selected(id.clone()),
            None => selector,
        }
    });
    let compact_actions = chosen.and_then(|ix| all_tabs.get(ix)).map(|tab| {
        let tab_disabled = disabled || tab.disabled;
        let pin = tab.pinnable.then(|| {
            let pin = on_pin.clone();
            let id = tab.id.clone();
            let selector = tab.id.clone();
            let action = if tab.pinned { "unpin" } else { "pin" };
            div()
                .flex_none()
                .size(
                    theme.touch_minimum(
                        theme
                            .control_height(ControlSize::Sm)
                            .to_pixels(window.rem_size()),
                    ),
                )
                .debug_selector(move || format!("editor-pin-{selector}"))
                .child(
                    IconButton::new((bar_id.clone(), "compact-pin"), IconName::Pin)
                        .size(ControlSize::Sm)
                        .variant(ButtonVariant::Ghost)
                        .tooltip(if tab.pinned { "Unpin" } else { "Pin" })
                        .disabled(tab_disabled)
                        .when(!tab_disabled, |button| {
                            button.on_click(move |_, window, cx| {
                                run(&pin, action, &id, window, cx);
                            })
                        }),
                )
        });
        let close = tab.closable.then(|| {
            let close = on_close.clone();
            let id = tab.id.clone();
            let selector = tab.id.clone();
            div()
                .flex_none()
                .size(
                    theme.touch_minimum(
                        theme
                            .control_height(ControlSize::Sm)
                            .to_pixels(window.rem_size()),
                    ),
                )
                .debug_selector(move || format!("editor-close-{selector}"))
                .child(
                    IconButton::new((bar_id.clone(), "compact-close"), IconName::X)
                        .size(ControlSize::Sm)
                        .variant(ButtonVariant::Ghost)
                        .tooltip(i18n::text(cx, "dialog.close", &[]))
                        .disabled(tab_disabled)
                        .when(!tab_disabled, |button| {
                            button.on_click(move |_, window, cx| {
                                run(&close, "close", &id, window, cx);
                            })
                        }),
                )
        });
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(pin)
            .children(close)
    });
    let compact_add = add_label.clone().map(|label| {
        let add = on_add.clone();
        div()
            .flex_none()
            .size(
                theme.touch_minimum(
                    theme
                        .control_height(ControlSize::Sm)
                        .to_pixels(window.rem_size()),
                ),
            )
            .child(
                IconButton::new((bar_id.clone(), "compact-add"), IconName::Plus)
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
                    }),
            )
    });

    (overflow, compact_tabs, compact_actions, compact_add)
}
