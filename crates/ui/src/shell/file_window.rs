//! A separate native Files window for the in-memory workbench.
use super::{widgets::ui, workbench::*, *};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Div, TaskExt as _, WeakEntity, WindowBounds, WindowOptions,
    point, size,
};

pub(super) struct Origin {
    parent: AnyWindowHandle,
    shell: WeakEntity<AppShell>,
    follow: bool,
    _watch: Subscription,
    _parent_closed: Subscription,
}
const WIDTH: f32 = 1180.;
const HEIGHT: f32 = 780.;

fn title() -> &'static str {
    if Locale::current() == Locale::ZhCn {
        "项目文件"
    } else {
        "Project files"
    }
}

/// Route the Files action to its native window while it owns this view.
pub(super) fn raise_for(s: &mut AppShell, path: &str, c: &mut Ctx) -> bool {
    use gpui_kit::base::Root;
    let Some(handle) = s.file_window_child else {
        return false;
    };
    match c.update_window(handle, |view, w, app| {
        let Ok(root) = view.downcast::<Root>() else {
            return false;
        };
        let Ok(child) = root.read(app).view().clone().downcast::<AppShell>() else {
            return false;
        };
        let child = child.read(app);
        let owns_view = child.data.focused_project().is_some_and(|p| p.path == path)
            || (child
                .file_window_owner
                .as_ref()
                .is_some_and(|origin| origin.follow)
                && !files::has_unsaved(child, app));
        if owns_view {
            w.activate_window();
        }
        owns_view
    }) {
        Ok(owns_view) => owns_view,
        Err(_) => {
            s.file_window_child = None;
            false
        }
    }
}

pub(super) fn open(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    if s.file_window_owner.is_some() {
        return;
    }
    if let Some(handle) = s.file_window_child
        && c.update_window(handle, |_, w, _| w.activate_window())
            .is_ok()
    {
        return;
    }
    if files::has_unsaved(s, c) {
        warn_unsaved(s, c);
        return;
    }
    let Some(project) = s.data.focused_project() else {
        return;
    };
    let project_path = project.path.clone();
    let mut project = project.clone();
    project.sessions.clear();
    let prefs = s.prefs;
    let mut data = s.data.clone();
    data.projects = vec![project];
    data.focused = (0, 0);
    let center = w.bounds().center();
    let bounds = Bounds::new(
        point(center.x - px(WIDTH / 2.), center.y - px(HEIGHT / 2.)),
        size(px(WIDTH), px(HEIGHT)),
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(620.), px(440.))),
        ..Default::default()
    };
    let handle = w.window_handle();
    let owner = c.entity().downgrade();
    gpui_kit::open_window(options, c, move |window, app| {
        let child = window.window_handle();
        let parent = owner.upgrade();
        if let Some(view) = &parent {
            view.update(app, |s, c| {
                s.file_window_child = Some(child);
                c.notify();
            });
        }
        let view = app.new(|c: &mut Ctx| {
            let mut s = AppShell::with_data(data, c);
            s.route = Route::Files;
            s.prefs = prefs;
            if let Some(parent) = parent {
                let source = parent.read(c);
                if source
                    .data
                    .focused_project()
                    .is_some_and(|p| p.path == project_path)
                {
                    let resume_source = source.route == Route::Files && source.ui.files.editing;
                    files::copy_view(source, &mut s);
                    if resume_source {
                        files::start_markdown_edit(&mut s, window, c);
                    }
                    parent.update(c, |source, c| {
                        if source.route == Route::Files {
                            source.navigate(Route::Workspace, c);
                        }
                    });
                }
                let watch = c.observe(&parent, |s, source, c| {
                    if s.file_window_owner.as_ref().is_some_and(|o| o.follow) {
                        follow(s, source.read(c).data.focused_project().cloned(), c);
                    }
                    // The selected destination can change without a project change.
                    c.notify();
                });
                let detached = c.entity().downgrade();
                let parent_closed = c.on_window_closed(move |app, id| {
                    if id == handle.window_id()
                        && let Some(detached) = detached.upgrade()
                    {
                        detached.update(app, |_, c| c.notify());
                    }
                });
                s.file_window_owner = Some(Origin {
                    parent: handle,
                    shell: owner,
                    follow: true,
                    _watch: watch,
                    _parent_closed: parent_closed,
                });
            }
            s
        });
        let file = view.downgrade();
        window.on_window_should_close(app, move |_, app| {
            if let Some(file) = file.upgrade()
                && files::has_unsaved(file.read(app), app)
            {
                file.update(app, warn_unsaved);
                false
            } else {
                true
            }
        });
        if let Some(project) = view.read(app).data.focused_project() {
            window.set_window_title(&format!("{} — {}", project.name, title()));
        }
        view
    })
    .detach_and_log_err(c);
}

pub(super) fn can_reference(s: &AppShell, c: &App) -> bool {
    let Some(origin) = &s.file_window_owner else {
        return false;
    };
    let Some(path) = s.data.focused_project().map(|p| p.path.as_str()) else {
        return false;
    };
    c.windows().contains(&origin.parent)
        && origin
            .shell
            .upgrade()
            .is_some_and(|owner| matching_target(owner.read(c), path))
}

