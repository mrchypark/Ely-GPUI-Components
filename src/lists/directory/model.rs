use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct DirEntry {
    pub(super) name: SharedString,
    key: Option<SharedString>,
    pub(super) icon_glyph: Option<SharedString>,
    pub(super) size: Option<u64>,
    size_sort_key: Option<u64>,
    pub(super) size_label: Option<SharedString>,
    modified: Timestamp,
    modified_sort_key: Option<i64>,
    modified_label: Option<SharedString>,
}

impl DirEntry {
    pub fn folder(name: impl Into<SharedString>, modified: Timestamp) -> Self {
        Self {
            name: name.into(),
            key: None,
            icon_glyph: None,
            size: None,
            size_sort_key: None,
            size_label: None,
            modified,
            modified_sort_key: None,
            modified_label: None,
        }
    }

    pub fn file(name: impl Into<SharedString>, size: u64, modified: Timestamp) -> Self {
        Self {
            name: name.into(),
            key: None,
            icon_glyph: None,
            size: Some(size),
            size_sort_key: None,
            size_label: None,
            modified,
            modified_sort_key: None,
            modified_label: None,
        }
    }

    pub fn name(&self) -> &SharedString {
        &self.name
    }

    /// Set a caller identity distinct from the visible name.
    pub fn value(mut self, raw_key: impl Into<SharedString>) -> Self {
        self.key = Some(raw_key.into());
        self
    }

    /// The caller identity, or the visible name for existing entries.
    pub fn key(&self) -> &SharedString {
        self.key.as_ref().unwrap_or(&self.name)
    }

    /// Uses caller-provided row glyph text instead of the derived native icon.
    pub fn icon_glyph(mut self, glyph: impl Into<SharedString>) -> Self {
        self.icon_glyph = Some(glyph.into());
        self
    }

    pub fn is_folder(&self) -> bool {
        self.size.is_none()
    }

    /// A file's size in bytes; none for a folder.
    pub fn size(&self) -> Option<u64> {
        self.size
    }

    /// Uses an opaque caller size for sorting while retaining folder/file identity.
    pub fn size_sort_key(mut self, key: u64) -> Self {
        self.size_sort_key = Some(key);
        self
    }

    /// Keep caller-supplied size text verbatim while retaining `size` for sorting.
    pub fn size_label(mut self, text: impl Into<SharedString>) -> Self {
        self.size_label = Some(text.into());
        self
    }

    pub fn formatted_size(&self) -> String {
        self.size_label
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                self.size
                    .map(|bytes| format::file_size(bytes, false))
                    .unwrap_or_else(|| "—".into())
            })
    }

    pub fn modified(&self) -> Timestamp {
        self.modified
    }

    /// Uses a caller-provided numeric sort key independently of the display timestamp.
    pub fn modified_sort_key(mut self, key: i64) -> Self {
        self.modified_sort_key = Some(key);
        self
    }

    /// Keep caller-supplied modified text verbatim; sort by the numeric override or timestamp.
    pub fn modified_label(mut self, text: impl Into<SharedString>) -> Self {
        self.modified_label = Some(text.into());
        self
    }

    pub fn formatted_modified(&self, now: Timestamp) -> String {
        self.modified_label
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_else(|| format::relative(self.modified, now))
    }
}

/// A column a directory listing can sort by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectorySortColumn {
    Name,
    Size,
    Modified,
}

/// The visible ordering of a directory listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectorySort {
    /// Keep the caller's entry order unchanged.
    Original,
    Ascending(DirectorySortColumn),
    Descending(DirectorySortColumn),
}

impl DirectorySort {
    pub(super) fn column(self) -> Option<DirectorySortColumn> {
        match self {
            Self::Original => None,
            Self::Ascending(column) | Self::Descending(column) => Some(column),
        }
    }

    pub(super) fn ascending(self) -> Option<bool> {
        match self {
            Self::Original => None,
            Self::Ascending(_) => Some(true),
            Self::Descending(_) => Some(false),
        }
    }
}

/// The header cycle for a directory listing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DirectorySortPolicy {
    /// Toggle ascending and descending order, as FileExplorer does.
    #[default]
    Toggle,
    /// Restore the caller's original order after descending order, as DataDirectory does.
    RestoreOriginal,
}

/// Each row's side padding and three gaps, in rems, as `ListItem` lays them.
pub(super) const ROW_CHROME: f32 = 3.75;

/// Entries as a listing first shows them: folders first, then by name.
pub(crate) fn listed(entries: Vec<DirEntry>) -> Vec<DirEntry> {
    sorted(entries, DirectorySortColumn::Name, true)
}

/// A directory's path from the root down as a breadcrumb; a press on a level climbs to it.
pub(crate) fn path_bar(
    id: impl Into<ElementId>,
    path: &[SharedString],
    on_climb: Option<OnClimb>,
    disabled: bool,
) -> Breadcrumb {
    path_bar_with_icons(id, path, None, on_climb, disabled)
}

