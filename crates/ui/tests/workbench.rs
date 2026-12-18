mod support;

use gpui_kit::{AppContext as _, ElementId, TestAppContext, test::TestWindowExt};
use onerust_ui::shell::Route;
use support::{DESKTOP, MINIMUM, open_shell};

fn id(name: &str, i: u64) -> ElementId {
    ElementId::NamedInteger(name.into(), i)
}

#[gpui_kit::test]
fn create_a_project_and_switch_between_matrix_snapshots(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("new-session", c);
        w.input("test-project", c);
        w.click(id("choose-agent", 1), c);
        w.click("panel-confirm", c);
        let data = shell.read(c).data();
        assert_eq!(data.projects.len(), 2);
        assert_eq!(
            data.focused_project().unwrap().path,
            if cfg!(windows) {
                r"C:\Projects\test-project"
            } else {
                "~/projects/test-project"
            }
        );
        assert_eq!(data.focused_session().unwrap().agent.name, "Codex");
        w.click("nav-mission-control", c);
        w.click(id("matrix-session", 0), c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert_eq!(shell.read(c).data().focused, (0, 0));
        w.press("cmd-[", c);
        assert_eq!(shell.read(c).data().focused, (1, 0));
    })
    .unwrap()
}

#[gpui_kit::test]
fn wheel_and_rail_share_session_state(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.click("wheel-launch", c);
        w.click(id("wheel-agent", 2), c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().agent.name,
            "Claude Code"
        );
        w.click("sidebar-divider", c);
        w.click(id("rail-session", 0), c);
        w.right_click(id("rail-session", 0), c);
        w.click(id("menu-entry", 0), c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.input("refactor", c);
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.update_window(window.into(), |_, w, c| {
        assert_eq!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .title
                .as_deref(),
            Some("refactor")
        );
        w.press("cmd-w", c);
        assert_eq!(shell.read(c).data().sessions().count(), 1);
        w.press("cmd-shift-t", c);
        assert_eq!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .title
                .as_deref(),
            Some("refactor")
        );
    })
    .unwrap()
}
#[gpui_kit::test]
fn terminal_prompts_survive_handoff_and_review(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("terminal-entry", c);
        w.input("first request", c);
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.update_window(window.into(), |_, w, c| {
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().prompts,
            ["first request"]
        );
        w.click("session-history", c);
        w.click(id("prompt", 0), c);
        w.click("close-prompts", c);
        w.right_click(id("session-card", 0), c);
        w.click(id("menu-entry", 4), c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.click(id("choose-agent", 1), c);
        w.input("next goal", c);
        w.click("panel-confirm", c);
        w.click("skip-handoff", c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().prompts,
            ["first request", "next goal"]
        );
        w.click("checklist-capsule", c);
        w.click(id("step", 3), c);
        w.click("panel-confirm", c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().prompts,
            ["next goal"]
        );
        assert_eq!(shell.read(c).data().sessions().count(), 3);
        w.click("send-back", c);
        assert_eq!(shell.read(c).data().focused, (0, 2));
        assert!(w.find("notice").visible());
        w.click("view-brief", c);
        assert!(w.try_find("return-plan").is_none());
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.click("return-plan", c);
        assert_eq!(shell.read(c).data().focused, (0, 1));
        assert!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .draft
                .contains("next goal")
        );
    })
    .unwrap()
}

#[gpui_kit::test]
fn files_clean_tree_editor_and_diff(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.press("cmd-o", c);
        assert_eq!(shell.read(c).route(), Route::Files);
        w.click("changes-tab", c);
        w.click("browse-files", c);
        w.click("sample-files", c);
        w.click(id("file", 0), c);
        w.click("markdown-edit", c);
        w.input("Edited", c);
        w.press("cmd-s", c);
        w.click("changes-tab", c);
        w.click(id("file", 0), c);
        assert!(w.find("file-diff-preview").visible());
        assert!(w.find("diff-inline").visible());
        w.click("diff-split", c);
        assert!(w.find("file-diff-rows").visible());
        assert!(w.find(id("file-diff-new-line", 4)).visible());
        w.click("diff-inline", c);
        assert!(w.find(id("file-line", 4)).visible());
        w.click("files-tab", c);
        w.click(id("file", 1), c);
        w.click(id("file-line", 1), c);
        w.click("file-send", c);
        assert!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .draft
                .contains("println!")
        );
        assert_eq!(shell.read(c).route(), Route::Workspace);
        w.press("cmd-o", c);
        w.click("close-files", c);
        assert_eq!(shell.read(c).data().checklist_done, 2);
    })
    .unwrap()
}

#[gpui_kit::test]
fn dashboard_drill_down_reset_and_back(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("nav-dashboard", c);
        w.click(id("period", 3), c);
        w.click(id("usage-filter", 0), c);
        w.click(id("filter-option", 1), c);
        w.click(id("heat", 0), c);
        w.click("reset-filters", c);
        w.click(id("group", 2), c);
        w.click(id("metric", 1), c);
        w.click("models-link", c);
        w.click(id("record", 0), c);
        w.press("escape", c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
    })
    .unwrap()
}

#[gpui_kit::test]
fn draft_and_multiline_paste_stay_local_to_a_session(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("terminal-entry", c);
        w.input("draft", c);
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "cmd-n");
    cx.update(|c| assert_eq!(shell.read(c).data().projects[0].sessions[0].draft, "draft"));
    cx.simulate_keystrokes(window.into(), "cmd-[");
    cx.update_window(window.into(), |_, w, c| {
        w.click("terminal-entry", c);
        assert_eq!(shell.read(c).data().focused, (0, 0));
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "draft"
        );
        c.write_to_clipboard(gpui_kit::ClipboardItem::new_string("one\ntwo".into()));
    })
    .unwrap();
    cx.simulate_keystrokes(
        window.into(),
        if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        },
    );
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.find("paste-preview").visible());
        w.click("panel-confirm", c);
    })
    .unwrap();
    cx.update(|c| {
        let session = shell.read(c).data().focused_session().unwrap();
        assert!(session.draft.contains("draftone"), "{:?}", session.draft);
        assert!(session.prompts.is_empty());
    });
}

#[gpui_kit::test]
fn refresh_shows_temporary_progress(cx: &mut TestAppContext) {
    let (window, _) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("nav-dashboard", c);
        w.click("usage-refresh", c);
        w.render_frame(c);
        assert!(w.find("dashboard-sync").visible());
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find("dashboard-sync").is_none());
    })
    .unwrap()
}

