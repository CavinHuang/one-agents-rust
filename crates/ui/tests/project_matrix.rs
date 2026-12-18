mod support;

use gpui_kit::{
    AppContext as _, ClipboardItem, ElementId, Image, ImageFormat, TestAppContext,
    test::TestWindowExt as _,
};
use onerust_ui::{placeholder::Snapshot, shell::Route};
use std::sync::Arc;

fn id(name: &str, n: usize) -> ElementId {
    ElementId::NamedInteger(name.into(), n as u64)
}

fn matrix_key() -> &'static str {
    if cfg!(windows) {
        "ctrl-shift-m"
    } else {
        "cmd-shift-m"
    }
}

fn matrix_cycle(previous: bool) -> &'static str {
    match (cfg!(windows), previous) {
        (true, true) => "ctrl-shift-pageup",
        (true, false) => "ctrl-shift-pagedown",
        (false, true) => "shift-f6",
        (false, false) => "f6",
    }
}

fn data_with_sessions(count: usize) -> Snapshot {
    let mut data = Snapshot::sample();
    let base = data.projects[0].sessions[0].clone();
    data.projects[0].sessions = (0..count)
        .map(|i| {
            let mut session = base.clone();
            session.title = Some(format!("Sample cell {}", i + 1));
            session.prompts = vec![format!("Fixture history {}", i + 1)];
            session.draft = String::new();
            session
        })
        .collect();
    let mut other = data.projects[0].clone();
    other.name = "Unrelated project fixture".into();
    other.path.push_str("-other-matrix-fixture");
    other.sessions = vec![base];
    data.projects.push(other);
    data
}

