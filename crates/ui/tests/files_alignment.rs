mod support;

use gpui_kit::{AppContext as _, ElementId, TestAppContext, test::TestWindowExt as _};

fn key(name: &str, index: u64) -> ElementId {
    ElementId::NamedInteger(name.into(), index)
}

#[gpui_kit::test]
fn sample_loads_the_first_markdown_and_docks_a_persistent_outline(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _) = support::open_shell(cx, support::DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        assert!(w.find("sample-files").visible());
        assert!(w.try_find("markdown-mode").is_none());
        w.click("sample-files", c);

        let tree = w.find("files-tree").bounds();
        let outline = w.find("toc").bounds();
        let document = w.find("preview").bounds();
        assert!((tree.size.width.as_f32() - 252.).abs() < 1.);
        assert!((outline.size.width.as_f32() - 185.).abs() < 1.);
        assert!(outline.origin.x >= document.right());
        let heading = w.find(key("markdown-section", 0)).bounds();
        assert!(
            heading.origin.y >= document.origin.y && (heading.origin.y - document.origin.y).as_f32() < 40.,
            "the short document starts at the top of the reading surface: {heading:?} in {document:?}"
        );
        assert!(w.find("markdown-mode").visible());
        assert!(w.find("markdown-footer").visible());

        w.click(key("heading", 1), c);
        assert_eq!(w.find(key("markdown-section", 0)).label(), Some("OneRust"));
        w.click("outline", c);
        assert!(w.try_find("toc").is_none());
        w.click("outline", c);
        assert!(w.find("toc").visible());
        w.click("files-src-folder", c);
        assert!(w.try_find(key("file", 1)).is_none());
        w.click("files-src-folder", c);
        assert!(w.find(key("file", 1)).visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn source_edit_and_changes_return_to_the_same_sample(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _) = support::open_shell(cx, support::DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click("markdown-edit", c);
        assert!(w.find("markdown-source").visible());
        assert!(w.try_find("toc").is_none());
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            c,
        );
        w.input("# New sample\n\n## 本地编辑\n\nOnly a mock revision.", c);
        w.click("save-edit", c);
        assert!(w.find("toc").visible());
        w.click("changes-tab", c);
        // The changed README opens by default; no need to reselect it.
        assert!(w.find("diff-split").visible());
        let first = w.find(key("file-line", 3)).bounds();
        let second = w.find(key("file-line", 4)).bounds();
        assert!(
            (22. ..28.).contains(&first.size.height.as_f32()),
            "{first:?}"
        );
        assert!(
            (22. ..28.).contains(&(second.origin.y - first.origin.y).as_f32()),
            "{first:?}, {second:?}"
        );
        w.click("diff-split", c);
        assert!(w.find("diff-inline").visible());
        w.click("diff-edit", c);
        assert!(w.find("markdown-source").visible());
        w.click("markdown-read", c);
        assert_eq!(
            w.find(key("markdown-section", 0)).label(),
            Some("New sample")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn file_reference_round_trip_keeps_the_same_project_view(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, support::DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click(key("file", 1), c);
        w.click(key("file-line", 1), c);
        w.click("file-send", c);
        let session = shell.read(c).data().focused_session().unwrap();
        assert!(session.draft.contains("src/main.rs:2-2"));
        assert!(session.prompts.is_empty());
        assert!(w.find("terminal-entry").visible());

        w.click("project-files", c);
        assert!(w.try_find("sample-files").is_none());
        assert!(w.find(key("file", 1)).visible());
        assert!(w.find(key("file-line", 1)).visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn png_mode_controls_follow_the_image_instead_of_the_window_footer(cx: &mut TestAppContext) {
    let (window, _) = support::open_shell(cx, support::DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click(key("file", 5), c);
        let screen = w.find("image-canvas").bounds();
        let image = w.find("image-preview").bounds();
        let options = w.find("image-backing-options").bounds();
        assert!(
            (8. ..18.).contains(&(options.origin.y - image.bottom()).as_f32()),
            "{image:?}, {options:?}"
        );
        assert!((image.center().x - options.center().x).as_f32().abs() < 2.);
        assert!(options.bottom() < screen.bottom() - gpui_kit::px(40.));
        w.click("image-dark", c);
        assert_eq!(w.find("image-backing-options").bounds(), options);
    })
    .unwrap();
}

fn let_editor_idle(cx: &mut TestAppContext, milliseconds: u64) {
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(milliseconds));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn markdown_autosaves_only_after_typing_stops_and_leaves_source_open(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _) = support::open_shell(cx, support::DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click("markdown-edit", c);
        w.press("end", c);
        w.input(" First", c);
        assert_eq!(
            w.find("markdown-save-state").label(),
            Some(onerust_ui::text("editor.unsaved").as_str())
        );
    })
    .unwrap();
    let_editor_idle(cx, 500);
    cx.update_window(window.into(), |_, w, c| w.input(" second", c))
        .unwrap();
    let_editor_idle(cx, 500);
    cx.update_window(window.into(), |_, w, _| {
        assert_eq!(
            w.find("markdown-save-state").label(),
            Some(onerust_ui::text("editor.unsaved").as_str())
        );
    })
    .unwrap();
    let_editor_idle(cx, 300);
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.find("markdown-source").visible());
        assert_eq!(
            w.find("markdown-save-state").label(),
            Some(onerust_ui::text("editor.saved_preview").as_str())
        );
        w.click("changes-tab", c);
        assert!(w.find("file-diff-preview").visible());
        w.click("file-copy", c);
        assert!(
            c.read_from_clipboard()
                .and_then(|item| item.text())
                .unwrap()
                .contains("# OneRust First second")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn markdown_autosave_keeps_both_versions_when_another_window_saves_first(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (first, _) = support::open_shell(cx, support::DESKTOP);
    let (second, _) = support::open_shell(cx, support::DESKTOP);
    for (w, marker) in [(first, " FIRST"), (second, " SECOND")] {
        cx.update_window(w.into(), |_, w, c| {
            w.click("project-files", c);
            w.click("sample-files", c);
            w.click("markdown-edit", c);
            w.press("end", c);
            w.input(marker, c);
        })
        .unwrap();
        if w == first {
            let_editor_idle(cx, 300);
        }
    }
    let_editor_idle(cx, 450); // the first draft has committed; the second is still pending
    let_editor_idle(cx, 400);
    cx.update_window(second.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.find("markdown-source").visible());
        assert_eq!(
            w.find("markdown-save-state").label(),
            Some(onerust_ui::text("editor.conflict").as_str())
        );
        w.click("file-copy", c);
        let draft = c
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap();
        assert!(draft.contains(" SECOND"));
        assert!(!draft.contains(" FIRST"));
        assert!(w.find("inline-file-conflict").visible());
        w.press(if cfg!(windows) { "ctrl-s" } else { "cmd-s" }, c);
        assert!(w.find("conflict-overwrite").visible());
        w.click("compare-draft", c);
        assert!(w.find("revision-diff").visible());
        for (i, marker) in [(3, "FIRST"), (4, "SECOND")] {
            let row = w.find(key("conflict-diff-line", i));
            assert!(row.visible());
            assert!(row.label().unwrap_or_default().contains(marker));
        }
        w.click("conflict-cancel", c);
        assert!(w.find("markdown-source").visible());
        assert!(w.try_find("workbench-panel").is_none());
        w.click("conflict-reload", c);
        assert!(w.find("markdown-source").visible());
        assert!(w.try_find("inline-file-conflict").is_none());
        w.click("file-copy", c);
        let reloaded = c
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap();
        assert!(reloaded.contains(" FIRST"));
        assert!(!reloaded.contains(" SECOND"));
    })
    .unwrap();
    cx.update_window(first.into(), |_, w, c| {
        w.render_frame(c);
        w.click("markdown-read", c);
        w.click("file-copy", c);
        let saved = c
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap();
        assert!(saved.contains(" FIRST"));
        assert!(!saved.contains(" SECOND"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn reader_scroll_and_outline_clicks_keep_the_current_heading_in_sync(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point, px};
    let _language = support::lock_language();
    let (window, _) = support::open_shell(cx, support::DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click("markdown-edit", c);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            c,
        );
        let paragraphs = "This paragraph establishes the scrollable reading area.\n\n".repeat(30);
        c.write_to_clipboard(gpui_kit::ClipboardItem::new_string(format!(
            "# Opening\n\n{paragraphs}## Middle\n\n{paragraphs}## Final\n\n{paragraphs}"
        )));
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-v"
            } else {
                "ctrl-v"
            },
            c,
        );
        w.click("save-edit", c);
        assert_eq!(w.find("active-heading").label(), Some("Opening"));

        let viewport = w.find("preview").bounds();
        let middle = w.find(key("markdown-section", 1)).bounds();
        let delta = middle.top() - viewport.top() + px(35.);
        assert!(delta > viewport.size.height);
        w.scroll("preview", ScrollDelta::Pixels(point(px(0.), -delta)), c);
        assert_eq!(
            w.find("active-heading").label(),
            Some("Middle"),
            "viewport: {viewport:?}, original heading: {middle:?}, moved heading: {:?}",
            w.find(key("markdown-section", 1)).bounds()
        );
        w.scroll("preview", ScrollDelta::Pixels(point(px(0.), px(-5000.))), c);
        assert_eq!(w.find("active-heading").label(), Some("Final"));

        w.click(key("heading", 0), c);
        assert_eq!(w.find("active-heading").label(), Some("Opening"));
        let viewport = w.find("preview").bounds();
        let opening = w.find(key("markdown-section", 0)).bounds();
        assert!(opening.origin.y >= viewport.origin.y);
        assert!(opening.origin.y - viewport.origin.y < px(40.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn file_divider_can_drag_and_media_fixtures_are_reachable(cx: &mut TestAppContext) {
    use gpui_kit::{point, px};
    let _language = support::lock_language();
    let (window, _) = support::open_shell(cx, support::DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        let start = w.find("files-tree-divider").bounds().center();
        w.drag(start, point(start.x + px(73.), start.y), c);
        assert!((w.find("files-tree").bounds().size.width.as_f32() - 325.).abs() < 2.);
        w.click(key("file", 8), c);
        assert!(w.find("pdf-preview-area").visible());
        w.click("pdf-larger", c);
        w.click("pdf-fit", c);
        w.click(key("file", 9), c);
        assert!(w.find("video-preview").visible());
        w.click("video-play", c);
        w.click("video-play", c);
        w.click("files-popout", c);
    })
    .unwrap();
    cx.run_until_parked();
    let detached = cx.update(|c| {
        c.windows()
            .into_iter()
            .find(|handle| *handle != window.into())
            .expect("detached sample files")
    });
    cx.update_window(detached, |_, w, c| {
        w.render_frame(c);
        let start = w.find("files-tree-divider").bounds().center();
        let width = w.find("files-tree").bounds().size.width.as_f32();
        assert!((width - 325.).abs() < 2.);
        w.drag(start, point(start.x - px(73.), start.y), c);
        let resized = w.find("files-tree").bounds().size.width.as_f32();
        assert!((resized - 252.).abs() < 2., "detached resize got {resized}");
    })
    .unwrap();
}
