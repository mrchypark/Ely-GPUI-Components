use std::rc::Rc;

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn table_grid<H, F>(
    id: &ElementId,
    slide: &ScrollHandle,
    total: usize,
    virtualized: bool,
    pinned_any: bool,
    columns: &[Column],
    shown_columns: &[usize],
    body: Rc<Body>,
    scroll: &UniformListScrollHandle,
    rem: Pixels,
    heads: H,
    figures: F,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement
where
    H: Fn(&[usize], bool, &App) -> Div,
    F: Fn(&[usize], bool, &App) -> Option<Div>,
{
    let drawn = body.clone();
    let body = &body;
    let part = |cols: &[usize], lead: bool, window: &mut Window, cx: &mut App| -> Div {
        let lines: Vec<AnyElement> = (0..body.lines.len())
            .map(|at| body.line(at, cols, lead, window, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .child(heads(cols, lead, cx))
            .children(lines)
            .children(figures(cols, lead, cx))
    };
    if total == 0 {
        let theme = cx.theme();
        let least = body.least(shown_columns, true, rem);
        sideways(id, slide)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w(least)
                    .child(heads(shown_columns, true, cx))
                    .child(
                        div()
                            .flex()
                            .justify_center()
                            .py_6()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(theme.colors.fg_subtle)
                            .child("Nothing matches."),
                    ),
            )
            .into_any_element()
    } else if virtualized {
        let (scroll, count, cols) = (scroll.clone(), body.lines.len(), shown_columns.to_vec());
        let least = body.least(shown_columns, true, rem);
        sideways(id, slide)
            .size_full()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .min_h_0()
                    .min_w(least)
                    .child(heads(shown_columns, true, cx))
                    .child(on_axis(
                        uniform_list((id.clone(), "rows"), count, move |range, window, cx| {
                            range
                                .map(|at| drawn.line(at, &cols, true, window, cx))
                                .collect()
                        })
                        .track_scroll(&scroll)
                        .flex_1()
                        .min_h_0(),
                    ))
                    .children(figures(shown_columns, true, cx)),
            )
            .into_any_element()
    } else if pinned_any {
        let (held, moving): (Vec<usize>, Vec<usize>) =
            shown_columns.iter().partition(|col| columns[**col].pinned);
        div()
            .flex()
            .child(part(&held, true, window, cx).flex_none())
            .child(
                sideways(id, slide)
                    .flex_1()
                    .min_w_0()
                    .child(part(&moving, false, window, cx).min_w(body.least(&moving, false, rem))),
            )
            .into_any_element()
    } else {
        let least = body.least(shown_columns, true, rem);
        sideways(id, slide)
            .child(part(shown_columns, true, window, cx).min_w(least))
            .into_any_element()
    }
}
