use super::*;

/// One row: its key, which a selection names it by, and a cell for each column.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub(crate) key: SharedString,
    pub(crate) cells: Vec<Cell>,
}

impl Row {
    pub fn new(key: impl Into<SharedString>, cells: impl IntoIterator<Item = Cell>) -> Self {
        Self {
            key: key.into(),
            cells: cells.into_iter().collect(),
        }
    }
}

/// A table's own state: the page, a Shift range's start, the scrolls down and sideways, the header last scrolled into view, column widths, edges and order, opened rows, folded groups, and the cell being edited.
#[derive(Default)]
pub(crate) struct View {
    pub column_target: Option<SharedString>,
    pub column_controls: bool,
    pub measured_widths: HashMap<SharedString, Pixels>,
    pub touch_target: Option<(SharedString, SharedString)>,
    pub page: usize,
    pub paging: Option<(SharedString, Vec<FilterRule>, bool, Option<usize>)>,
    pub anchor: usize,
    pub scroll: UniformListScrollHandle,
    pub sideways: ScrollHandle,
    pub revealed: Option<SharedString>,
    pub widths: HashMap<SharedString, Pixels>,
    pub edges: HashMap<SharedString, Pixels>,
    pub narrowest: Pixels,
    pub order: Vec<SharedString>,
    pub open: HashSet<SharedString>,
    pub folded: HashSet<SharedString>,
    pub editing: Option<(SharedString, SharedString)>,
}

pub(in crate::tables) type OnSelect = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
pub(in crate::tables) type OnPageChange = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;
pub(in crate::tables) type OnSortRequest = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>;

/// Rows under headers. A press on a header sorts, rising then falling then off; Shift adds it to the sort. A header drags to move its column and its edge drags to resize it. A query and filter rules keep rows; pages split long results, or a long table draws only the rows in view. Rows can gather into folding groups, open a detail, or edit a cell in place. With a selection, a box leads each row. Footers show figures; tinted columns show where each number sits.
#[derive(IntoElement)]
pub struct DataTable {
    pub(in crate::tables) id: ElementId,
    pub(in crate::tables) base: Div,
    pub(in crate::tables) columns: Vec<Column>,
    pub(in crate::tables) rows: Rc<Vec<Row>>,
    pub(in crate::tables) query: SharedString,
    pub(in crate::tables) filters: Vec<FilterRule>,
    pub(in crate::tables) any: bool,
    pub(in crate::tables) sorts: Vec<(SharedString, bool)>,
    pub(in crate::tables) natural_text_sort: bool,
    pub(in crate::tables) hidden: Vec<SharedString>,
    pub(in crate::tables) page_size: Option<usize>,
    pub(in crate::tables) virtualized: bool,
    pub(in crate::tables) selected: Option<Vec<SharedString>>,
    pub(in crate::tables) on_select: Option<OnSelect>,
    pub(in crate::tables) on_page_change: Option<OnPageChange>,
    pub(in crate::tables) on_sort_request: Option<OnSortRequest>,
    pub(in crate::tables) footer_cells: Option<Rc<Vec<Cell>>>,
    pub(in crate::tables) detail: Option<Detail>,
    pub(in crate::tables) on_detail_change: Option<OnDetailChange>,
    pub(in crate::tables) group_by: Option<SharedString>,
    pub(in crate::tables) on_edit: Option<OnEdit>,
    pub(in crate::tables) density: Density,
    pub(in crate::tables) disabled: bool,
    pub(in crate::tables) fit_content: bool,
}

impl Styled for DataTable {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}