pub(super) fn path_bar_with_icons(
    id: impl Into<ElementId>,
    path: &[SharedString],
    path_icons: Option<&[Option<SharedString>]>,
    on_climb: Option<OnClimb>,
    disabled: bool,
) -> Breadcrumb {
    let crumbs = path.iter().enumerate().map(|(ix, name)| {
        let glyph = path_icons
            .and_then(|icons| icons.get(ix))
            .and_then(Option::as_ref)
            .filter(|glyph| !glyph.is_empty());
        let label = glyph
            .map(|glyph| SharedString::from(format!("{glyph} {name}")))
            .unwrap_or_else(|| name.clone());
        let crumb = Crumb::new(SharedString::from(ix.to_string()), label);
        if path_icons.is_none() && ix == 0 {
            crumb.icon(IconName::HardDrive)
        } else {
            crumb
        }
    });
    Breadcrumb::new(id, crumbs)
        .disabled(disabled)
        .on_select(move |level, _, window, cx| {
            if let Some(on_climb) = &on_climb {
                on_climb(level, window, cx);
            }
        })
}

/// Entries sorted by `column`, folders always first, ties by name.
pub(crate) fn natural_name(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut at, mut bt) = (0, 0);
    while at < a.len() && bt < b.len() {
        let (ab, bb) = (a.as_bytes(), b.as_bytes());
        if ab[at].is_ascii_digit() && bb[bt].is_ascii_digit() {
            let (a_end, b_end) = (
                (at..a.len())
                    .find(|&ix| !ab[ix].is_ascii_digit())
                    .unwrap_or(a.len()),
                (bt..b.len())
                    .find(|&ix| !bb[ix].is_ascii_digit())
                    .unwrap_or(b.len()),
            );
            let a_digits = &ab[at..a_end];
            let b_digits = &bb[bt..b_end];
            let a_value = a_digits
                .iter()
                .position(|digit| *digit != b'0')
                .map(|ix| &a_digits[ix..])
                .unwrap_or(&[]);
            let b_value = b_digits
                .iter()
                .position(|digit| *digit != b'0')
                .map(|ix| &b_digits[ix..])
                .unwrap_or(&[]);
            match a_value
                .len()
                .cmp(&b_value.len())
                .then_with(|| a_value.cmp(b_value))
            {
                Ordering::Equal => {
                    at = a_end;
                    bt = b_end;
                }
                order => return order,
            }
        } else {
            match ab[at].cmp(&bb[bt]) {
                Ordering::Equal => {
                    at += 1;
                    bt += 1;
                }
                order => return order,
            }
        }
    }
    a.as_bytes()[at..].cmp(&b.as_bytes()[bt..])
}

pub(super) fn sorted_with_name(
    mut entries: Vec<DirEntry>,
    column: DirectorySortColumn,
    ascending: bool,
    natural_name_sort: bool,
) -> Vec<DirEntry> {
    let by_name = |a: &DirEntry, b: &DirEntry| {
        if natural_name_sort {
            natural_name(a.name.as_ref(), b.name.as_ref())
        } else {
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        }
    };
    entries.sort_by(|a, b| {
        let chosen = match column {
            DirectorySortColumn::Name => by_name(a, b),
            DirectorySortColumn::Size => {
                a.size_sort_key.or(a.size).cmp(&b.size_sort_key.or(b.size))
            }
            DirectorySortColumn::Modified => a
                .modified_sort_key
                .unwrap_or(a.modified.as_second())
                .cmp(&b.modified_sort_key.unwrap_or(b.modified.as_second())),
        };
        let chosen = if ascending { chosen } else { chosen.reverse() };
        let order = b
            .is_folder()
            .cmp(&a.is_folder())
            .then(chosen)
            .then_with(|| by_name(a, b));
        if natural_name_sort {
            order
        } else {
            order.then_with(|| a.key().cmp(b.key()))
        }
    });
    entries
}

pub(super) fn sorted(
    entries: Vec<DirEntry>,
    column: DirectorySortColumn,
    ascending: bool,
) -> Vec<DirEntry> {
    sorted_with_name(entries, column, ascending, false)
}

pub(super) fn ordered(
    entries: Vec<DirEntry>,
    sort: DirectorySort,
    natural_name_sort: bool,
) -> Vec<DirEntry> {
    match sort {
        DirectorySort::Original => entries,
        DirectorySort::Ascending(column) => {
            sorted_with_name(entries, column, true, natural_name_sort)
        }
        DirectorySort::Descending(column) => {
            sorted_with_name(entries, column, false, natural_name_sort)
        }
    }
}

pub(super) fn next_sort(
    current: DirectorySort,
    column: DirectorySortColumn,
    policy: DirectorySortPolicy,
) -> DirectorySort {
    match current {
        DirectorySort::Ascending(current) if current == column => DirectorySort::Descending(column),
        DirectorySort::Descending(current)
            if current == column && policy == DirectorySortPolicy::RestoreOriginal =>
        {
            DirectorySort::Original
        }
        DirectorySort::Descending(current) if current == column => DirectorySort::Ascending(column),
        _ => DirectorySort::Ascending(column),
    }
}

pub(super) type OnEntry = Rc<dyn Fn(&DirEntry, &mut Window, &mut App)>;
pub(crate) type OnClimb = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub(super) type OnSort = Rc<dyn Fn(DirectorySortColumn, DirectorySort, &mut Window, &mut App)>;