#[gpui_kit::test]
fn the_matrix_is_project_scoped_and_keeps_the_existing_global_overview(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (win, shell) = support::open_shell_with(cx, support::DESKTOP, data_with_sessions(4));
    cx.update_window(win.into(), |_, w, c| {
        let data = shell.read(c).data();
        let ids = data.projects[0]
            .sessions
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>();
        let external = data.projects[1].sessions[0].id;
        w.press(matrix_key(), c);
        assert_eq!(shell.read(c).route(), Route::ProjectMatrix);
        let bounds = ids
            .iter()
            .map(|n| w.find(id("project-matrix-cell", *n)).bounds())
            .collect::<Vec<_>>();
        assert!(bounds[1].left() > bounds[0].right());
        assert!(bounds[2].top() > bounds[0].bottom());
        assert!(w.try_find(id("project-matrix-cell", external)).is_none());
        assert!(w.find("project-matrix-active").visible());
        w.click(id("project-matrix-focus", ids[2]), c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[2]);
        assert_eq!(shell.read(c).route(), Route::ProjectMatrix);
        w.press("escape", c);
        assert_eq!(shell.read(c).route(), Route::ProjectMatrix);
        w.press(matrix_key(), c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[2]);

        w.click("nav-mission-control", c);
        assert_eq!(shell.read(c).route(), Route::MissionControl);
        assert!(w.try_find(id("matrix-session", 10000)).is_some());
        w.press(matrix_key(), c);
        w.click(id("project-matrix-focus", ids[1]), c);
        w.click(id("project-matrix-open", ids[1]), c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[1]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn narrow_matrix_keeps_four_panes_on_one_screen_and_pages_remaining_samples(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let (win, shell) = support::open_shell_with(cx, support::MINIMUM, data_with_sessions(6));
    cx.update_window(win.into(), |_, w, c| {
        let data = shell.read(c).data();
        let ids = data.projects[0]
            .sessions
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>();
        w.press(matrix_key(), c);
        let a = w.find(id("project-matrix-cell", ids[0])).bounds();
        let b = w.find(id("project-matrix-cell", ids[1])).bounds();
        assert_eq!(a.top(), b.top());
        assert!(a.right() < b.left());
        let d = w.find(id("project-matrix-cell", ids[3])).bounds();
        assert!(d.top() > a.bottom());
        assert!(w.find(id("project-matrix-cell", ids[3])).visible());
        assert!(w.try_find(id("project-matrix-cell", ids[4])).is_none());
        #[cfg(windows)]
        {
            w.press("ctrl-4", c);
            assert_eq!(shell.read(c).data().focused.1, 3);
            w.press("ctrl-1", c);
            assert_eq!(shell.read(c).data().focused.1, 0);
        }

        w.press(matrix_cycle(true), c);
        #[cfg(windows)]
        {
            // Slots are visible-pane indices. Empty slots never jump into
            // another page or steal the editor's draft.
            w.press("ctrl-4", c);
            assert_eq!(shell.read(c).data().focused.1, 5);
            w.press("ctrl-1", c);
            assert_eq!(shell.read(c).data().focused.1, 4);
            w.press("ctrl-2", c);
        }
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[5]);
        assert!(w.find(id("project-matrix-cell", ids[5])).visible());
        assert!(w.try_find(id("project-matrix-cell", ids[0])).is_none());
        w.click("project-matrix-previous", c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[0]);
        w.click("project-matrix-next", c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[4]);
        w.press(matrix_cycle(false), c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[5]);
        w.press(matrix_cycle(false), c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[0]);
        w.press(matrix_key(), c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
    })
    .unwrap();
}

#[gpui_kit::test]
fn matrix_cell_focus_and_paste_keep_drafts_and_attachments_local_to_the_session_and_window(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let sample = data_with_sessions(2);
    let (win, shell) = support::open_shell_with(cx, support::DESKTOP, sample.clone());
    let (other_window, other) = support::open_shell_with(cx, support::DESKTOP, sample);
    let image = Arc::new(Image::from_bytes(ImageFormat::Svg,
        b"<svg xmlns='http://www.w3.org/2000/svg' width='6' height='6'><rect width='6' height='6'/></svg>".to_vec()));
    cx.update_window(win.into(), |_, w, c| {
        w.press(matrix_key(), c);
        w.click("terminal-entry", c);
        w.input("unsent first", c);
    })
    .unwrap();
    cx.simulate_keystrokes(win.into(), "shift-enter");
    cx.update_window(win.into(), |_, w, c| {
        w.input("line two", c);
        c.write_to_clipboard(ClipboardItem::new_image(&image));
    })
    .unwrap();
    cx.simulate_keystrokes(win.into(), "ctrl-v");
    cx.update_window(win.into(), |_, w, c| {
        let ids = shell.read(c).data().projects[0]
            .sessions
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>();
        w.render_frame(c);
        assert!(w.find(id("image-preview", 0)).visible());
        w.click(id("project-matrix-activate", ids[1]), c);
        w.click("terminal-entry", c);
        w.input("unsent second", c);
    })
    .unwrap();
    cx.update_window(win.into(), |_, w, c| {
        let data = shell.read(c).data();
        assert_eq!(data.projects[0].sessions[0].draft, "unsent first\nline two");
        assert_eq!(data.projects[0].sessions[0].attachments.pending.len(), 1);
        assert_eq!(data.projects[0].sessions[1].draft, "unsent second");
        assert!(data.projects[0].sessions[1].attachments.pending.is_empty());
        assert_eq!(data.projects[0].sessions[1].prompts.len(), 1);
        assert_eq!(other.read(c).route(), Route::Workspace);
        assert!(
            other
                .read(c)
                .data()
                .focused_session()
                .unwrap()
                .draft
                .is_empty()
        );

        w.press(matrix_cycle(true), c);
        assert_eq!(shell.read(c).data().focused.1, 0);
        assert!(w.find(id("image-preview", 0)).visible());
        w.press(matrix_key(), c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "unsent first\nline two"
        );
    })
    .unwrap();
    cx.update_window(other_window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find("project-matrix").is_none());
        assert!(w.find("terminal-entry").visible());
        assert!(
            other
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
}

#[gpui_kit::test]
fn matrix_handles_project_without_sessions_and_no_project_without_creating_any(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    for no_project in [false, true] {
        let mut sample = data_with_sessions(0);
        if no_project {
            sample.projects.clear();
        }
        let (win, shell) = support::open_shell_with(cx, support::MINIMUM, sample);
        cx.update_window(win.into(), |_, w, c| {
            w.press(matrix_key(), c);
            assert_eq!(shell.read(c).route(), Route::ProjectMatrix);
            assert!(w.find("project-matrix-empty").visible());
            assert!(w.try_find("project-matrix-open").is_none());
            w.press(matrix_cycle(false), c);
            assert!(shell.read(c).data().focused_session().is_none());
            w.press(matrix_key(), c);
            assert_eq!(shell.read(c).route(), Route::Workspace);
            assert!(shell.read(c).data().focused_session().is_none());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_single_cell_and_window_shortcut_return_to_the_same_session(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (win, shell) = support::open_shell_with(cx, support::DESKTOP, data_with_sessions(1));
    cx.update_window(win.into(), |_, w, c| {
        let active = shell.read(c).data().focused_session().unwrap().id;
        w.press(matrix_key(), c);
        assert!(w.find(id("project-matrix-cell", active)).visible());
        w.press(matrix_cycle(false), c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, active);
        w.press("cmd-w", c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, active);
    })
    .unwrap();
}

#[gpui_kit::test]
fn reference_matrix_switches_two_pane_orientation_through_sidebar_and_remembers_it(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let (win, shell) = support::open_shell_with(cx, support::DESKTOP, data_with_sessions(2));
    cx.update_window(win.into(), |_, w, c| {
        let ids = shell.read(c).data().projects[0]
            .sessions
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>();
        w.click("sidebar-project-matrix", c);
        assert_eq!(shell.read(c).route(), Route::ProjectMatrix);
        let a = w.find(id("project-matrix-cell", ids[0])).bounds();
        let b = w.find(id("project-matrix-cell", ids[1])).bounds();
        assert_eq!(a.top(), b.top());
        assert!(a.right() < b.left());
        w.click(id("project-matrix-layout", 4), c);
        let a = w.find(id("project-matrix-cell", ids[0])).bounds();
        let b = w.find(id("project-matrix-cell", ids[1])).bounds();
        assert_eq!(a.left(), b.left());
        assert!(a.bottom() < b.top());
        w.click(id("project-matrix-open", ids[1]), c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[1]);
        w.press(matrix_key(), c);
        assert_eq!(w.find(id("project-matrix-cell", ids[1])).bounds(), b);
    })
    .unwrap();
}

#[gpui_kit::test]
fn removing_fourth_pane_reflows_to_three_without_closing_its_session(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (win, shell) = support::open_shell_with(cx, support::DESKTOP, data_with_sessions(4));
    cx.update_window(win.into(), |_, w, c| {
        let ids = shell.read(c).data().projects[0]
            .sessions
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>();
        w.press(matrix_key(), c);
        w.click(id("project-matrix-focus", ids[3]), c);
        w.click(id("project-matrix-remove", ids[3]), c);
        assert_eq!(shell.read(c).data().projects[0].sessions.len(), 4);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[2]);
        assert!(w.try_find(id("project-matrix-cell", ids[3])).is_none());
        let a = w.find(id("project-matrix-cell", ids[0])).bounds();
        let b = w.find(id("project-matrix-cell", ids[1])).bounds();
        let d = w.find(id("project-matrix-cell", ids[2])).bounds();
        assert!(a.right() < b.left());
        assert_eq!(b.left(), d.left());
        assert!(b.bottom() < d.top());
        assert!(a.size.height > d.size.height);
        w.press(matrix_cycle(false), c);
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, ids[0]);
        w.click("project-matrix-return", c);
        assert_eq!(shell.read(c).route(), Route::Workspace);
        w.press(matrix_key(), c);
        assert!(w.try_find(id("project-matrix-cell", ids[3])).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn shell_matrix_has_a_shell_badge_and_grows_beyond_the_two_pane_stack(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let mut sample = data_with_sessions(2);
    let shell_tool = sample
        .agents
        .iter()
        .find(|agent| agent.name == "Shell")
        .unwrap()
        .clone();
    for fixture in &mut sample.projects[0].sessions {
        fixture.agent = shell_tool.clone();
        fixture.prompts.clear();
    }
    sample.projects[0].sessions[0].draft = "unsent sample".into();
    let (win, shell) = support::open_shell_with(cx, support::DESKTOP, sample);
    cx.update_window(win.into(), |_, w, c| {
        w.press(matrix_key(), c);
        assert!(w.find("shell-badge").visible());
        assert!(w.try_find("title-session-group").is_none());
        let input_height = w.find("terminal-entry").bounds().size.height;
        assert!(input_height < gpui_kit::px(35.));
        let second = shell.read(c).data().projects[0].sessions[1].id;
        let other_prompt = id("project-matrix-shell-prompt", second);
        let other_height = w.find(other_prompt.clone()).bounds().size.height;
        let prefs = shell.read(c).prefs().font_size;
        w.click("project-matrix-font-smaller", c);
        assert!(w.find("terminal-entry").bounds().size.height < input_height);
        assert!(w.find(other_prompt.clone()).bounds().size.height < other_height);
        w.click("project-matrix-font-reset", c);
        assert_eq!(w.find("terminal-entry").bounds().size.height, input_height);
        assert_eq!(
            w.find(other_prompt.clone()).bounds().size.height,
            other_height
        );
        w.click("project-matrix-font-larger", c);
        assert!(w.find("terminal-entry").bounds().size.height > input_height);
        assert!(w.find(other_prompt).bounds().size.height > other_height);
        w.click(id("project-matrix-focus", second), c);
        assert!(w.find("terminal-entry").bounds().size.height > input_height);
        assert_eq!(shell.read(c).prefs().font_size, prefs);
        assert!(
            shell.read(c).data().projects[0]
                .sessions
                .iter()
                .all(|session| session.font_size.is_none())
        );
        w.click("project-matrix-font-reset", c);
        assert_eq!(w.find("terminal-entry").bounds().size.height, input_height);
        let first = shell.read(c).data().projects[0].sessions[0].id;
        w.click(id("project-matrix-focus", first), c);
        w.click(id("project-matrix-layout", 4), c);
        w.press(matrix_key(), c);
        assert_eq!(
            shell.read(c).data().focused_session().unwrap().draft,
            "unsent sample"
        );
        let new = if cfg!(windows) { "ctrl-n" } else { "cmd-n" };
        w.press(new, c);
        w.press(new, c);
        let ids = shell.read(c).data().projects[0]
            .sessions
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>();
        assert_eq!(ids.len(), 4);
        w.press(matrix_key(), c);
        let a = w.find(id("project-matrix-cell", ids[0])).bounds();
        let b = w.find(id("project-matrix-cell", ids[1])).bounds();
        assert_eq!(a.top(), b.top());
        assert!(a.right() < b.left());
    })
    .unwrap();
}

#[gpui_kit::test]
fn shell_context_opens_matrix_reuses_its_slot_and_restores_a_removed_session(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let mut sample = data_with_sessions(2);
    sample.projects.truncate(1);
    let tool = sample
        .agents
        .iter()
        .find(|a| a.name == "Shell")
        .unwrap()
        .clone();
    for item in &mut sample.projects[0].sessions {
        item.agent = tool.clone();
        item.prompts.clear();
    }
    sample.projects[0].sessions[0].draft = "keep this draft".into();
    let (win, shell) = support::open_shell_with(cx, support::DESKTOP, sample);
    let (first, second) = cx
        .update_window(win.into(), |_, _, c| {
            let sessions = &shell.read(c).data().projects[0].sessions;
            (sessions[0].id, sessions[1].id)
        })
        .unwrap();
    let choose_slot = |cx: &mut TestAppContext, row: usize| {
        cx.update_window(win.into(), |_, w, c| {
            w.right_click(id("session-card", row), c);
            w.click(id("menu-entry", 1), c);
        })
        .unwrap();
    };

    choose_slot(cx, 1);
    let (first_slot, second_slot) = cx
        .update_window(win.into(), |_, w, c| {
            assert_eq!(shell.read(c).route(), Route::ProjectMatrix);
            assert_eq!(shell.read(c).data().focused_session().unwrap().id, second);
            (
                w.find(id("project-matrix-cell", first)).bounds(),
                w.find(id("project-matrix-cell", second)).bounds(),
            )
        })
        .unwrap();

    choose_slot(cx, 0);
    cx.update_window(win.into(), |_, w, c| {
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, first);
        assert_eq!(
            w.find(id("project-matrix-cell", first)).bounds(),
            first_slot
        );
        assert_eq!(
            w.find(id("project-matrix-cell", second)).bounds(),
            second_slot
        );

        w.click(id("project-matrix-remove", second), c);
        assert!(w.try_find(id("project-matrix-cell", second)).is_none());
        assert!(w.find("project-matrix-empty-slot").visible());
        assert_eq!(w.find("project-matrix-empty-slot").bounds(), second_slot);
    })
    .unwrap();

    choose_slot(cx, 1);
    cx.update_window(win.into(), |_, w, c| {
        assert!(w.try_find("project-matrix-empty-slot").is_none());
        assert_eq!(
            w.find(id("project-matrix-cell", second)).bounds(),
            second_slot
        );
        assert_eq!(shell.read(c).data().projects[0].sessions.len(), 2);
        assert_eq!(
            shell.read(c).data().projects[0].sessions[0].draft,
            "keep this draft"
        );
        assert_eq!(shell.read(c).data().focused_session().unwrap().id, second);
    })
    .unwrap();
}
