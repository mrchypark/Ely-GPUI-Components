use super::*;

pub(super) fn touch_grip(
    board: gpui::Entity<Board>,
    key: SharedString,
    grip: Grip,
    focus: FocusHandle,
    tiles: Rc<Vec<Tile>>,
    columns: u32,
    cell: (f32, f32),
    on_change: OnTiles,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                let owns = board
                    .read(cx)
                    .pull
                    .as_ref()
                    .is_some_and(|(held, kind, from, _)| {
                        *held == key && *kind == grip && *from == event.start_position
                    });
                if event.phase == TouchPhase::Started {
                    if window.default_prevented()
                        || !hitbox.is_hovered_at(event.start_position, window)
                    {
                        return;
                    }
                    let Some(tile) = tiles.iter().find(|tile| tile.key == key).cloned() else {
                        return;
                    };
                    board.update(cx, |board, _| {
                        board.pull = Some((key.clone(), grip, event.start_position, tile));
                        board.landing = None;
                    });
                    window.focus(&focus, cx);
                } else if !owns {
                    return;
                }
                window.prevent_default();
                cx.stop_propagation();
                if event.phase == TouchPhase::Cancelled {
                    board.update(cx, |board, cx| {
                        board.pull = None;
                        board.landing = None;
                        cx.notify();
                    });
                    return;
                }
                let Some((_, _, from, start)) = board.read(cx).pull.clone() else {
                    return;
                };
                let by = event.position - from;
                let to = pulled(&start, grip, (f32::from(by.x), f32::from(by.y)), cell);
                if event.phase == TouchPhase::Ended {
                    board.update(cx, |board, cx| {
                        board.pull = None;
                        board.landing = None;
                        cx.notify();
                    });
                    if to != start
                        && let Some(tiles) = arranged(&tiles, to, columns)
                    {
                        on_change(tiles, window, cx);
                    }
                } else {
                    let landing = (to != start).then_some(to);
                    if board.read(cx).landing != landing {
                        board.update(cx, |board, cx| {
                            board.landing = landing;
                            cx.notify();
                        });
                    }
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The tiles in one column in reading order, each as tall as its rows: a grid too narrow for its columns.
pub(super) fn stacked(
    id: ElementId,
    mut tiles: Vec<Tile>,
    mut cards: Vec<(SharedString, AnyElement)>,
    board: gpui::Entity<Board>,
    cx: &App,
) -> AnyElement {
    let sizes = cx.theme().dashboard();
    tiles.sort_by_key(|tile| (tile.y, tile.x));
    let column: Vec<_> = tiles
        .into_iter()
        .filter_map(|tile| {
            let Some(at) = cards.iter().position(|(key, _)| *key == tile.key) else {
                log::error!(
                    "dashboard grid {id:?}: no card for tile {}; left out",
                    tile.key
                );
                return None;
            };
            let card = cards.remove(at).1;
            let key = tile.key.clone();
            Some(
                div()
                    .id((id.clone(), format!("tile-{}", tile.key)))
                    .role(Role::Group)
                    .aria_label(SharedString::from(format!("Dashboard tile {key}")))
                    .debug_selector(move || format!("stacked-{key}"))
                    .h((sizes.row + sizes.gap) * tile.h as f32 - sizes.gap)
                    .child(card),
            )
        })
        .collect();
    if !cards.is_empty() {
        let keys: Vec<_> = cards.iter().map(|(key, _)| key).collect();
        log::error!("dashboard grid: cards with no tile {keys:?}; left out");
    }
    div()
        .id(id)
        .relative()
        .flex()
        .flex_col()
        .gap(sizes.gap)
        .child(measure(board))
        .children(column)
        .into_any_element()
}
