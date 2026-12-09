use super::*;

pub(super) fn visual(
    editor: MarkdownEditor,
    state: Entity<Visual>,
    switch: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let compact = cx.theme().touch_mode && window.viewport_size().width < window.rem_size() * 16.;
    let (colors, radius, frame, bar, tiny) = {
        let theme = cx.theme();
        (
            theme.colors.clone(),
            theme.radius(Radius::Md),
            theme.radius(Radius::Lg),
            theme.control_height(ControlSize::Lg),
            theme.text_size(TextSize::Xs),
        )
    };
    let document = SharedString::from(editor.field.read(cx).text().to_string());
    let blocks = block_ranges(&document);
    let opened = state
        .read(cx)
        .open
        .as_ref()
        .map(|open| (open.range.clone(), open.input.clone(), open.append));
    if let Some((_, input, _)) = &opened
        && input.read(cx).is_disabled() != editor.disabled
    {
        input.update(cx, |input, cx| input.set_disabled(editor.disabled, cx));
    }
    let field = editor.field.clone();
    let source = |input: &Entity<TextInput>, window: &mut Window, cx: &mut App| {
        div()
            .px_3()
            .py_2()
            .rounded(radius)
            .bg(colors.sunken)
            .child(
                offers(
                    (editor.id.clone(), "offers").into(),
                    input,
                    &editor.people,
                    None,
                    cx,
                )
                .wrap(input.clone(), window, cx),
            )
            .into_any_element()
    };
    let mut rows: Vec<AnyElement> = Vec::new();
    for (ix, range) in blocks.iter().enumerate() {
        if let Some((open_range, input, false)) = &opened
            && open_range == range
        {
            rows.push(source(input, window, cx));
            continue;
        }
        let (state, field, pressed, painted) = (
            state.clone(),
            field.clone(),
            range.clone(),
            document.clone(),
        );
        rows.push(
            div()
                .id((editor.id.clone(), format!("block-{ix}")))
                .debug_selector(move || format!("markdown-block-{ix}"))
                .px_3()
                .py_1()
                .rounded(radius)
                .cursor_text()
                .hover(|block| block.bg(colors.hover.opacity(0.5)))
                .when(!editor.disabled, move |block| {
                    block.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        if field.read(cx).text() != painted.as_ref() {
                            log::error!(
                                "markdown editor: block {pressed:?} left with the text; press dropped"
                            );
                            return;
                        }
                        let range = match commit(&state, &field, cx) {
                            Some((replaced, written)) => shifted(pressed.clone(), &replaced, written),
                            None => pressed.clone(),
                        };
                        open(&state, &field, range, false, false, window, cx);
                    })
                })
                .child(MarkdownRenderer::new(
                    (editor.id.clone(), format!("render-{ix}")),
                    document[range.clone()].to_string(),
                ))
                .into_any_element(),
        );
    }
    if let Some((_, input, true)) = &opened {
        rows.push(source(input, window, cx));
    }
    let (more_state, more_field) = (state.clone(), field.clone());
    let more = div()
        .id((editor.id.clone(), "more"))
        .debug_selector(|| "markdown-more".into())
        .px_3()
        .py_2()
        .cursor_text()
        .text_color(colors.fg_subtle)
        .when(!editor.disabled, move |more| {
            more.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                commit(&more_state, &more_field, cx);
                let end = more_field.read(cx).text().len();
                open(&more_state, &more_field, end..end, true, false, window, cx);
            })
        })
        .when(document.is_empty() && opened.is_none(), |more| {
            more.child("Start writing")
        })
        .when(!document.is_empty(), |more| more.min_h_8());
    let open_input = opened.as_ref().map(|(_, input, _)| input.clone());
    let edges = |last: bool| {
        let (state, field) = (state.clone(), field.clone());
        move |window: &mut Window, cx: &mut App| -> bool {
            let Some((range, input)) = state
                .read(cx)
                .open
                .as_ref()
                .map(|open| (open.range.clone(), open.input.clone()))
            else {
                return false;
            };
            if !at_edge(input.read(cx), last) {
                return false;
            }
            let blocks = block_ranges(field.read(cx).text());
            let target = if last {
                blocks.into_iter().find(|block| block.start >= range.end)
            } else {
                blocks
                    .into_iter()
                    .rev()
                    .find(|block| block.end <= range.start)
            };
            let Some(target) = target else { return false };
            let target = match commit(&state, &field, cx) {
                Some((replaced, written)) => shifted(target, &replaced, written),
                None => target,
            };
            open(&state, &field, target, false, last, window, cx);
            true
        }
    };
    let (up, down) = (edges(false), edges(true));
    let (escape_state, escape_field) = (state.clone(), field.clone());
    let text = document;
    div()
        .id(editor.id.clone())
        .debug_selector(|| "markdown-editor".into())
        .flex()
        .flex_col()
        .when(cx.theme().touch_mode, |frame| frame.min_w_0().w_full())
        .rounded(frame)
        .border_1()
        .border_color(colors.border)
        .bg(colors.surface)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(bar)
                .when(cx.theme().touch_mode, |row| {
                    row.h_auto().min_h(bar).flex_wrap().min_w_0()
                })
                .px_2()
                .border_b_1()
                .border_color(colors.border)
                .child(div().children(open_input.map(|input| {
                    FixedFormatToolbar::new((editor.id.clone(), "tools"), &input)
                        .disabled(editor.disabled)
                })))
                .child(switch),
        )
        .child(
            div()
                .id((editor.id.clone(), "blocks"))
                .flex()
                .flex_col()
                .gap_1()
                .px_2()
                .py_3()
                .when(!editor.disabled, |blocks| {
                    blocks
                        .capture_action(move |_: &Up, window, cx| {
                            if up(window, cx) {
                                cx.stop_propagation();
                            }
                        })
                        .capture_action(move |_: &Down, window, cx| {
                            if down(window, cx) {
                                cx.stop_propagation();
                            }
                        })
                        .on_key_down(move |event, _, cx| {
                            if event.keystroke.key == "escape"
                                && escape_state.read(cx).open.is_some()
                            {
                                cx.stop_propagation();
                                commit(&escape_state, &escape_field, cx);
                            }
                        })
                })
                .children(rows)
                .child(more),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .px_4()
                .when(compact, |footer| {
                    footer.flex_col().items_start().gap_2().px_4()
                })
                .py_2()
                .border_t_1()
                .border_color(colors.border)
                .text_size(tiny)
                .child(WordCount::new(text.clone()))
                .child(ReadingTime::new(text)),
        )
        .into_any_element()
}
