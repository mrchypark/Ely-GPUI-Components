use std::rc::Rc;

use gpui::{
    App, AvailableSpace, Bounds, ContentMask, DispatchPhase, Element, ElementId,
    ElementInputHandler, Entity, FontStyle, GlobalElementId, Hsla, InspectorElementId, LayoutId,
    MouseMoveEvent, Pixels, Point, SharedString, StrikethroughStyle, Style, TextAlign, TextRun,
    UnderlineStyle, Window, WrappedLine, fill, point, relative, size,
};
#[cfg(target_os = "ios")]
use gpui::{Hitbox, HitboxBehavior, TouchDragEvent, TouchPhase};
#[cfg(target_os = "ios")]
use std::time::Duration;

use super::{Highlight, Layout, TextInput};
use crate::{
    primitives::{caret_bar, caret_width},
    theme::ActiveTheme,
    typography::fit_end,
};

pub(crate) struct TextElement {
    input: Entity<TextInput>,
}

impl TextElement {
    pub fn new(input: Entity<TextInput>) -> Self {
        Self { input }
    }
}

pub(crate) struct Prepaint {
    lines: Rc<[(usize, WrappedLine)]>,
    selections: Vec<Bounds<Pixels>>,
    caret: Option<Bounds<Pixels>>,
    selection_color: Hsla,
    caret_color: Hsla,
    text_align: TextAlign,
    #[cfg(target_os = "ios")]
    touch_hitbox: Hitbox,
}

/// What to show, and whether it is the placeholder.
fn shown(input: &TextInput) -> (String, bool) {
    if input.is_empty() {
        (input.placeholder_text().to_string(), true)
    } else {
        (input.display_text(), false)
    }
}

