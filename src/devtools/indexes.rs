use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Index {
    pub name: SharedString,
    pub fields: Vec<SharedString>,
    pub unique: bool,
    pub method: SharedString,
}

const METHODS: [&str; 4] = ["btree", "hash", "gin", "gist"];

type OnName = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OnIndex = Rc<dyn Fn(Index, &mut Window, &mut App)>;

/// A new index being drawn up: its name field, fields, uniqueness and method.
struct Draft {
    name: Entity<TextInput>,
    fields: Vec<SharedString>,
    unique: bool,
    method: SharedString,
}

/// A table's indexes, each with its fields, its method and whether it is unique, and a button to drop it; under them, a new one to draw up from the table's fields. Create waits for a name and a field, and asks the owner.
#[derive(IntoElement)]
pub struct IndexManager {
    id: ElementId,
    indexes: Vec<Index>,
    fields: Vec<SharedString>,
    on_drop: OnName,
    on_create: OnIndex,
    disabled: bool,
}

impl IndexManager {
    /// `fields` are the table's, which a new index picks from.
    pub fn new(
        id: impl Into<ElementId>,
        indexes: impl IntoIterator<Item = Index>,
        fields: impl IntoIterator<Item = impl Into<SharedString>>,
        on_create: impl Fn(Index, &mut Window, &mut App) + 'static,
        on_drop: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            indexes: indexes.into_iter().collect(),
            fields: fields.into_iter().map(Into::into).collect(),
            on_drop: Rc::new(on_drop),
            on_create: Rc::new(on_create),
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for IndexManager {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let on_create = self.on_create;
        let on_drop = self.on_drop;
        let id = self.id;
        let disabled = self.disabled;
        let draft = window.use_keyed_state((id.clone(), "draft"), cx, |window, cx| Draft {
            name: cx.new(|cx| TextInput::new(window, cx).placeholder("Index name")),
            fields: Vec::new(),
            unique: false,
            method: "btree".into(),
        });
        let draft_name = draft.read(cx).name.clone();
        draft_name.update(cx, |input, cx| input.set_disabled(disabled, cx));
        let theme = cx.theme();
        let compact = theme.touch_mode && window.bounds().size.width < window.rem_size() * 37.5;
        let rows = self.indexes.iter().map(|index| {
            let (name, on_drop) = (index.name.clone(), on_drop.clone());
            div()
                .debug_selector({
                    let name = index.name.clone();
                    move || format!("table-structure-index-{name}")
                })
                .flex()
                .items_center()
                .when(compact, |row| row.flex_col().items_stretch())
                .gap_2()
                .py_1()
                .border_b_1()
                .border_color(theme.colors.border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(compact, |name| name.w_full().flex_none())
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(Ellipsis::new(index.name.clone())),
                        )
                        .child(
                            div()
                                .text_size(theme.text_size(TextSize::Sm))
                                .text_color(theme.colors.fg_muted)
                                .child(Ellipsis::new(index.fields.join(", "))),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_1()
                        .when(compact, |actions| actions.flex_wrap().max_w_full().gap_2())
                        .children(
                            index
                                .unique
                                .then(|| Badge::new("unique").tone(Tone::Accent)),
                        )
                        .child(Badge::new(index.method.clone()))
                        .child(
                            IconButton::new(
                                (id.clone(), format!("drop-{}", index.name)),
                                IconName::Trash2,
                            )
                            .tooltip("Drop the index")
                            .debug_selector({
                                let name = index.name.clone();
                                move || format!("table-structure-drop-index-{name}")
                            })
                            .disabled(disabled)
                            .on_click(move |_, window, cx| {
                                if !disabled {
                                    log::info!("index manager: drop {name}");
                                    on_drop(&name, window, cx);
                                }
                            }),
                        ),
                )
        });
        let now = draft.read(cx);
        let (name, picked, unique, method) = (
            now.name.clone(),
            now.fields.clone(),
            now.unique,
            now.method.clone(),
        );
        let ready = !name.read(cx).text().trim().is_empty() && !picked.is_empty();
        let [chose, flipped, pick_method, made] = [(); 4].map(|_| draft.clone());
        let methods = Select::new(
            (id.clone(), "method"),
            METHODS.iter().map(|method| Choice::new(*method, *method)),
        )
        .selected(method)
        .disabled(disabled)
        .on_change(move |value, _, cx| {
            if !disabled {
                pick_method.update(cx, |draft, cx| {
                    draft.method = value.clone();
                    cx.notify();
                })
            }
        });
        div()
            .debug_selector(|| "table-structure-indexes".into())
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().flex().flex_col().children(rows))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "table-structure-index-name".into())
                            .child(Input::new(&name)),
                    )
                    .child(
                        MultiSelect::new(
                            (id.clone(), "fields"),
                            self.fields
                                .iter()
                                .map(|field| Choice::new(field.clone(), field.clone())),
                        )
                        .selected(picked)
                        .placeholder("Fields")
                        .disabled(disabled)
                        .on_change(move |values, _, cx| {
                            if !disabled {
                                chose.update(cx, |draft, cx| {
                                    draft.fields = values.to_vec();
                                    cx.notify();
                                })
                            }
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .when(compact, |controls| {
                                controls.flex_col().items_stretch().gap_2()
                            })
                            .child(
                                Switch::new((id.clone(), "unique"), unique)
                                    .label("Unique")
                                    .disabled(disabled)
                                    .on_change(move |on, _, cx| {
                                        if !disabled {
                                            flipped.update(cx, |draft, cx| {
                                                draft.unique = on;
                                                cx.notify();
                                            })
                                        }
                                    }),
                            )
                            .child(div().flex_1().min_w_0().child(methods)),
                    )
                    .child(
                        Button::new((id, "create"), "Create index")
                            .debug_selector(|| "table-structure-create-index".into())
                            .variant(ButtonVariant::Primary)
                            .disabled(disabled || !ready)
                            .on_click(move |_, window, cx| {
                                if disabled {
                                    return;
                                }
                                let index = made.update(cx, |draft, cx| {
                                    let name = SharedString::from(
                                        draft.name.read(cx).text().trim().to_string(),
                                    );
                                    draft
                                        .name
                                        .update(cx, |input, cx| input.set_text(String::new(), cx));
                                    let index = Index {
                                        name,
                                        fields: std::mem::take(&mut draft.fields),
                                        unique: draft.unique,
                                        method: draft.method.clone(),
                                    };
                                    cx.notify();
                                    index
                                });
                                log::info!("index manager: create {}", index.name);
                                on_create(index, window, cx);
                            }),
                    ),
            )
    }
}