pub(super) fn append_reference(s: &AppShell, value: &str, c: &mut Ctx) -> bool {
    let Some(origin) = &s.file_window_owner else {
        return false;
    };
    let Some(path) = s.data.focused_project().map(|p| p.path.as_str()) else {
        return false;
    };
    let Some(owner) = origin.shell.upgrade() else {
        return false;
    };
    // Recheck inside the actual main window in case it closed or changed
    // projects after the detached toolbar was drawn.
    c.update_window(origin.parent, |_, _, c| {
        owner.update(c, |main, c| {
            matching_target(main, path) && files::append_reference(main, value, c)
        })
    })
    .unwrap_or(false)
}

fn matching_target(main: &AppShell, path: &str) -> bool {
    main.data.focused_project().is_some_and(|p| p.path == path)
        && main.data.focused_session().is_some()
}

fn follow(s: &mut AppShell, project: Option<placeholder::Project>, c: &mut Ctx) {
    let Some(mut project) = project else {
        return;
    };
    if s.data
        .focused_project()
        .is_some_and(|p| p.path == project.path)
        || files::has_unsaved(s, c)
    {
        return;
    }
    project.sessions.clear();
    s.data.projects = vec![project];
    s.data.focused = (0, 0);
    s.ui.files = Default::default();
    c.notify();
}

fn warn_unsaved(s: &mut AppShell, c: &mut Ctx) {
    s.notice(
        if Locale::current() == Locale::ZhCn {
            "请先保存或丢弃未保存的文件草稿。"
        } else {
            "Save or discard the unsaved file draft first."
        },
        c,
    );
}

fn return_to_main(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    if files::has_unsaved(s, c) {
        warn_unsaved(s, c);
        return;
    }
    if let Some(origin) = &s.file_window_owner {
        let handle = origin.parent;
        let owner = origin.shell.clone();
        let path = s.data.focused_project().map(|p| p.path.clone());
        let _ = c.update_window(handle, |_, parent_window, c| {
            if let Some(owner) = owner.upgrade() {
                owner.update(c, |parent, c| {
                    parent.file_window_child = None;
                    if let Some(slot) = parent
                        .data
                        .projects
                        .iter()
                        .position(|p| Some(&p.path) == path.as_ref())
                        && !files::has_unsaved(parent, c)
                    {
                        parent.files(slot, c);
                        files::copy_view(s, parent);
                        if s.ui.files.editing {
                            files::start_markdown_edit(parent, parent_window, c);
                        }
                    }
                    c.notify();
                });
            }
            parent_window.activate_window();
        });
    }
    w.remove_window();
}

pub(super) fn render(s: &mut AppShell, w: &mut Window, c: &mut Ctx) -> Div {
    s.sync_language(w, c);
    w.set_rem_size(px(13. * s.prefs.scale.factor()));
    if w.focused(c).is_none() {
        s.focus.focus(w, c);
    }
    let colors = shell_colors(c);
    let background = c.theme().background;
    let zh = Locale::current() == Locale::ZhCn;
    let linked = s.file_window_owner.as_ref().is_some_and(|o| o.follow);
    let route = files::render(s, w, c);
    let head = row()
        .h(ui(38.))
        .flex_shrink_0()
        .gap(ui(7.))
        .px(ui(10.))
        .border_b_1()
        .border_color(colors.menu_rule)
        .when_some(s.data.focused_project(), |el, project| {
            el.child(
                row()
                    .min_w_0()
                    .gap(ui(6.))
                    .child(
                        widgets::label(
                            &project.name,
                            13.,
                            gpui_kit::FontWeight::SEMIBOLD,
                            colors.menu_text,
                        )
                        .truncate(),
                    )
                    .child(widgets::mono(&project.path, 11., colors.menu_icon, c).truncate()),
            )
        })
        .child(spacer())
        .child(surface_button(
            "file-window-follow",
            match (zh, linked) {
                (true, true) => "跟随主窗",
                (true, false) => "已锁定",
                (false, true) => "Follow main window",
                (false, false) => "Locked",
            },
            linked,
            c,
            |s, _, c| {
                let Some(origin) = s.file_window_owner.as_mut() else {
                    return;
                };
                origin.follow = !origin.follow;
                if origin.follow {
                    let project = origin
                        .shell
                        .upgrade()
                        .and_then(|v| v.read(c).data.focused_project().cloned());
                    follow(s, project, c);
                }
                c.notify();
            },
        ))
        .child(surface_button(
            "file-window-return",
            if zh {
                "收回主窗"
            } else {
                "Return to main window"
            },
            false,
            c,
            return_to_main,
        ));
    let frame = col()
        .id("file-window")
        .test_support()
        .key_context(shortcuts::CONTEXT)
        .track_focus(&s.focus)
        .size_full()
        .relative()
        .bg(background)
        .on_action(c.listener(|s, _: &shortcuts::SaveEdit, w, c| files::save(s, w, c)))
        .on_action(c.listener(|s, _: &shortcuts::Find, w, c| files::find(s, w, c)))
        .on_action(c.listener(|s, _: &shortcuts::Close, w, c| {
            if s.ui.panel.is_some() {
                s.cancel_panel(w, c);
            } else {
                return_to_main(s, w, c);
            }
        }))
        .on_key_down(c.listener(|s, event: &gpui_kit::KeyDownEvent, w, c| {
            if event.keystroke.key == "escape" && s.ui.panel.is_some() {
                s.cancel_panel(w, c);
            }
        }))
        .child(head)
        .child(div().flex_1().min_h_0().child(route));
    div()
        .relative()
        .size_full()
        .child(frame)
        .children(panels::render(s, w, c))
}