fn plain_run(len: usize, window: &Window, color: Hsla) -> TextRun {
    TextRun {
        len,
        font: window.text_style().font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// Splits `len` bytes into runs: highlights, and the underlined marked range, over a base run.
fn runs(
    len: usize,
    base: TextRun,
    spans: Vec<(std::ops::Range<usize>, Highlight, bool)>,
    thickness: Pixels,
) -> Vec<TextRun> {
    let mut cuts: Vec<usize> = vec![0, len];
    for (range, ..) in &spans {
        cuts.extend([range.start.min(len), range.end.min(len)]);
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|pair| {
            let (start, end) = (pair[0], pair[1]);
            let mut run = TextRun {
                len: end - start,
                ..base.clone()
            };
            for (range, highlight, underline) in &spans {
                if range.start <= start && end <= range.end {
                    run.color = highlight.color;
                    if highlight.background.is_some() {
                        run.background_color = highlight.background;
                    }
                    if let Some(weight) = highlight.weight {
                        run.font.weight = weight;
                    }
                    if highlight.italic {
                        run.font.style = FontStyle::Italic;
                    }
                    if highlight.strike {
                        run.strikethrough = Some(StrikethroughStyle {
                            thickness,
                            color: Some(highlight.color),
                        });
                    }
                    if *underline {
                        run.underline = Some(UnderlineStyle {
                            color: Some(highlight.color),
                            thickness,
                            wavy: false,
                        });
                    }
                }
            }
            run
        })
        .filter(|run| run.len > 0)
        .collect()
}

/// What to show, whether it is the placeholder, and its runs, the same for measure and paint.
fn shown_runs(input: &TextInput, window: &Window, cx: &App) -> (String, bool, Vec<TextRun>) {
    let theme = cx.theme();
    let (text, placeholder) = shown(input);
    let color = window.text_style().color;
    let base = plain_run(
        text.len(),
        window,
        if placeholder {
            theme.colors.fg_subtle
        } else {
            color
        },
    );
    let mut spans = Vec::new();
    if !placeholder {
        for (range, highlight) in input.highlights(cx) {
            spans.push((range, highlight, false));
        }
        if let Some(marked) = input.marked() {
            let marked = input.display_offset(marked.start)..input.display_offset(marked.end);
            spans.push((marked, Highlight::new(color), true));
        }
    }
    let runs = runs(text.len(), base, spans, theme.underline_thickness());
    (text, placeholder, runs)
}

/// Starts of the hard lines in `text`.
pub(super) fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(ix, _)| ix + 1))
        .collect()
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let input = self.input.read(cx);
        let line_height = window.line_height();
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let Some((min, max)) = input.rows() else {
            style.size.height = line_height.into();
            return (window.request_layout(style, [], cx), ());
        };
        let (text, _, runs) = shown_runs(input, window, cx);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let shaped = window.text_system().shape_text(
                SharedString::from(text.clone()),
                font_size,
                &runs,
                width,
                None,
            );
            let rows: usize = match shaped {
                Ok(lines) => lines
                    .iter()
                    .map(|line| line.wrap_boundaries().len() + 1)
                    .sum(),
                Err(error) => {
                    log::error!("text input: shaping failed: {error:#}");
                    1
                }
            };
            size(
                width.unwrap_or_default(),
                line_height * rows.clamp(min, max) as f32,
            )
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let theme = cx.theme();
        #[cfg(target_os = "ios")]
        let touch_hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let (selection_color, caret_color) = (theme.colors.selection, theme.colors.focus);
        let caret_width = caret_width(
            theme.caret_width().to_pixels(window.rem_size()),
            window.scale_factor(),
        );
        let input = self.input.read(cx);
        let (mut text, placeholder, mut runs) = shown_runs(input, window, cx);
        if placeholder && !input.is_multi_line() {
            text = fit_end(&text, bounds.size.width, window);
            runs = vec![plain_run(text.len(), window, theme.colors.fg_subtle)];
        }
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let text_align = window.text_style().text_align;
        let line_height = window.line_height();
        let wrap = input.rows().map(|_| bounds.size.width);
        let shaped = window
            .text_system()
            .shape_text(text.clone().into(), font_size, &runs, wrap, None)
            .unwrap_or_else(|error| {
                log::error!("text input: shaping failed: {error:#}");
                Default::default()
            });
        let lines: Rc<[(usize, WrappedLine)]> =
            line_starts(&text).into_iter().zip(shaped).collect();
        let focused = !input.is_disabled() && input.focus().is_focused(window);
        let caret_on = input.caret_on();
        self.input.update(cx, |input, _| {
            input.layout = Some(Layout {
                lines: lines.clone(),
                bounds,
                line_height,
                text_align,
                placeholder,
            });
        });
        let input = self.input.read(cx);
        let caret_at = input.position_for(input.display_offset(input.cursor()));
        let scroll = match caret_at {
            // Unfocused, a line shows its start, unless something is selected.
            Some(_) if !focused && !input.is_multi_line() && input.selection().is_empty() => {
                Point::default()
            }
            Some(at) => keep_in_view(input, &lines, at, caret_width, bounds, line_height),
            None => input.scroll,
        };
        let selection = input.selection();
        let selections = if placeholder || selection.is_empty() {
            Vec::new()
        } else {
            let (start, end) = (
                input.display_offset(selection.start),
                input.display_offset(selection.end),
            );
            selection_rects(
                &lines,
                start,
                end,
                line_height,
                bounds.size.width,
                text_align,
            )
            .into_iter()
            .map(|rect| Bounds::new(rect.origin + bounds.origin - scroll, rect.size))
            .collect()
        };
        let caret = caret_at
            .filter(|_| focused && caret_on && selection.is_empty())
            .map(|at| {
                let at = bounds.origin + at - scroll;
                clamp_caret_to_bounds(
                    caret_bar(at, caret_width, line_height, window.scale_factor()),
                    bounds,
                )
            });
        self.input.update(cx, |input, _| input.scroll = scroll);
        Prepaint {
            lines,
            selections,
            caret,
            selection_color,
            caret_color,
            text_align,
            #[cfg(target_os = "ios")]
            touch_hitbox,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.input.read(cx);
        let (focus, scroll, selecting) = (input.focus().clone(), input.scroll, input.selecting());
        window.handle_input(
            &focus,
            ElementInputHandler::new(input.reveal_bounds().unwrap_or(bounds), self.input.clone()),
            cx,
        );
        let line_height = window.line_height();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let mut origins = Vec::with_capacity(prepaint.lines.len());
            let mut top = Pixels::ZERO;
            for (_, line) in prepaint.lines.iter() {
                origins.push(bounds.origin - scroll + point(Pixels::ZERO, top));
                top += line.size(line_height).height;
            }
            for ((_, line), origin) in prepaint.lines.iter().zip(&origins) {
                let washed = line.paint_background(
                    *origin,
                    line_height,
                    prepaint.text_align,
                    Some(bounds),
                    window,
                    cx,
                );
                if let Err(error) = washed {
                    log::error!("text input: wash paint failed: {error:#}");
                }
            }
            for rect in prepaint.selections.drain(..) {
                window.paint_quad(fill(rect, prepaint.selection_color));
            }
            for ((_, line), origin) in prepaint.lines.iter().zip(&origins) {
                let painted = line.paint(
                    *origin,
                    line_height,
                    prepaint.text_align,
                    Some(bounds),
                    window,
                    cx,
                );
                if let Err(error) = painted {
                    log::error!("text input: paint failed: {error:#}");
                }
            }
            if let Some(caret) = prepaint.caret.take() {
                window.paint_quad(fill(caret, prepaint.caret_color));
            }
        });
        if selecting {
            let input = self.input.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.dragging() {
                    input.update(cx, |input, cx| {
                        let at = input.offset_for_point(event.position);
                        input.select_to(at, cx);
                    });
                }
            });
        }
        #[cfg(target_os = "ios")]
        {
            let input = self.input.clone();
            let hitbox = prepaint.touch_hitbox.clone();
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                match event.phase {
                    TouchPhase::Started => {
                        if !hitbox.is_hovered_at(event.start_position, window) {
                            return;
                        }
                        let claimed = input.update(cx, |input, cx| {
                            if input.disabled
                                || !input.focus().is_focused(window)
                                || event.held_for < Duration::from_millis(500)
                            {
                                return false;
                            }
                            let start = input.offset_for_point(event.start_position);
                            let end = input.offset_for_point(event.position);
                            input.select_touch_range(event.start_position, start, end, window, cx);
                            true
                        });
                        if claimed {
                            window.prevent_default();
                        }
                    }
                    TouchPhase::Moved => {
                        input.update(cx, |input, cx| {
                            if !input.owns_touch_selection(event.start_position) {
                                return;
                            }
                            if input.disabled || !input.focus().is_focused(window) {
                                input.finish_touch_selection();
                                return;
                            }
                            let end = input.offset_for_point(event.position);
                            input.select_to(end, cx);
                            let focus = input.focus().clone();
                            cx.defer_in(window, move |_, window, _| {
                                window.notify_text_selection_changed(&focus);
                            });
                        });
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        input.update(cx, |input, _| {
                            if input.owns_touch_selection(event.start_position) {
                                input.finish_touch_selection();
                            }
                        });
                    }
                }
            });
        }
    }
}

/// Scroll that keeps the caret inside the box, clamped to the text.
#[path = "element_layout.rs"]
mod layout;
use layout::{clamp_caret_to_bounds, keep_in_view};
pub(in crate::forms::text) use layout::{row_alignment_offset, selection_rects};
