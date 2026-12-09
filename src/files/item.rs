use gpui::{App, ElementId, IntoElement, RenderOnce, Window};
use jiff::Timestamp;

use super::FileIcon;
use crate::lists::{DirEntry, ListItem};

/// A file's size and when it changed, or a folder's word and when it changed.
pub(crate) fn detail(entry: &DirEntry, now: Timestamp) -> String {
    let when = entry.formatted_modified(now);
    let kind = match entry.size() {
        Some(_) => entry.formatted_size(),
        None => "Folder".into(),
    };
    [kind, when]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// A file or folder as a row: its icon and name over its size and when it changed. As a `ListItem`, it goes into a `SelectableList`.
#[derive(IntoElement)]
pub struct FileItem {
    id: ElementId,
    entry: DirEntry,
}

impl FileItem {
    pub fn new(id: impl Into<ElementId>, entry: DirEntry) -> Self {
        Self {
            id: id.into(),
            entry,
        }
    }
}

impl From<FileItem> for ListItem {
    fn from(item: FileItem) -> Self {
        let detail = detail(&item.entry, Timestamp::now());
        ListItem::new(item.id, item.entry.name().clone())
            .leading(FileIcon::entry(&item.entry))
            .description(detail)
    }
}

impl RenderOnce for FileItem {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        ListItem::from(self)
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::detail;
    use crate::lists::DirEntry;

    #[test]
    fn detail_keeps_a_caller_modified_label_verbatim() {
        let at = |seconds: i64| Timestamp::from_second(seconds).expect("a time");
        let entry = DirEntry::file("brief.md", 4_800, at(99_700)).modified_label("3 hours ago");

        assert_eq!(detail(&entry, at(100_000)), "4.8 KB · 3 hours ago");
    }

    #[test]
    fn detail_keeps_a_caller_size_label_verbatim() {
        let at = |seconds: i64| Timestamp::from_second(seconds).expect("a time");
        let entry = DirEntry::file("brief.md", 4_800, at(99_700)).size_label("4.8 kB caller text");

        assert_eq!(
            detail(&entry, at(100_000)),
            "4.8 kB caller text · 5 minutes ago"
        );
    }

    #[test]
    fn detail_omits_an_explicitly_blank_modified_label_without_a_separator() {
        let at = |seconds: i64| Timestamp::from_second(seconds).expect("a time");
        let entry = DirEntry::file("brief.md", 4_800, at(99_700)).modified_label("");

        assert_eq!(detail(&entry, at(100_000)), "4.8 KB");
    }
}
