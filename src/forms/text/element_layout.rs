use super::*;

pub(super) fn keep_in_view(
    input: &TextInput,
    lines: &[(usize, WrappedLine)],
    caret: Point<Pixels>,
    caret_width: Pixels,
    bounds: Bounds<Pixels>,
    line_height: Pixels,
) -> Point<Pixels> {
    let mut scroll = input.scroll;
    if input.is_multi_line() {
        let content = lines.iter().fold(Pixels::ZERO, |sum, (_, line)| {
            sum + line.size(line_height).height
        });
        let view = bounds.size.height;
        if caret.y < scroll.y {
            scroll.y = caret.y;
        } else if caret.y + line_height > scroll.y + view {
            scroll.y = caret.y + line_height - view;
        }
        scroll.y = scroll
            .y
            .clamp(Pixels::ZERO, (content - view).max(Pixels::ZERO));
        scroll.x = Pixels::ZERO;
    } else {
        let content = lines.first().map_or(Pixels::ZERO, |(_, line)| line.width()) + caret_width;
        let view = bounds.size.width;
        if caret.x < scroll.x {
            scroll.x = caret.x;
        } else if caret.x + caret_width > scroll.x + view {
            scroll.x = caret.x + caret_width - view;
        }
        let alignment_offset = match input
            .layout
            .as_ref()
            .map(|layout| layout.text_align)
            .unwrap_or(TextAlign::Left)
        {
            TextAlign::Left => Pixels::ZERO,
            TextAlign::Center => (view - content) / 2.,
            TextAlign::Right => view - content,
        };
        let (min_x, max_x) = if content > view {
            (
                alignment_offset.min(Pixels::ZERO),
                (alignment_offset + content - view).max(Pixels::ZERO),
            )
        } else {
            (Pixels::ZERO, Pixels::ZERO)
        };
        scroll.x = scroll.x.clamp(min_x, max_x);
        scroll.y = Pixels::ZERO;
    }
    scroll
}

/// Keeps only the painted caret stroke inside the mask while retaining logical coordinates.
pub(super) fn clamp_caret_to_bounds(
    caret: Bounds<Pixels>,
    bounds: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let available = (bounds.right() - bounds.left()).max(Pixels::ZERO);
    let width = caret.size.width.min(available);
    let x = caret
        .left()
        .clamp(bounds.left(), (bounds.right() - width).max(bounds.left()));
    Bounds::new(point(x, caret.top()), size(width, caret.size.height))
}

/// Boxes covering display offsets `start..end`, relative to the text origin.
pub(in crate::forms::text) fn selection_rects(
    lines: &[(usize, WrappedLine)],
    start: usize,
    end: usize,
    line_height: Pixels,
    width: Pixels,
    text_align: TextAlign,
) -> Vec<Bounds<Pixels>> {
    let mut rects = Vec::new();
    let mut top = Pixels::ZERO;
    for (line_start, line) in lines {
        let line_end = line_start + line.len();
        let (from, to) = (start.max(*line_start), end.min(line_end));
        if from <= to && start <= line_end && end >= *line_start {
            let at = |ix: usize| {
                line.position_for_index(ix - line_start, line_height)
                    .unwrap_or_default()
            };
            let (a, b) = (at(from), at(to));
            let edge = if end > line_end { width } else { b.x };
            if text_align == TextAlign::Left {
                if a.y == b.y {
                    rects.push(Bounds::from_corners(
                        point(a.x, top + a.y),
                        point(edge.max(a.x), top + a.y + line_height),
                    ));
                } else {
                    rects.push(Bounds::from_corners(
                        point(a.x, top + a.y),
                        point(width, top + a.y + line_height),
                    ));
                    let mut y = a.y + line_height;
                    while y < b.y {
                        rects.push(Bounds::from_corners(
                            point(Pixels::ZERO, top + y),
                            point(width, top + y + line_height),
                        ));
                        y += line_height;
                    }
                    rects.push(Bounds::from_corners(
                        point(Pixels::ZERO, top + b.y),
                        point(edge, top + b.y + line_height),
                    ));
                }
                top += line.size(line_height).height;
                continue;
            }
            let (shift, row_width) = row_alignment(line, a.y, line_height, width, text_align);
            if a.y == b.y {
                rects.push(Bounds::from_corners(
                    point(a.x + shift, top + a.y),
                    point(b.x.max(a.x) + shift, top + a.y + line_height),
                ));
            } else {
                rects.push(Bounds::from_corners(
                    point(a.x + shift, top + a.y),
                    point(shift + row_width, top + a.y + line_height),
                ));
                let mut y = a.y + line_height;
                while y < b.y {
                    let (shift, row_width) = row_alignment(line, y, line_height, width, text_align);
                    rects.push(Bounds::from_corners(
                        point(shift, top + y),
                        point(shift + row_width, top + y + line_height),
                    ));
                    y += line_height;
                }
                let (shift, _) = row_alignment(line, b.y, line_height, width, text_align);
                rects.push(Bounds::from_corners(
                    point(shift, top + b.y),
                    point(b.x + shift, top + b.y + line_height),
                ));
            }
        }
        top += line.size(line_height).height;
    }
    rects
}

