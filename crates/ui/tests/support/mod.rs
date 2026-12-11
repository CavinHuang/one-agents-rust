#![allow(dead_code)]
//! Mounts the shell in a headless window the way the binary does.
use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, Pixels, Size, TestAppContext, WindowHandle, px, size};
use std::sync::{Mutex, MutexGuard};

use onerust_ui::{placeholder::Snapshot, shell::AppShell, theme};

/// The window the reference screenshots were taken in.
pub const DESKTOP: Size<Pixels> = size(px(1826.), px(1009.));
/// The smallest window the application allows.
pub const MINIMUM: Size<Pixels> = size(px(960.), px(600.));

/// The interface language is one process-wide setting, so tests that read
/// labels or switch it take turns instead of interfering.
static LANGUAGE: Mutex<()> = Mutex::new(());

/// Hold this for as long as a test reads labels or switches the language.
pub fn lock_language() -> MutexGuard<'static, ()> {
    LANGUAGE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Initialize the library and the theme exactly as the application does.
pub fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::init(cx);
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