#[gpui_kit::test]
fn shortcuts_and_zoom_belong_to_the_selected_terminal(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.press("cmd-d", c);
        assert!(w.find("workbench-panel").visible());
        assert_eq!(shell.read(c).route(), Route::Workspace);
        w.press("cmd-d", c);
        assert!(w.try_find("workbench-panel").is_none());
        w.press("cmd-=", c);
        w.press("cmd-n", c);
        let data = shell.read(c).data();
        assert_eq!(data.projects[0].sessions[0].font_size, Some(19));
        assert_eq!(data.focused_session().unwrap().font_size, None);
        assert_eq!(shell.read(c).prefs().font_size, 18);
        w.click("title-system-load", c);
        w.click(id("process", 0), c);
        assert_eq!(shell.read(c).data().focused, (0, 0));
        w.press("cmd-0", c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().font_size,
            None
        );
        w.press("cmd-shift-d", c);
        assert_eq!(shell.read(c).route(), Route::Dashboard);
    })
    .unwrap();
}
#[gpui_kit::test]
fn transferring_a_session_keeps_draft_history_and_zoom_and_does_not_leave_a_restore_copy(
    cx: &mut TestAppContext,
) {
    let (window, first) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.press("cmd-=", c);
        w.click("terminal-entry", c);
        w.input("history", c);
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.simulate_input(window.into(), "draft");
    let (second, other) = open_shell(cx, DESKTOP);
    cx.update_window(second.into(), |_, w, c| {
        w.click("title-tab", c);
        w.click(id("move-here", 0), c);
        let session = other.read(c).data().focused_session().unwrap();
        assert_eq!(session.font_size, Some(19));
        assert_eq!(session.prompts, ["history"]);
        assert_eq!(session.draft, "draft");
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "cmd-shift-t");
    cx.update(|c| assert_eq!(first.read(c).data().sessions().count(), 0));
}

#[gpui_kit::test]
fn theme_preview_reverts_on_escape_and_commits_on_return(cx: &mut TestAppContext) {
    use gpui_kit::component::ActiveTheme as _;
    let _lang = support::lock_language();
    let (window, shell) = open_shell(cx, DESKTOP);
    for confirm in [false, true] {
        cx.simulate_keystrokes(window.into(), "cmd-k");
        cx.simulate_input(window.into(), "Nord");
        cx.update_window(window.into(), |_, w, c| w.render_frame(c))
            .unwrap();
        cx.run_until_parked();
        cx.update(|c| assert_eq!(c.theme().background, gpui_kit::rgb(0x2e3440).into()));
        cx.simulate_keystrokes(window.into(), if confirm { "enter" } else { "escape" });
        cx.update(|c| {
            assert_eq!(shell.read(c).prefs().theme, if confirm { 3 } else { 2 });
            assert_eq!(
                c.theme().background,
                gpui_kit::rgb(if confirm { 0x2e3440 } else { 0x282a36 }).into()
            );
        });
    }
}

#[gpui_kit::test]
fn markdown_toolbar_find_and_unsaved_exit(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click(id("file", 0), c);
        w.click("markdown-edit", c);
        w.input("中文示例", c);
        w.click(id("md-format", 0), c);
        w.click("md-find", c);
        w.input("中文", c);
        w.click("md-next", c);
        w.click("md-hide", c);
        w.click("close-files", c);
        assert!(w.find("discard-edit").visible());
        w.click("stay-edit", c);
        assert_eq!(shell.read(c).route(), Route::Files);
        w.press("cmd-w", c);
        w.click("save-leave", c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        w.click("project-files", c);
        w.click("changes-tab", c);
        w.click(id("file", 0), c);
        assert!(w.find("file-diff-preview").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn terminal_rows_copy_or_interrupt_and_links_need_confirmation(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    let line = "open https://example.test/page";
    cx.update_window(window.into(), |_, w, c| {
        w.click("terminal-entry", c);
        w.input(line, c);
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.update_window(window.into(), |_, w, c| {
        w.click(id("terminal-line", 0), c);
        w.press("ctrl-c", c);
        assert_eq!(
            c.read_from_clipboard().and_then(|v| v.text()).as_deref(),
            Some(line)
        );
        w.press("ctrl-v", c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().draft, line);
        w.press("ctrl-c", c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().draft, line);
        w.click(id("terminal-link", 0), c);
        assert!(w.find("link-copy").visible());
        w.click("link-cancel", c);
        assert_eq!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .prompts
                .len(),
            1
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn shell_search_counts_each_hit_and_survives_rename(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.press("cmd-n", c);
        assert!(w.find("shell-badge").visible());
        assert!(w.try_find("title-quota").is_none());
        w.click("terminal-entry", c);
        w.input("测试 PREVIEW preview 测试", c);
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "enter cmd-f");
    cx.simulate_input(window.into(), "preview");
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(w.find("find-count").label(), Some("1/2"));
        w.click("find-next", c);
        assert_eq!(w.find("find-count").label(), Some("2/2"));
        w.click("find-next", c);
        assert_eq!(w.find("find-count").label(), Some("1/2"));
        w.click("find-prev", c);
        assert_eq!(w.find("find-count").label(), Some("2/2"));
        w.right_click(id("session-card", 1), c);
        // Shell has rename, matrix, history and close, not the Agent review/handoff group.
        assert!(w.find(id("menu-entry", 4)).visible());
        assert!(w.try_find(id("menu-entry", 6)).is_none());
        w.click(id("menu-entry", 0), c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.find("terminal-find").visible());
        w.input("local", c);
        w.click("panel-confirm", c);
        assert_eq!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .title
                .as_deref(),
            Some("local")
        );
        w.press("cmd-f", c);
        w.input("测试", c);
        assert_eq!(w.find("find-count").label(), Some("1/2"));
        w.input("xxx", c);
        assert_eq!(w.find("find-count").label(), Some("0/0"));
        w.click("find-close", c);
        assert!(w.try_find("terminal-find").is_none());
    })
    .unwrap()
}

#[gpui_kit::test]
fn concurrent_edits_preserve_both_versions_until_the_user_decides(cx: &mut TestAppContext) {
    let (a, _) = open_shell(cx, DESKTOP);
    let (b, _) = open_shell(cx, DESKTOP);
    for (window, draft) in [(a, "first"), (b, "second")] {
        cx.update_window(window.into(), |_, w, c| {
            w.click("project-files", c);
            w.click("sample-files", c);
            w.click(id("file", 0), c);
            w.click("markdown-edit", c);
            w.press(
                if cfg!(target_os = "macos") {
                    "cmd-a"
                } else {
                    "ctrl-a"
                },
                c,
            );
            w.input(draft, c);
        })
        .unwrap();
    }
    cx.update_window(a.into(), |_, w, c| w.press("cmd-s", c))
        .unwrap();
    cx.update_window(b.into(), |_, w, c| {
        w.press("cmd-s", c);
        w.click("compare-draft", c);
        assert!(w.find("revision-diff").visible());
        w.click("conflict-cancel", c);
        assert!(w.find("inline-file-conflict").visible());
        w.click("conflict-overwrite", c);
        assert!(w.find("markdown-source").visible());
        assert!(w.try_find("inline-file-conflict").is_none());
        w.click("file-copy", c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().as_deref(),
            Some("second")
        );
    })
    .unwrap();
    cx.update_window(a.into(), |_, w, c| {
        w.render_frame(c);
        w.click("file-copy", c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().as_deref(),
            Some("second")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn file_menu_inserts_path_and_preserves_terminal_draft(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("terminal-entry", c);
        w.input("Please review", c)
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.press("cmd-o", c);
        w.click("sample-files", c);
        w.right_click(id("file", 1), c);
        w.click(id("file-menu", 1), c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().as_deref(),
            Some("main.rs")
        );
        w.right_click(id("file", 1), c);
        w.click(id("file-menu", 4), c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "Please review\nsrc/main.rs"
        );
    })
    .unwrap()
}

#[gpui_kit::test]
fn terminal_accepts_typing_after_switching_back_from_a_panel(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.simulate_keystrokes(window.into(), "cmd-n");
    cx.simulate_input(window.into(), "draft");
    cx.simulate_keystrokes(window.into(), "cmd-d escape");
    cx.simulate_input(window.into(), "!");
    cx.update(|c| {
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "draft!"
        )
    });
}

#[gpui_kit::test]
fn a_menu_or_dialog_cannot_capture_another_windows_keys(cx: &mut TestAppContext) {
    let (a, first) = open_shell(cx, MINIMUM);
    let (b, second) = open_shell(cx, MINIMUM);
    cx.update_window(a.into(), |_, w, c| w.right_click(id("session-card", 0), c))
        .unwrap();
    cx.simulate_keystrokes(b.into(), "cmd-shift-d");
    cx.update(|c| {
        assert!(first.read(c).menu().is_some());
        assert_eq!(second.read(c).route(), Route::Dashboard)
    });
    cx.simulate_keystrokes(a.into(), "escape cmd-,");
    cx.simulate_keystrokes(b.into(), "escape");
    cx.update(|c| {
        assert!(first.read(c).settings().is_some());
        assert_eq!(second.read(c).route(), Route::Workspace)
    });
}

#[gpui_kit::test]
fn paste_preview_remove_and_reuse_session_images(cx: &mut TestAppContext) {
    use gpui_kit::{ClipboardItem, Image, ImageFormat};
    let (window, shell) = open_shell(cx, DESKTOP);
    let image = Image::from_bytes(ImageFormat::Svg, br#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="24"><rect width="32" height="24" fill="orange"/></svg>"#.to_vec());
    cx.update_window(window.into(), |_, w, c| {
        w.click("terminal-entry", c);
        w.input("draft", c);
        c.write_to_clipboard(ClipboardItem::new_image(&image));
    })
    .unwrap();
    cx.simulate_keystrokes(
        window.into(),
        if cfg!(target_os = "macos") {
            "cmd-v ctrl-v"
        } else {
            "ctrl-v ctrl-v"
        },
    );
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        let session = shell.read(c).data().focused_session().unwrap();
        assert_eq!(session.draft, "draft");
        assert_eq!(session.attachments.pending.len(), 2);
        w.click(id("image-preview", 0), c);
        w.click("next-image", c);
        w.click("remove-preview", c);
        assert_eq!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .attachments
                .pending
                .len(),
            1
        );
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "cmd-n");
    cx.update(|c| {
        assert!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .attachments
                .pending
                .is_empty()
        )
    });
    cx.simulate_keystrokes(window.into(), "cmd-[ enter");
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        let session = shell.read(c).data().focused_session().unwrap();
        assert!(session.attachments.pending.is_empty());
        assert_eq!(*session.attachments.images(Some(0))[0], image);
        w.click(id("image-preview", 0), c);
        w.click("copy-image", c);
        w.click("done-image", c);
        w.press("cmd-d", c);
        w.click(id("prompt", 0), c);
        w.click(id("reuse", 0), c);
        let session = shell.read(c).data().focused_session().unwrap();
        assert_eq!(session.draft, "draft");
        assert_eq!(*session.attachments.pending[0], image);
        w.press("cmd-d", c);
        w.click(id("prompt", 0), c);
        w.click(id("reuse", 0), c);
        w.click("reuse-cancel", c);
        assert_eq!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .attachments
                .pending
                .len(),
            1
        );
        w.click(id("reuse", 0), c);
        w.click("reuse-replace", c);
        let session = shell.read(c).data().focused_session().unwrap();
        assert_eq!(session.draft, "draft");
        assert_eq!(session.attachments.pending.len(), 1);
        assert_eq!(*session.attachments.pending[0], image);
        w.click(id("remove-image", 0), c);
        assert!(
            shell
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .attachments
                .pending
                .is_empty()
        );
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "ctrl-c");
    cx.update(|c| {
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "draft"
        )
    });
    cx.simulate_keystrokes(
        window.into(),
        if cfg!(target_os = "macos") {
            "cmd-a backspace ctrl-v enter"
        } else {
            "ctrl-a backspace ctrl-v enter"
        },
    );
    cx.update(|c| {
        let session = shell.read(c).data().focused_session().unwrap();
        assert_eq!(session.prompts.len(), 2);
        assert_eq!(session.attachments.sent[&1].0, "");
        assert_eq!(*session.attachments.images(Some(1))[0], image);
    });
}

#[gpui_kit::test]
fn quick_review_and_custom_scope_open_distinct_paths(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.simulate_input(window.into(), "first");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.simulate_input(window.into(), "second");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.update_window(window.into(), |_, w, c| {
        w.right_click(id("session-card", 0), c);
        w.click(id("menu-entry", 3), c);
        w.click(id("menu-reviewer", 0), c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        let item = shell.read(c).data().focused_session().unwrap();
        assert_eq!(item.agent.name, "Codex");
        assert_eq!(item.prompts, ["second"]);
        assert!(w.try_find("workbench-panel").is_none());
        w.click("source-session", c);
        w.right_click(id("session-card", 0), c);
        w.click(id("menu-entry", 3), c);
        w.click("review-scope", c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find(id("choose-agent", 0)).is_none());
        assert!(w.try_find(id("choose-agent", 5)).is_none());
        w.click(id("choose-agent", 2), c);
        w.click(id("scope", 1), c);
        w.input("focus", c);
        w.click("panel-confirm", c);
        let item = shell.read(c).data().focused_session().unwrap();
        assert_eq!(item.agent.name, "Claude Code");
        assert_eq!(item.prompts, ["first", "second", "focus"]);
        w.click("lineage", c);
        w.click(id("lineage-node", 1), c);
        assert_eq!(shell.read(c).data().focused, (0, 1));
        w.right_click(id("session-card", 1), c);
        w.click(id("menu-entry", 6), c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.find("brief-content").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn handoff_keeps_agent_and_restores_the_exact_archived_parent(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.click("wheel-launch", c);
        w.click(id("wheel-agent", 1), c);
        w.right_click(id("session-card", 1), c);
        w.click(id("menu-entry", 4), c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.click("flow-cancel", c);
        assert_eq!(shell.read(c).data().sessions().count(), 2);
        w.right_click(id("session-card", 1), c);
        w.click(id("menu-entry", 4), c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.click("panel-confirm", c);
        let item = shell.read(c).data().focused_session().unwrap();
        assert_eq!(item.agent.name, "Codex");
        assert_eq!(item.source.as_ref().unwrap().parent, 1);
        w.click("view-brief", c);
        w.click("brief-done", c);
        w.click("source-session", c);
        w.click("close-old", c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, 2);
        w.right_click(id("session-card", 0), c);
        w.click(id("menu-entry", 6), c);
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.click("source-session", c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, 1);
        w.press("cmd-shift-t", c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn moving_a_review_preserves_the_parent_draft_across_windows(cx: &mut TestAppContext) {
    let (first, original) = open_shell(cx, DESKTOP);
    cx.simulate_input(first.into(), "draft before review");
    cx.update_window(first.into(), |_, w, c| {
        w.right_click(id("session-card", 0), c);
        w.click(id("menu-entry", 3), c);
        w.click(id("menu-reviewer", 0), c);
    })
    .unwrap();
    cx.run_until_parked();
    let (second, other) = open_shell(cx, MINIMUM);
    cx.update_window(second.into(), |_, w, c| {
        w.click("title-tab", c);
        w.click(id("move-here", 1), c);
        assert_eq!(other.read(c).data().focused_session().unwrap().id, 1);
    })
    .unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    cx.update_window(second.into(), |_, w, c| {
        w.render_frame(c);
        w.click("send-back", c);
        let original = original.read(c).data().focused_session().unwrap();
        assert_eq!(original.id, 0);
        assert!(
            original.draft.starts_with("draft before review\n"),
            "{:?}",
            original.draft
        );
        assert!(original.draft.contains("Codex"));
        assert!(original.prompts.is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn palette_fork_keeps_context_and_pins_navigation_above_long_transcripts(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let mut data = onerust_ui::placeholder::Snapshot::sample();
    data.projects[0].sessions[0].prompts = (0..80).map(|i| format!("command-{i}")).collect();
    let (window, shell) = support::open_shell_with(cx, MINIMUM, data);
    cx.simulate_keystrokes(window.into(), "cmd-k");
    cx.simulate_input(window.into(), &onerust_ui::text("ui.fork_session"));
    cx.simulate_keystrokes(window.into(), "enter");
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        let child = shell.read(c).data().focused_session().unwrap();
        assert_eq!(
            child.source.as_ref().unwrap().kind,
            onerust_ui::placeholder::Continuation::Fork
        );
        assert_eq!(child.prompts.len(), 80);
        assert!(w.find("source-session").visible());
        w.press("cmd-f", c);
        assert!(w.find("terminal-find").bounds().origin.y >= w.find("lineage").bounds().bottom());
        w.press("escape", c);
        w.click("source-session", c);
        assert_eq!(shell.read(c).data().focused, (0, 0));
    })
    .unwrap();
}

#[gpui_kit::test]
fn saved_changes_and_review_keep_the_same_patch_after_later_edits(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, MINIMUM);
    let patch = cx
        .update_window(window.into(), |_, w, c| {
            w.click("project-files", c);
            w.click("sample-files", c);
            w.click(id("file", 0), c);
            w.click("markdown-edit", c);
            w.press(
                if cfg!(target_os = "macos") {
                    "cmd-a"
                } else {
                    "ctrl-a"
                },
                c,
            );
            w.input(
                "# Demo\n\nA local workspace for agent sessions.\n\n## Getting started\n\n新内容",
                c,
            );
            w.press("cmd-s", c);
            w.click("changes-tab", c);
            w.click(id("file", 0), c);
            w.click("file-copy", c);
            let patch = c.read_from_clipboard().unwrap().text().unwrap();
            assert!(patch.contains("-# OneRust\n+# Demo"), "{patch}");
            assert!(patch.contains("\n A local workspace"));
            assert!(patch.contains("+新内容"));
            w.click(id("file-line", 4), c);
            w.click("file-copy", c);
            assert_eq!(c.read_from_clipboard().unwrap().text().unwrap(), "+# Demo");
            w.click("close-files", c);
            w.right_click(id("session-card", 0), c);
            w.click(id("menu-entry", 3), c);
            w.click(id("menu-reviewer", 0), c);
            patch
        })
        .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.click("project-files", c);
        w.click("files-tab", c);
        w.click(id("file", 0), c);
        w.click("markdown-edit", c);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            c,
        );
        w.input("later edit", c);
        w.press("cmd-s", c);
        w.click("close-files", c);
        let link = shell
            .read(c)
            .data()
            .focused_session()
            .unwrap()
            .source
            .as_ref()
            .unwrap();
        assert_eq!(link.diff.as_deref(), Some(patch.as_str()));
        w.click("view-brief", c);
        w.click("copy-brief", c);
        let report = c.read_from_clipboard().unwrap().text().unwrap();
        assert!(report.contains(&patch));
        assert!(!report.contains("later edit"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn pending_handoff_can_cancel_finish_or_lose_its_source(cx: &mut TestAppContext) {
    for action in ["cancel", "finish", "switch", "escape", "search", "files"] {
        let (win, shell) = open_shell(cx, MINIMUM);
        cx.simulate_input(win.into(), "original");
        cx.simulate_keystrokes(win.into(), "enter");
        cx.simulate_input(win.into(), "unsent");
        cx.update_window(win.into(), |_, w, c| {
            w.right_click(id("session-card", 0), c);
            w.click(id("menu-entry", 4), c);
        })
        .unwrap();
        cx.update_window(win.into(), |_, w, c| {
            w.render_frame(c);
            w.input("new goal", c);
            w.click("panel-confirm", c);
            assert!(w.find("cancel-handoff").visible());
            assert_eq!(shell.read(c).data().sessions().count(), 1);
            match action {
                "cancel" => w.click("cancel-handoff", c),
                "switch" => w.press("cmd-n", c),
                "escape" => w.press("escape", c),
                "search" => w.press("cmd-f", c),
                "files" => w.click("project-files", c),
                _ => {}
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(4));
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, c| {
            w.render_frame(c);
            if action == "search" {
                assert!(w.find("terminal-find").visible());
                assert_eq!(shell.read(c).data().sessions().count(), 1);
                w.press("escape", c);
                w.click("skip-handoff", c);
            }
            if action == "files" {
                assert_eq!(shell.read(c).route(), Route::Files);
                assert!(w.try_find("skip-handoff").is_none());
                assert_eq!(shell.read(c).data().sessions().count(), 1);
                w.click("close-files", c);
                assert!(w.find("skip-handoff").visible());
                w.click("skip-handoff", c);
            }
            assert!(w.try_find("skip-handoff").is_none(), "{action}");
            let data = shell.read(c).data();
            assert_eq!(data.projects[0].sessions[0].draft, "unsent");
            match action {
                "finish" | "search" | "files" => assert_eq!(
                    data.focused_session().unwrap().prompts,
                    ["original", "new goal"]
                ),
                "switch" => assert_eq!(data.focused_session().unwrap().agent.name, "Shell"),
                _ => assert_eq!(data.sessions().count(), 1),
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn first_task_suggestions_are_editable_and_do_not_submit_on_click(cx: &mut TestAppContext) {
    let mut data = onerust_ui::placeholder::Snapshot::sample();
    data.projects.clear();
    data.checklist_done = 0;
    let (window, shell) = support::open_shell_with(cx, MINIMUM, data);
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.click("change-folder", c);
        w.input("/tmp/demo", c);
        w.click("panel-confirm", c);
        assert!(w.find("project-folder-ready").visible());
        w.click("panel-confirm", c);
        assert_eq!(
            shell.read(c).data().focused_project().unwrap().path,
            "/tmp/demo"
        );
        w.press("cmd-w", c);
        w.click("reopen", c);
        w.click("guide-theme-next", c);
        w.click("panel-confirm", c);
        w.click("panel-confirm", c);
        w.click("dismiss-starters", c);
        assert!(w.try_find("starter-list").is_none());
        w.click("checklist-capsule", c);
        w.click(id("step", 0), c);
        w.click(id("starter", 1), c);
        let data = shell.read(c).data();
        assert_eq!(data.checklist_done, 0);
        assert!(data.focused_session().unwrap().draft.contains("index.html"));
        assert!(data.focused_session().unwrap().prompts.is_empty());
        assert!(w.try_find("starter-list").is_none());
    })
    .unwrap();
    cx.simulate_input(window.into(), "!");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        let data = shell.read(c).data();
        assert_eq!(data.checklist_done, 1);
        assert!(data.focused_session().unwrap().prompts[0].ends_with('!'));
        assert!(w.try_find("starter-list").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn terminal_drag_selects_partial_utf8_lines_in_both_directions(cx: &mut TestAppContext) {
    use gpui_kit::{ClipboardItem, point, px};
    let (window, _) = open_shell(cx, MINIMUM);
    for line in ["abc中文123", "xyz第二行"] {
        cx.simulate_input(window.into(), line);
        cx.simulate_keystrokes(window.into(), "enter");
    }
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        let at = |n, x| {
            let b = w.find(id("terminal-line", n)).bounds();
            point(b.left() + px(x), b.center().y)
        };
        let start = at(0, 57.);
        let end = at(1, 57.);
        let left = at(0, 23.);
        let right = at(0, 700.);
        w.drag(left, start, c);
        assert_eq!(c.read_from_clipboard().unwrap().text().unwrap(), "abc");
        w.drag(start, right, c);
        assert_eq!(c.read_from_clipboard().unwrap().text().unwrap(), "中文123");
        for (a, b) in [(start, end), (end, start)] {
            w.drag(a, b, c);
            assert_eq!(
                c.read_from_clipboard().unwrap().text().unwrap(),
                "中文123\nxyz"
            );
            c.write_to_clipboard(ClipboardItem::new_string("".into()));
            w.press(
                if cfg!(target_os = "macos") {
                    "cmd-c"
                } else {
                    "ctrl-c"
                },
                c,
            );
            assert_eq!(
                c.read_from_clipboard().unwrap().text().unwrap(),
                "中文123\nxyz"
            );
            w.press("ctrl-c", c);
            assert_eq!(
                c.read_from_clipboard().unwrap().text().unwrap(),
                "中文123\nxyz"
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn soft_wrapping_and_find_do_not_change_copied_text(cx: &mut TestAppContext) {
    use gpui_kit::{point, px};
    let (window, _) = open_shell(cx, MINIMUM);
    let prompt = "Hello 你好 👋 next ".repeat(10) + "end";
    cx.simulate_input(window.into(), &prompt);
    cx.simulate_keystrokes(window.into(), "enter cmd-f");
    cx.simulate_input(window.into(), "你好");
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        let b = w.find(id("terminal-line", 0)).bounds();
        assert!(b.size.height > px(40.));
        w.drag(
            point(b.left() + px(23.), b.top() + px(6.)),
            point(b.right() - px(4.), b.bottom() - px(6.)),
            c,
        );
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-c"
            } else {
                "ctrl-c"
            },
            c,
        );
        assert_eq!(c.read_from_clipboard().unwrap().text().unwrap(), prompt);
        w.click("terminal-entry", c);
        w.input("editable draft", c);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            c,
        );
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-c"
            } else {
                "ctrl-c"
            },
            c,
        );
        assert_eq!(
            c.read_from_clipboard().unwrap().text().unwrap(),
            "editable draft"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn terminal_paste_replaces_input_selection_and_respects_cursor(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.simulate_input(window.into(), "abc");
    cx.update_window(window.into(), |_, w, c| {
        c.write_to_clipboard(gpui_kit::ClipboardItem::new_string("中文".into()));
        w.press("left", c);
        w.press("ctrl-v", c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "ab中文c"
        );
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            c,
        );
        w.press("ctrl-v", c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "中文"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn option_drag_selects_columns_and_keeps_short_rows(cx: &mut TestAppContext) {
    use gpui_kit::{Modifiers, point, px, test::TestEventExt};
    let mut data = onerust_ui::placeholder::Snapshot::sample();
    data.projects[0].sessions[0].prompts = vec!["123alpha".into(), "x".into(), "456bravo".into()];
    let (win, _) = support::open_shell_with(cx, MINIMUM, data);
    cx.update_window(win.into(), |_, w, c| {
        w.render_frame(c);
        let a = w.find(id("terminal-line", 0)).bounds();
        let b = w.find(id("terminal-line", 2)).bounds();
        let start = point(a.left() + px(57.), a.center().y);
        let end = point(b.left() + px(90.), b.center().y);
        for (from, to) in [(start, end), (end, start)] {
            w.change_modifiers(
                Modifiers {
                    alt: true,
                    ..Default::default()
                },
                c,
            );
            w.drag(from, to, c);
            w.change_modifiers(Modifiers::default(), c);
            assert_eq!(
                c.read_from_clipboard().unwrap().text().unwrap(),
                "alp\n\nbra"
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn dragging_past_the_top_scrolls_until_release(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton::Left, point, px, test::TestEventExt};
    let mut data = onerust_ui::placeholder::Snapshot::sample();
    data.projects[0].sessions[0].prompts = (0..80).map(|i| format!("line {i}")).collect();
    let (win, _) = support::open_shell_with(cx, MINIMUM, data);
    let (outside, initial) = cx
        .update_window(win.into(), |_, w, c| {
            w.render_frame(c);
            w.render_frame(c);
            let b = w.find(id("terminal-line", 79)).bounds();
            let p = point(b.left() + px(24.), b.center().y);
            let out = point(p.x, w.find("terminal").bounds().top() - px(26.));
            w.pointer_down(p, Left, c);
            w.pointer_move(out, Some(Left), c);
            (out, b.top())
        })
        .unwrap();
    let tick = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(48));
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, c| {
            w.render_frame(c);
            w.find(id("terminal-line", 79)).bounds().top()
        })
        .unwrap()
    };
    let moved = tick(cx);
    assert!(moved > initial, "{initial:?} -> {moved:?}");
    assert!(tick(cx) > moved);
    let after = cx
        .update_window(win.into(), |_, w, c| {
            w.pointer_up(outside, Left, c);
            assert!(
                c.read_from_clipboard()
                    .unwrap()
                    .text()
                    .unwrap()
                    .contains("line 78")
            );
            w.find(id("terminal-line", 79)).bounds().top()
        })
        .unwrap();
    assert_eq!(tick(cx), after);
    cx.update_window(win.into(), |_, w, c| {
        let p = w.find(id("terminal-line", 70)).bounds().center();
        let bottom = w.find("terminal").bounds().bottom();
        w.pointer_down(p, Left, c);
        w.pointer_move(point(p.x, bottom + px(22.)), Some(Left), c);
    })
    .unwrap();
    assert!(tick(cx) < after);
    cx.update_window(win.into(), |_, w, c| {
        let p = w.find(id("terminal-line", 70)).bounds().center();
        w.pointer_move(p, Some(Left), c);
    })
    .unwrap();
    let stopped = tick(cx);
    assert_eq!(tick(cx), stopped);
    cx.update_window(win.into(), |_, w, c| {
        w.pointer_move(outside, Some(Left), c);
        w.press("cmd-n", c);
        w.pointer_up(outside, Left, c);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    cx.update_window(win.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find(id("terminal-line", 79)).is_none());
        assert!(w.find("terminal-entry").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn choose_the_intended_terminal_link_without_copying_sentence_punctuation(cx: &mut TestAppContext) {
    use gpui_kit::{Modifiers, MouseButton, point, px, test::TestEventExt};
    let mut data = onerust_ui::placeholder::Snapshot::sample();
    data.projects[0].sessions[0].prompts = vec![
        "文档：https://example.test/docs，另见 [说明](https://example.test/a_(b)?q=%20)。".into(),
        "http://a.test https://b.test".into(),
        "file:///tmp/example ftp://example.test https://".into(),
    ];
    let (win, _) = support::open_shell_with(cx, MINIMUM, data);
    cx.update_window(win.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find(id("terminal-link", 2)).is_none());
        w.click(id("terminal-link", 0), c);
        w.click(id("link-choice", 1), c);
        w.click("link-copy", c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().unwrap(),
            "https://example.test/a_(b)?q=%20"
        );
        let b = w.find(id("terminal-line", 1)).bounds();
        let p = point(b.left() + px(222.), b.center().y);
        w.change_modifiers(
            Modifiers {
                platform: true,
                ..Default::default()
            },
            c,
        );
        w.pointer_down(p, MouseButton::Left, c);
        w.pointer_up(p, MouseButton::Left, c);
        w.change_modifiers(Modifiers::default(), c);
        assert!(w.try_find(id("link-choice", 0)).is_none());
        w.click("link-copy", c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().unwrap(),
            "https://b.test"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn conversation_has_no_mock_usage_bar_but_dashboard_and_quota_still_open(cx: &mut TestAppContext) {
    use onerust_ui::placeholder::{SessionStatus, Snapshot};
    let _language = support::lock_language();
    for (size, status) in [
        (DESKTOP, SessionStatus::Ready),
        (MINIMUM, SessionStatus::Running),
    ] {
        let mut data = Snapshot::sample();
        data.projects[0].sessions[0].status = status;
        data.projects[0].sessions[0].activity.phase = if status == SessionStatus::Running {
            1
        } else {
            0
        };
        let (win, shell) = support::open_shell_with(cx, size, data);
        cx.update_window(win.into(), |_, w, c| {
            assert!(w.find("terminal-entry").visible());
            assert!(w.try_find("telemetry").is_none());
            w.click("sidebar-toggle", c);
            assert!(w.find("terminal-entry").visible());
            assert!(w.try_find("telemetry").is_none());
            w.click("sidebar-toggle", c);
            w.press("cmd-w", c);
            assert!(w.find("restore").visible());
            w.click("restore", c);
            assert_eq!(
                shell.read(c).data().focused_session().unwrap().status,
                status
            );
            assert!(w.try_find("telemetry").is_none());
            w.click("title-quota", c);
            assert!(shell.read(c).quota_card().is_some());
            w.click("quota-dashboard", c);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, c| {
            w.render_frame(c);
            assert_eq!(shell.read(c).route(), Route::Dashboard);
            assert!(w.try_find("telemetry").is_none());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn context_snooze_fallback_and_archived_history(cx: &mut TestAppContext) {
    let mut sample = onerust_ui::placeholder::Snapshot::sample();
    sample.projects[0].sessions[0].activity.context = 89;
    let (win, shell) = support::open_shell_with(cx, MINIMUM, sample.clone());
    cx.update_window(win.into(), |_, w, c| {
        w.click("snooze", c);
        assert!(w.try_find("snooze").is_none());
        w.click("terminal-entry", c);
        w.input("next", c);
    })
    .unwrap();
    cx.simulate_keystrokes(win.into(), "enter");
    cx.update_window(win.into(), |_, w, c| {
        w.render_frame(c);
        let item = shell.read(c).data().focused_session().unwrap();
        assert_eq!(item.activity.context, 90, "{:?}", item.prompts);
        assert!(w.find("context-handoff").visible());
        w.remove_window();
    })
    .unwrap();

    sample.projects[0].sessions[0].activity.context = 97;
    let (win, shell) = support::open_shell_with(cx, MINIMUM, sample);
    cx.update_window(win.into(), |_, w, c| {
        w.click("terminal-entry", c);
        w.input("continue", c);
    })
    .unwrap();
    cx.simulate_keystrokes(win.into(), "enter");
    cx.update_window(win.into(), |_, w, c| {
        w.render_frame(c);
        let active = shell.read(c).data().focused_session().unwrap().id;
        assert_eq!(shell.read(c).data().sessions().count(), 2);
        w.press("cmd-w", c);
        w.press("cmd-d", c);
        w.click("history-list", c);
        w.click(id("history-id", active as u64), c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().unwrap(),
            (active + 1).to_string()
        );
        w.click(id("history-open", active as u64), c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, active);
        assert!(w.find("close-prompts").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn reading_outline_and_editor_recovery(cx: &mut TestAppContext) {
    let (win, shell) = open_shell(cx, DESKTOP);
    cx.update_window(win.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click(id("file", 0), c);
        w.click("reading", c);
        assert!(
            w.find("toc").visible(),
            "the wide reader docks its outline by default"
        );
        w.click(id("heading", 1), c);
        for i in 1..=4 {
            w.click("file-info", c);
            w.click(id("issue", i), c);
            assert!(w.try_find("markdown-edit").is_none());
            w.click("file-retry", c);
        }
        w.click("markdown-edit", c);
        w.input("retry-save", c);
        w.click("file-info", c);
        w.click(id("issue", 5), c);
        w.press("cmd-s", c);
        assert!(w.find("save-edit").visible());
        w.click("file-retry", c);
        w.click("file-copy", c);
        assert!(
            c.read_from_clipboard()
                .unwrap()
                .text()
                .unwrap()
                .contains("retry-save")
        );
        assert_eq!(shell.read(c).route(), Route::Files);
    })
    .unwrap();
}

#[gpui_kit::test]
fn archived_history_is_available_in_an_empty_project(cx: &mut TestAppContext) {
    let (win, shell) = open_shell(cx, MINIMUM);
    cx.simulate_input(win.into(), "restore this");
    cx.simulate_keystrokes(win.into(), "enter cmd-w cmd-d");
    cx.update_window(win.into(), |_, w, c| {
        w.render_frame(c);
        w.click(id("history-open", 0), c);
        assert!(w.find(id("prompt", 0)).visible());
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().prompts,
            ["restore this"]
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn pricing_can_be_opened_at_minimum_width(cx: &mut TestAppContext) {
    let (win, _) = open_shell(cx, MINIMUM);
    cx.update_window(win.into(), |_, w, c| {
        w.click("nav-dashboard", c);
        w.click("coverage", c);
        w.click("pricing-done", c);
        assert!(w.try_find("workbench-panel").is_none());
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn windows_shortcuts_dispatch_from_the_workspace_and_settings(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.simulate_keystrokes(window.into(), "ctrl-,");
    cx.update(|c| assert!(shell.read(c).settings().is_some()));
    cx.simulate_keystrokes(window.into(), "ctrl-,");
    cx.update(|c| assert!(shell.read(c).settings().is_none()));
    cx.simulate_keystrokes(window.into(), "ctrl-k");
    cx.update(|c| assert!(shell.read(c).palette().is_some()));
    cx.simulate_keystrokes(window.into(), "escape");
    cx.update_window(window.into(), |_, w, c| {
        w.press("ctrl-shift-r", c);
        assert!(w.find("rename-cancel").visible());
        w.press("escape", c);
        w.press("ctrl-shift-h", c);
        assert!(w.find("workbench-panel").visible());
        w.press("ctrl-shift-h", c);
        assert!(w.try_find("workbench-panel").is_none());
        w.press("ctrl-shift-m", c);
        assert_eq!(shell.read(c).route(), Route::ProjectMatrix);
        w.press("ctrl-shift-d", c);
        assert_eq!(shell.read(c).route(), Route::Dashboard);
        w.press("ctrl-shift-o", c);
        assert_eq!(shell.read(c).route(), Route::Files);
        w.press("ctrl-shift-o", c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        w.press("ctrl-n", c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().agent.name,
            "Shell"
        );
        w.press("ctrl-w", c);
        assert_ne!(
            shell.read(c).data().focused_session().unwrap().agent.name,
            "Shell"
        );
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn windows_app_menu_and_compact_explorer_at_maximum_scale(cx: &mut TestAppContext) {
    use onerust_ui::shell::prefs::{Scale, ThemeModeChoice};
    let _language = support::lock_language();
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.click("app-menu", c);
        w.click(id("app-mode", 1), c);
        assert_eq!(shell.read(c).prefs().theme_mode, ThemeModeChoice::Light);
        w.click(id("app-color", 14), c);
        assert_eq!(shell.read(c).prefs().theme, 14);
        w.click(id("app-mode", 2), c);
        assert_eq!(shell.read(c).prefs().theme_mode, ThemeModeChoice::Dark);
        w.click(id("app-scale", 3), c);
        assert_eq!(shell.read(c).prefs().scale, Scale::ExtraLarge);
        w.press("escape", c);
        let start = w.find("sidebar-divider").bounds().center();
        w.drag(start, gpui_kit::point(gpui_kit::px(440.), start.y), c);
        w.press("ctrl-shift-o", c);
        assert!(w.try_find("files-tab").is_none());
        w.click("sample-files", c);
        w.click(id("file", 0), c);
        assert!(w.try_find("files-tab").is_none());
        assert!(w.find("markdown-edit").visible());
        w.click("toggle-tree", c);
        assert!(w.find("files-tab").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn explicit_windows_paths_keep_the_leaf_and_absolute_file_separator(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell_with(cx, DESKTOP, support::empty_workspace());
    cx.update_window(window.into(), |_, w, c| {
        w.click("change-folder", c);
        w.input(r"D:\Workspaces\Mock Project\", c);
        w.click("panel-confirm", c);
        assert!(w.find("project-folder-ready").visible());
        w.click("panel-confirm", c);
        let project = shell.read(c).data().focused_project().unwrap();
        assert_eq!(project.name, "Mock Project");
        assert_eq!(project.path, r"D:\Workspaces\Mock Project");
        w.click("project-files", c);
        w.click("sample-files", c);
        w.right_click(id("file", 1), c);
        w.click(id("file-menu", 3), c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().as_deref(),
            Some(r"D:\Workspaces\Mock Project\src\main.rs")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn pending_input_and_approval_offer_distinct_controls(cx: &mut TestAppContext) {
    use onerust_ui::placeholder::{SessionStatus, Snapshot};
    let mut data = Snapshot::sample();
    let approval = &mut data.projects[0].sessions[0];
    approval.status = SessionStatus::Waiting;
    approval.activity.phase = 8;
    let mut waiting = approval.clone();
    waiting.activity.phase = 4;
    data.projects[0].sessions.push(waiting);
    let (window, shell) = support::open_shell_with(cx, DESKTOP, data);
    cx.update_window(window.into(), |_, w, c| {
        assert!(w.find(id("decision", 1)).visible());
        assert!(w.try_find("continue-input").is_none());
        w.click("terminal-entry", c);
        w.press("ctrl-c", c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().status,
            SessionStatus::Waiting
        );
        let waiting = shell.read(c).data().projects[0].sessions[1].id;
        w.click(id("session-card", waiting as u64), c);
        assert!(w.find("continue-input").visible());
        assert!(w.try_find(id("decision", 1)).is_none());
        w.click("continue-input", c);
        w.input("response", c);
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.update(|c| {
        let item = shell.read(c).data().focused_session().unwrap();
        assert_eq!(item.status, SessionStatus::Running);
        assert_eq!(item.prompts.last().unwrap(), "response");
    });
}

#[gpui_kit::test]
fn reusing_a_prompt_protects_unsent_input_and_escape_restores_history(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.simulate_input(window.into(), "first");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.simulate_input(window.into(), "new");
    cx.update_window(window.into(), |_, w, c| {
        w.press("cmd-d", c);
        w.click(id("prompt", 0), c);
        w.click(id("reuse", 0), c);
        assert!(w.find("reuse-replace").visible());
        w.press("escape", c);
        assert!(w.find(id("reuse", 0)).visible());
        assert_eq!(shell.read(c).data().focused_session().unwrap().draft, "new");
        w.click(id("reuse", 0), c);
        w.click("reuse-append", c);
        let item = shell.read(c).data().focused_session().unwrap();
        assert_eq!(item.draft, "new\nfirst");
        assert_eq!(item.prompts.len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn editor_can_resume_after_changing_tabs_and_leaving_for_dashboard(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click(id("file", 0), c);
        w.click("markdown-edit", c);
        w.input("local draft", c);
        w.click("changes-tab", c);
        w.click("resume-draft", c);
        w.press("cmd-shift-d", c);
        assert_eq!(shell.read(c).route(), Route::Dashboard);
        w.press("cmd-o", c);
        w.click("resume-draft", c);
        w.press(if cfg!(windows) { "ctrl-s" } else { "cmd-s" }, c);
        w.click("file-copy", c);
        assert!(
            c.read_from_clipboard()
                .unwrap()
                .text()
                .unwrap()
                .contains("local draft")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn preview_tools_cancel_timeout_retry_and_open_mock_sessions(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = open_shell(cx, DESKTOP);
    onerust_ui::set_locale("en");
    let step = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
    };
    cx.update_window(window.into(), |_, w, c| {
        w.click("sidebar-wechat", c);
        let initial = w.find("probe-status").label().unwrap().to_string();
        w.click("preview-probe", c);
        assert_ne!(w.find("probe-status").label(), Some(initial.as_str()));
        w.click("preview-probe", c);
        assert_eq!(w.find("probe-status").label(), Some(initial.as_str()));
        w.press("escape", c);
        w.click("sidebar-ip", c);
        w.click("preview-probe", c);
    })
    .unwrap();
    step(cx);
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(w.find("probe-status").label(), Some("Connection timed out"));
        w.click("preview-probe", c);
    })
    .unwrap();
    step(cx);
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(w.find("probe-status").label(), Some("192.0.2.8"));
        w.press("escape", c);
        w.click("app-notifications", c);
        w.press("escape", c);
        w.click("app-logs", c);
        let item = shell.read(c).data().focused_session().unwrap().id;
        w.click(id("preview-session", item as u64), c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert!(w.try_find("workbench-panel").is_none());
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn windows_menu_keeps_the_launch_grid_and_panel_actions_at_narrow_scale(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point, px};
    use onerust_ui::shell::prefs::{Locale, Scale};
    let _language = support::lock_language();
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.click("app-menu", c);
        w.click(id("app-scale", 3), c);
        assert_eq!(shell.read(c).prefs().scale, Scale::ExtraLarge);
        w.click("app-menu-language", c);
        w.click(id("app-language", 5), c);
        assert_eq!(shell.read(c).prefs().locale, Locale::Es);
        let frame = w.find("workbench-panel").bounds();
        for key in [
            id("app-mode", 0),
            id("app-mode", 2),
            id("app-agent", 4),
            id("app-scale", 3),
        ] {
            let band = w.find(key).bounds();
            assert!(band.left() >= frame.left() && band.right() <= frame.right());
        }
        w.scroll(
            "workbench-panel",
            ScrollDelta::Pixels(point(px(0.), px(-1000.))),
            c,
        );
        assert!(w.find("app-menu-about").visible());
        w.click("app-menu-remote", c);
        assert!(w.find("preview-probe").visible());
        w.press("escape", c);
        w.click("app-menu", c);
        w.click(id("app-agent", 1), c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().agent.name,
            "Codex"
        );
        assert!(w.try_find("workbench-panel").is_none());
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn sidebar_search_matches_across_projects_without_replacing_drafts(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("en");
    let mut data = onerust_ui::placeholder::Snapshot::sample();
    data.projects[0].sessions[0].prompts = vec!["draft search text".into(), "tag other".into()];
    data.projects[0].sessions[0].draft = "unfinished".into();
    let mut other = data.projects[0].clone();
    other.name = "第二个工作区".into();
    other.path = r"C:\Projects\different".into();
    other.sessions[0].title = Some("搜索样例".into());
    other.sessions[0].prompts = vec!["中文搜索样例".into(), "private in memory".into()];
    other.sessions[0].draft = "also unfinished".into();
    data.projects.push(other);
    let (window, shell) = support::open_shell_with(cx, MINIMUM, data);
    cx.update_window(window.into(), |_, w, c| {
        w.click("sidebar-prompt-search", c);
        w.input("搜索样例", c);
        assert!(w.find(id("prompt-search-match", 1)).visible());
        w.click(id("prompt-search-scope", 1), c);
        assert!(w.try_find(id("prompt-search-match", 0)).is_none());
        w.click(id("prompt-search-scope", 0), c);
        w.click(id("prompt-search-copy", 1), c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().as_deref(),
            Some("中文搜索样例")
        );
        w.click("prompt-search-clear", c);
        w.input("第二个工作区 中文", c);
        assert!(w.find(id("prompt-search-match", 0)).visible());
        assert!(w.try_find(id("prompt-search-match", 1)).is_none());
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(shell.read(c).data().focused, (1, 0));
        assert_eq!(
            shell.read(c).data().projects[0].sessions[0].draft,
            "unfinished"
        );
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "also unfinished"
        );
        assert!(w.try_find("prompt-search-input").is_none());
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "ctrl-shift-f down enter");
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(shell.read(c).data().focused, (0, 0));
        w.press("ctrl-shift-f", c);
        w.press("escape", c);
        assert!(w.try_find("prompt-search-input").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn sample_dashboard_coverage_and_sync_failure_are_visible_then_retryable(cx: &mut TestAppContext) {
    use gpui_kit::base::Root;
    use onerust_ui::{run::PreviewScenario, shell::AppShell};
    support::init(cx);
    let window = cx.open_window(MINIMUM, |w, c| {
        let shell = c.new(|c| AppShell::preview(PreviewScenario::UsageRefreshFailure, w, c));
        Root::new(shell, w, c)
    });
    cx.update_window(window.into(), |_, w, c| {
        w.click("nav-dashboard", c);
        assert!(w.find(id("heat-partial", 0)).visible());
        assert!(w.find(id("heat-missing", 136)).visible());
        w.click("usage-refresh", c);
        assert!(w.find("dashboard-sync").visible());
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.find("dashboard-sync-error").visible());
        w.click("dashboard-retry", c);
        assert!(w.find("dashboard-sync").visible());
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find("dashboard-sync-error").is_none());
        assert!(w.try_find("dashboard-sync").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_preview_starts_the_guide_and_exposes_empty_workspace_and_usage(cx: &mut TestAppContext) {
    use gpui_kit::base::Root;
    use onerust_ui::{run::PreviewScenario, shell::AppShell};
    support::init(cx);
    let w = cx.open_window(MINIMUM, |w, c| {
        let shell = c.new(|c| AppShell::preview(PreviewScenario::Empty, w, c));
        Root::new(shell, w, c)
    });
    cx.update_window(w.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.find("guide-theme-next").visible());
        w.click("skip-guide", c);
        assert!(w.find("change-folder").visible());
        w.click("nav-dashboard", c);
        assert!(w.find("dashboard-empty").visible());
        assert!(w.try_find(id("heat-partial", 0)).is_none());
    })
    .unwrap()
}

#[cfg(windows)]
#[gpui_kit::test]
fn additional_agent_uses_the_same_simulated_install_and_launch_flow(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.click("app-menu", c);
        assert!(w.find(id("app-agent", 8)).visible());
        w.click(id("app-agent", 6), c);
        assert!(w.find("install-confirm").visible());
        assert_eq!(shell.read(c).data().sessions().count(), 1);
        w.click("install-confirm", c);
    })
    .unwrap();
    cx.run_until_parked();
    for _ in 0..10 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(125));
        cx.run_until_parked();
    }
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        w.press("escape", c);
        w.click("app-menu", c);
        w.click(id("app-agent", 6), c);
        assert_eq!(shell.read(c).data().sessions().count(), 2);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().agent.name,
            "ZCode"
        );
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn reference_shortcuts_separate_unread_current_history_and_global_search(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.simulate_keystrokes(window.into(), "ctrl-shift-u");
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert!(w.find(id("session-unread", 0)).visible());
        w.press("ctrl-shift-h", c);
        assert!(w.find("close-prompts").visible());
        assert!(w.try_find("prompt-search-input").is_none());
        w.press("ctrl-shift-f", c);
        assert!(w.find("prompt-search-input").visible());
        w.press("escape", c);
        assert!(w.find("close-prompts").visible());
        w.press("escape", c);
        w.press("ctrl-n", c);
        w.click(id("session-card", 0), c);
        assert!(w.try_find(id("session-unread", 0)).is_none());
        w.press("ctrl-shift-d", c);
        assert_eq!(shell.read(c).route(), Route::Dashboard);
    })
    .unwrap();
}

#[cfg(not(windows))]
#[gpui_kit::test]
fn opening_an_existing_folder_requires_a_separate_launch_confirm(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    let input = if cfg!(windows) {
        r"C:\Projects\sample-review"
    } else {
        "/tmp/sample-review"
    };
    cx.update_window(window.into(), |_, w, c| {
        w.click("new-session", c);
        w.click("open-existing", c);
        w.input(input, c);
        w.click(id("choose-agent", onerust_ui::placeholder::SHELL as u64), c);
        w.click("panel-confirm", c);
        assert!(w.find("project-folder-ready").visible());
        assert_eq!(shell.read(c).data().projects.len(), 1);

        w.click("project-change-folder", c);
        assert!(w.try_find("project-folder-ready").is_none());
        w.input(input, c);
        w.click("panel-confirm", c);
        assert!(w.find("project-folder-ready").visible());
        w.click("panel-confirm", c);

        let data = shell.read(c).data();
        assert_eq!(data.focused_project().unwrap().path, input);
        assert_eq!(data.focused_session().unwrap().agent.name, "Shell");
        assert_eq!(data.projects.len(), 2);
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn native_folder_picker_keeps_cancel_and_open_as_separate_actions(cx: &mut TestAppContext) {
    use std::path::PathBuf;
    let _language = support::lock_language();
    let (window, shell) = open_shell(cx, DESKTOP);
    let original = r"C:\OneRust-Fixtures\sample-review";
    let replacement = r"C:\OneRust-Fixtures\another-preview";
    let act = |cx: &mut TestAppContext, name| {
        cx.update_window(window.into(), |_, w, c| {
            w.render_frame(c);
            w.click(name, c);
        })
        .unwrap()
    };
    act(cx, "new-session");
    act(cx, "open-existing");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories);
        assert!(!options.files && !options.multiple);
        None
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find("project-folder-ready").is_none());
        assert!(w.find("open-existing").visible());
        assert_eq!(shell.read(c).data().projects.len(), 1);
    })
    .unwrap();

    act(cx, "open-existing");
    cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from(original)]));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(w.find("project-folder-ready").label(), Some(original));
        assert_eq!(shell.read(c).data().projects.len(), 1);
        assert_eq!(shell.read(c).data().sessions().count(), 1);
    })
    .unwrap();

    act(cx, "project-change-folder");
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(w.find("project-folder-ready").label(), Some(original));
    })
    .unwrap();

    act(cx, "project-change-folder");
    cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from(replacement)]));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert_eq!(w.find("project-folder-ready").label(), Some(replacement));
        assert_eq!(shell.read(c).data().projects.len(), 1);
        w.click("panel-confirm", c);
        let data = shell.read(c).data();
        assert_eq!(data.focused_project().unwrap().path, replacement);
        assert_eq!(data.focused_session().unwrap().agent.name, "Shell");
        assert_eq!(data.projects.len(), 2);
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_late_folder_choice_never_mutates_a_reopened_project_card(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("new-session", c);
        w.click("open-existing", c);
        w.press("escape", c);
        w.click("new-session", c);
    })
    .unwrap();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![r"D:\OneRust-Fixtures\stale".into()]));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.find("open-existing").visible());
        assert!(w.try_find("project-folder-ready").is_none());
        assert_eq!(shell.read(c).data().projects.len(), 1);
        assert_eq!(shell.read(c).data().sessions().count(), 1);
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn folder_picker_result_is_ignored_after_its_parent_window_closes(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (origin, _) = open_shell(cx, DESKTOP);
    let (separate, separate_shell) = open_shell(cx, DESKTOP);
    cx.update_window(origin.into(), |_, w, c| {
        w.click("new-session", c);
        w.click("open-existing", c);
        w.remove_window();
    })
    .unwrap();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![r"D:\OneRust-Fixtures\closed".into()]));
    cx.run_until_parked();
    cx.update_window(separate.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find("project-folder-ready").is_none());
        assert_eq!(separate_shell.read(c).data().projects.len(), 1);
        assert_eq!(separate_shell.read(c).data().sessions().count(), 1);
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn windows_new_window_opens_mock_shell_in_current_project_only(cx: &mut TestAppContext) {
    use gpui_kit::base::Root;
    use onerust_ui::shell::AppShell;
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("new-session", c);
        w.input("parallel-window-review", c);
        w.click("panel-confirm", c);
        w.press("ctrl-shift-n", c);
    })
    .unwrap();
    cx.run_until_parked();
    let next = cx
        .windows()
        .into_iter()
        .find(|handle| *handle != window.into())
        .expect("new window");
    cx.update_window(next, |view, _, c| {
        let Ok(root) = view.downcast::<Root>() else {
            panic!("wrapped desktop window");
        };
        let Ok(opened) = root.read(c).view().clone().downcast::<AppShell>() else {
            panic!("desktop workbench");
        };
        let parent = shell.read(c).data();
        let child = opened.read(c).data();
        assert_eq!(
            child.focused_project().unwrap().name,
            "parallel-window-review"
        );
        assert_eq!(child.sessions().count(), 1);
        assert_eq!(child.focused_session().unwrap().agent.name, "Shell");
        assert_eq!(parent.sessions().count(), 2);
        assert_ne!(parent.focused_session().unwrap().agent.name, "Shell");
    })
    .unwrap();
}

#[gpui_kit::test]
fn standalone_files_window_keeps_the_main_window_and_guards_its_draft(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click("markdown-edit", c);
        w.click("files-popout", c);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert!(w.find("terminal-entry").visible());
        w.click("project-files", c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert_eq!(c.windows().len(), 2);
    })
    .unwrap();
    let detached = cx.update(|c| {
        let windows = c.windows();
        assert_eq!(windows.len(), 2);
        windows
            .into_iter()
            .find(|handle| *handle != window.into())
            .unwrap()
    });
    cx.update_window(detached, |_, w, c| {
        w.render_frame(c);
        assert!(w.find("file-window").visible());
        assert!(w.find("files-tree").visible());
        assert!(w.try_find("files-popout").is_none());
        assert!(w.find("markdown-source").visible());
        w.input("# Unsaved synthetic draft", c);
        w.click("file-window-return", c);
        assert_eq!(c.windows().len(), 2);
        assert!(w.find("markdown-source").visible());
        w.press(if cfg!(windows) { "ctrl-s" } else { "cmd-s" }, c);
        // Saving explicitly returns to reading mode; switch back to verify
        // that docking restores a clean source view.
        w.click("markdown-edit", c);
        w.click("file-window-return", c);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, c| {
        assert_eq!(c.windows().len(), 1);
        assert_eq!(shell.read(c).route(), Route::Files);
        assert!(w.find("files-tree").visible());
        assert!(w.find("markdown-source").visible());
        w.click("file-copy", c);
        assert!(
            c.read_from_clipboard()
                .and_then(|clip| clip.text())
                .unwrap()
                .contains("Unsaved synthetic draft")
        );
    })
    .unwrap();
}

fn open_detached_sample_files(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
) -> gpui_kit::AnyWindowHandle {
    cx.update_window(window, |_, w, c| {
        w.click("project-files", c);
        w.click("sample-files", c);
        w.click("files-popout", c);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|c| {
        c.windows()
            .into_iter()
            .find(|handle| *handle != window)
            .expect("detached sample files")
    })
}

#[gpui_kit::test]
fn detached_file_references_append_to_main_without_overwriting_drafts_or_images(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{Image, ImageFormat};
    let image = std::sync::Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        b"<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8'><rect width='8' height='8'/></svg>".to_vec(),
    ));
    let mut data = onerust_ui::placeholder::Snapshot::sample();
    data.projects[0].sessions[0].draft = "Original unsent input".into();
    data.projects[0].sessions[0]
        .attachments
        .pending
        .push(image.clone());
    let (window, main) = support::open_shell_with(cx, DESKTOP, data);
    let detached = open_detached_sample_files(cx, window.into());
    cx.update_window(detached, |_, w, c| {
        w.click("markdown-edit", c);
        w.input("Detached Markdown draft", c);
        w.click(id("file", 1), c);
        w.click(id("file-line", 1), c);
        w.click("file-send", c);
        assert!(w.find("file-window").visible());
        assert!(w.find("notice").visible());
        w.click("notice", c);
        w.click(id("file", 0), c);
        w.click("resume-draft", c);
        assert!(w.find("markdown-source").visible());
        w.click("file-copy", c);
        assert!(
            c.read_from_clipboard()
                .and_then(|clip| clip.text())
                .unwrap()
                .contains("Detached Markdown draft")
        );
        let data = main.read(c).data();
        assert_eq!(data.sessions().count(), 1);
        let session = data.focused_session().unwrap();
        assert_eq!(
            session.draft,
            "Original unsent input\nsrc/main.rs:2-2\n    println!(\"Welcome to OneRust\");"
        );
        assert_eq!(
            session.attachments.pending.as_slice(),
            std::slice::from_ref(&image)
        );
        assert!(session.prompts.is_empty());
    })
    .unwrap();

    cx.update_window(window.into(), |_, w, c| {
        assert!(w.try_find("close-files").is_none());
        let field = w.find("terminal-entry").bounds();
        assert!(field.size.height.as_f32() >= 3. * 18., "{field:?}");
        w.click("terminal-entry", c);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            c,
        );
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-c"
            } else {
                "ctrl-c"
            },
            c,
        );
        let copied = c
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap();
        assert!(
            copied.starts_with("Original unsent input\nsrc/main.rs:2-2\n"),
            "{copied:?}"
        );
        assert!(
            main.read(c)
                .data()
                .focused_session()
                .unwrap()
                .prompts
                .is_empty()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn detached_file_references_become_unavailable_when_main_closes(cx: &mut TestAppContext) {
    use gpui_kit::base::Root;
    use onerust_ui::shell::AppShell;
    let (window, main) = open_shell(cx, DESKTOP);
    let detached = open_detached_sample_files(cx, window.into());
    cx.update_window(detached, |_, w, c| {
        w.render_frame(c);
        assert!(w.find("file-send").visible());
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, _| w.remove_window())
        .unwrap();
    cx.run_until_parked();
    cx.update_window(detached, |view, w, c| {
        w.render_frame(c);
        assert!(w.find("file-send-unavailable").visible());
        assert!(w.try_find("file-send").is_none());
        w.right_click(id("file", 0), c);
        assert!(w.find("file-menu-send-unavailable").visible());
        assert!(w.try_find(id("file-menu", 4)).is_none());
        let Ok(root) = view.downcast::<Root>() else {
            panic!("native file window root");
        };
        let Ok(shell) = root.read(c).view().clone().downcast::<AppShell>() else {
            panic!("file window workbench");
        };
        assert_eq!(shell.read(c).data().sessions().count(), 0);
        assert!(
            main.read(c)
                .data()
                .focused_session()
                .unwrap()
                .draft
                .is_empty()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn pinned_file_window_refuses_to_reference_into_another_project(cx: &mut TestAppContext) {
    let (window, main) = open_shell(cx, DESKTOP);
    let detached = open_detached_sample_files(cx, window.into());
    cx.update_window(detached, |_, w, c| {
        w.click("file-window-follow", c);
        assert!(w.find("file-send").visible());
    })
    .unwrap();
    cx.update_window(window.into(), |_, w, c| {
        w.click("new-session", c);
        w.input("other-synthetic-project", c);
        w.click("panel-confirm", c);
        assert_eq!(
            main.read(c).data().focused_project().unwrap().name,
            "other-synthetic-project"
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(detached, |_, w, c| {
        w.render_frame(c);
        assert!(w.find("file-send-unavailable").visible());
        assert!(w.try_find("file-send").is_none());
        let data = main.read(c).data();
        assert_eq!(data.sessions().count(), 2);
        assert!(
            data.projects
                .iter()
                .flat_map(|p| &p.sessions)
                .all(|session| session.draft.is_empty())
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn quick_reference_is_a_nested_menu_at_narrow_windows_and_restores_focus(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.click("app-menu", c);
        w.click(id("app-scale", 3), c);
        w.scroll(
            "workbench-panel",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-1000.))),
            c,
        );
        assert!(w.find("app-menu-keys").visible());
        w.click("app-menu-keys", c);
        let keys = w.find("shortcut-reference").bounds();
        let main = w.find("workbench-panel").bounds();
        assert!(keys.left() >= main.right() - gpui_kit::px(8.));
        assert!(keys.right() <= w.bounds().size.width);
        assert!(keys.bottom() < w.bounds().size.height);
        assert!(w.find(id("shortcut-reference-row", 12)).visible());

        w.press("left", c);
        assert!(w.try_find("shortcut-reference").is_none());
        assert!(w.find("app-menu-keys").visible());
        w.press("right", c);
        assert!(w.find("shortcut-reference").visible());
        w.press("escape", c);
        assert!(w.find("app-menu-keys").visible());
        assert!(w.try_find("shortcut-reference").is_none());
        w.press("escape", c);
        assert!(w.try_find("workbench-panel").is_none());
        w.press(if cfg!(windows) { "ctrl-k" } else { "cmd-k" }, c);
        assert!(shell.read(c).palette().is_some());
        w.press("escape", c);

        w.click("app-menu", c);
        w.scroll(
            "workbench-panel",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-1000.))),
            c,
        );
        w.click("app-menu-keys", c);
        w.click("shortcut-reference-close", c);
        assert!(w.try_find("shortcut-reference").is_none());
        assert!(w.find("app-menu-keys").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn quick_reference_dispatches_the_matrix_from_the_visible_desktop_row(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = open_shell(cx, DESKTOP);
    cx.update_window(window.into(), |_, w, c| {
        w.click("app-menu", c);
        w.click("app-menu-keys", c);
        let matrix_row = if cfg!(windows) { 9 } else { 4 };
        w.click(id("shortcut-reference-row", matrix_row), c);
        assert_eq!(shell.read(c).route(), Route::ProjectMatrix);
        assert!(w.try_find("shortcut-reference").is_none());
        assert!(w.try_find("workbench-panel").is_none());
    })
    .unwrap();
}
