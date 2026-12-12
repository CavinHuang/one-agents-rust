#![allow(dead_code)]
//! Mounts the shell in a headless window the way the binary does.
use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, Pixels, Size, TestAppContext, WindowHandle, px, size};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

use onerust_ui::{placeholder::Snapshot, shell::AppShell, theme};

/// The window the reference screenshots were taken in.
pub const DESKTOP: Size<Pixels> = size(px(1826.), px(1009.));
/// The smallest window the application allows.
pub const MINIMUM: Size<Pixels> = size(px(960.), px(600.));

/// The interface language is one process-wide setting, so tests that read
/// labels or switch it take turns instead of interfering.
static LANGUAGE: AtomicBool = AtomicBool::new(false);
thread_local! {
    static HELD: Cell<usize> = const { Cell::new(0) };
}

/// Held while a test reads labels or switches the language. Drop it when
/// done.
pub struct Language(());

impl Drop for Language {
    fn drop(&mut self) {
        HELD.with(|held| {
            held.set(held.get() - 1);
            if held.get() == 0 {
                LANGUAGE.store(false, Ordering::Release);
            }
        })
    }
}

/// Hold this for as long as a test reads labels or switches the language. The
/// language is one for the whole process: a test that switches it moves what
/// every other test's window shows, and a test that clicks anything in the
/// settings may switch it back. So a test that opens the settings holds this
/// for its whole run, not only around the labels it reads. A test that holds
/// it can take it again, as a helper of its does.
pub fn lock_language() -> Language {
    HELD.with(|held| {
        if held.get() == 0 {
            while LANGUAGE
                .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
            {
                std::thread::yield_now();
            }
        }
        held.set(held.get() + 1);
    });
    Language(())
}

/// Whether the test's thread holds the language.
pub fn language_locked() -> bool {
    HELD.with(|held| held.get() > 0)
}

/// Initialize the library, the theme and the shortcuts exactly as the
/// application does.
pub fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::init(cx);
        onerust_ui::shell::init(cx);
    });
}

/// Open a window of the given size showing a fresh shell.
pub fn open_shell(
    cx: &mut TestAppContext,
    size: Size<Pixels>,
) -> (WindowHandle<Root>, Entity<AppShell>) {
    open_shell_with(cx, size, Snapshot::sample())
}

/// Open a window of the given size showing a shell driven by `data`.
pub fn open_shell_with(
    cx: &mut TestAppContext,
    size: Size<Pixels>,
    data: Snapshot,
) -> (WindowHandle<Root>, Entity<AppShell>) {
    init(cx);
    let mut content = None;
    let window = cx.open_window(size, |window, cx| {
        let view = cx.new(|cx| AppShell::with_data(data, cx));
        content = Some(view.clone());
        Root::new(view, window, cx)
    });
    (window, content.expect("the window ran its builder"))
}

/// A workspace whose names are far longer than the sidebar is wide.
pub fn long_names() -> Snapshot {
    let mut snapshot = Snapshot::sample();
    snapshot.projects[0].name = "项目名称很长很长很长很长很长很长很长很长很长很长".into();
    snapshot.projects[0].sessions[0].title =
        Some("把导出接口补上测试，再重写文档并通知所有人这一项工作已经完成".into());
    snapshot
}

/// A workspace that has no project yet, as on a fresh install.
pub fn empty_workspace() -> Snapshot {
    Snapshot {
        projects: Vec::new(),
        ..Snapshot::sample()
    }
}

/// A project that was just created and has no session yet.
pub fn project_without_sessions() -> Snapshot {
    let mut snapshot = Snapshot::sample();
    snapshot.projects[0].sessions.clear();
    snapshot
}

/// A workspace whose only session waits for the user.
pub fn waiting_workspace() -> Snapshot {
    let mut snapshot = Snapshot::sample();
    snapshot.projects[0].sessions[0].status = onerust_ui::placeholder::SessionStatus::Waiting;
    snapshot
}

/// A workspace where a second agent's session waits for the user too, among
/// sessions of the first agent that do not.
pub fn two_waiting_agents() -> Snapshot {
    let mut snapshot = Snapshot::sample();
    let first = &mut snapshot.projects[0].sessions[0];
    first.status = onerust_ui::placeholder::SessionStatus::Waiting;
    let mut running = first.clone();
    running.status = onerust_ui::placeholder::SessionStatus::Running;
    let mut other = first.clone();
    other.agent.name = "Builder".into();
    let mut idle = first.clone();
    idle.status = onerust_ui::placeholder::SessionStatus::Ready;
    snapshot.projects[0].sessions.extend([running, other, idle]);
    snapshot
}
