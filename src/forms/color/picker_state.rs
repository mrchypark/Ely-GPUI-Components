use super::*;

pub(super) struct Grip {
    pub(super) owner: EntityId,
    pub(super) area: Area,
}

/// The picker's own color, which keeps a hue through grays, its hex field, and where its areas sit.
pub(super) struct Picking {
    pub(super) color: Hsva,
    pub(super) committed: Hsla,
    pub(super) field: Entity<TextInput>,
    pub(super) field_baseline: String,
    pub(super) format: Format,
    pub(super) opaque: bool,
    pub(super) on_change: Option<OnColor>,
    pub(super) areas: [Bounds<Pixels>; 3],
    pub(super) touch: Option<(Area, Point<Pixels>)>,
    _events: Subscription,
}

impl Picking {
    pub(super) fn commit(&mut self, color: Hsva, window: &mut Window, cx: &mut Context<Self>) {
        let color = if self.opaque {
            Hsva { a: 1.0, ..color }
        } else {
            color
        };
        let value: Hsla = color.to_rgba().into();
        self.color = color;
        self.committed = value;
        log::debug!("color picker: {}", hex(color.to_rgba()));
        if let Some(on_change) = self.on_change.clone() {
            on_change(value, window, cx);
        }
        cx.notify();
    }
}

pub(super) fn picking(
    id: &ElementId,
    value: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Picking> {
    window.use_keyed_state(
        (id.clone(), "picking"),
        cx,
        |window, cx: &mut Context<Picking>| {
            let field = cx.new(|cx| TextInput::new(window, cx).max_len(9));
            let events = cx.subscribe_in(&field, window, |picking, field, event, window, cx| {
                if !matches!(event, InputEvent::Submit | InputEvent::Blur) {
                    return;
                }
                let text = field.read(cx).text().to_string();
                if text == picking.field_baseline {
                    return;
                }
                match parse_hex(&text) {
                    Ok(rgba) => {
                        picking.field_baseline = text;
                        let color = Hsva::from_rgba(rgba, picking.color.h);
                        picking.commit(color, window, cx);
                    }
                    Err(problem) => {
                        log::info!("color picker: {problem}; kept the last color");
                        let shown = hex(picking.color.to_rgba());
                        picking.field_baseline = shown.clone();
                        field.update(cx, |field, cx| field.set_text(shown, cx));
                    }
                }
            });
            Picking {
                color: Hsva::from_rgba(value.to_rgb(), 0.0),
                committed: value,
                field,
                field_baseline: String::new(),
                format: Format::default(),
                opaque: false,
                on_change: None,
                areas: [Bounds::default(); 3],
                touch: None,
                _events: events,
            }
        },
    )
}