pub(in crate::forms::text) fn row_alignment_offset(
    line: &WrappedLine,
    y: Pixels,
    line_height: Pixels,
    width: Pixels,
    text_align: TextAlign,
) -> Pixels {
    row_alignment(line, y, line_height, width, text_align).0
}

fn row_alignment(
    line: &WrappedLine,
    y: Pixels,
    line_height: Pixels,
    width: Pixels,
    text_align: TextAlign,
) -> (Pixels, Pixels) {
    let row = (y / line_height).floor().max(0.) as usize;
    let end = line
        .wrap_boundaries()
        .get(row)
        .map(|boundary| line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index)
        .unwrap_or_else(|| line.len());
    let line_width = line
        .position_for_index(end, line_height)
        .map_or(Pixels::ZERO, |point| point.x);
    let offset = match text_align {
        TextAlign::Left => Pixels::ZERO,
        TextAlign::Center => (width - line_width) / 2.,
        TextAlign::Right => width - line_width,
    };
    (offset, line_width)
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, FontWeight, font, hsla, point, px, size};

    use super::*;

    #[test]
    fn a_highlight_sets_weight_slant_and_strike_on_its_runs() {
        let base = TextRun {
            len: 3,
            font: font("Inter"),
            color: hsla(0., 0., 0., 1.),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let bold = Highlight {
            weight: Some(FontWeight::SEMIBOLD),
            ..Highlight::new(hsla(0., 0., 0.5, 1.))
        };
        let slanted = Highlight {
            italic: true,
            strike: true,
            ..Highlight::new(hsla(0., 0., 0.2, 1.))
        };
        let split = runs(
            3,
            base,
            vec![(0..2, bold, false), (1..3, slanted, false)],
            px(1.),
        );
        let styles: Vec<_> = split
            .iter()
            .map(|run| {
                (
                    run.len,
                    run.font.weight,
                    run.font.style,
                    run.strikethrough.is_some(),
                )
            })
            .collect();
        assert_eq!(
            styles,
            [
                (1, FontWeight::SEMIBOLD, FontStyle::Normal, false),
                (1, FontWeight::SEMIBOLD, FontStyle::Italic, true),
                (1, FontWeight::NORMAL, FontStyle::Italic, true),
            ]
        );
    }

    #[test]
    fn line_starts_follow_newlines() {
        assert_eq!(line_starts("ab\ncd\n"), vec![0, 3, 6]);
        assert_eq!(line_starts(""), vec![0]);
    }

    #[test]
    fn caret_stroke_stays_wholly_inside_the_content_mask_at_both_horizontal_edges() {
        let mask = Bounds::new(point(px(10.), px(4.)), size(px(80.), px(24.)));
        for scale in [1., 1.5, 2.] {
            for x in [mask.left() - px(6.), mask.right()] {
                let stroke = clamp_caret_to_bounds(
                    caret_bar(point(x, mask.top()), px(1.5), mask.size.height, scale),
                    mask,
                );
                assert!(
                    stroke.left() >= mask.left() && stroke.right() <= mask.right(),
                    "{scale}x at {x:?}: {stroke:?} escapes {mask:?}"
                );
            }
        }

        let interior = caret_bar(point(px(40.), mask.top()), px(1.5), mask.size.height, 2.);
        assert_eq!(clamp_caret_to_bounds(interior, mask), interior);
    }
}
