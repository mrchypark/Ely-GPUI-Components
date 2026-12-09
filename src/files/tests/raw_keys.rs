use gpui::{
    Context, Entity, IntoElement, Modifiers, ParentElement, Render, SharedString, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};

use super::{press, settle, setup, then};
use crate::{
    files::{FileExplorer, FileView},
    lists::DirEntry,
};

struct RawKeys {
    view: FileView,
    selected: SharedString,
    picked: Vec<SharedString>,
    opened: Vec<SharedString>,
}

impl Render for RawKeys {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (pick, open) = (cx.entity(), cx.entity());
        let root = vec![DirEntry::folder("Docs", then()).value("raw://folder/docs")];
        let here = vec![
            DirEntry::file("Visible.txt", 10, then()).value("raw://file/visible"),
            DirEntry::file("Other.txt", 10, then()).value("raw://file/other"),
        ];
        div().w(px(640.)).child(
            FileExplorer::new("raw-keys", ["Home", "Docs"], [root, here], self.view)
                .selected(self.selected.clone())
                .on_select(move |key, _, cx| {
                    pick.update(cx, |host, cx| {
                        host.selected = key.clone();
                        host.picked.push(key.clone());
                        cx.notify();
                    })
                })
                .on_open(move |entry, _, cx| {
                    open.update(cx, |host, _| host.opened.push(entry.key().clone()))
                }),
        )
    }
}

fn fixture(view: FileView, cx: &mut TestAppContext) -> (Entity<RawKeys>, &mut VisualTestContext) {
    setup(cx);
    let (host, cx) = cx.add_window_view(move |_, _| RawKeys {
        view,
        selected: "raw://file/visible".into(),
        picked: Vec::new(),
        opened: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    (host, cx)
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let center = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_click(center, Modifiers::none());
    settle(cx);
}

#[gpui::test]
fn list_and_icons_keep_raw_keys_for_selection_and_open(cx: &mut TestAppContext) {
    for (view, selector) in [
        (FileView::List, "list-item-Other.txt"),
        (FileView::Icons, "file-grid-tile-0"),
    ] {
        let (host, cx) = fixture(view, cx);
        click(selector, cx);
        assert_eq!(
            host.read_with(cx, |host, _| host.picked.clone()),
            ["raw://file/other"]
        );
        press("enter", cx);
        assert_eq!(
            host.read_with(cx, |host, _| host.opened.clone()),
            ["raw://file/other"]
        );
    }
}

#[gpui::test]
fn columns_keep_raw_file_keys_and_translate_path_names_to_folder_keys(cx: &mut TestAppContext) {
    let (host, cx) = fixture(FileView::Columns, cx);
    let tree: serde_json::Value =
        serde_json::from_str(&cx.update(|window, _| window.debug_a11y_tree_json().expect("tree")))
            .expect("json");
    assert!(
        tree["nodes"]
            .as_object()
            .expect("nodes")
            .values()
            .any(|node| node["aria"]["label"] == "Docs" && node["aria"]["selected"] == true)
    );
    click("list-item-Other.txt", cx);
    assert_eq!(
        host.read_with(cx, |host, _| host.picked.clone()),
        ["raw://file/other"]
    );
    press("enter", cx);
    assert_eq!(
        host.read_with(cx, |host, _| host.opened.clone()),
        ["raw://file/other"]
    );
}
