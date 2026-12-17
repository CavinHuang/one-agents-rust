//! The shell's shortcuts: which key runs what, and how each is written in the
//! interface. They work while the shell, or anything in it, has the focus.
use gpui_kit::{App, KeyBinding};

pub use super::dock::NEXT_WAITING_KEY;

/// The shortcuts run from anything inside the shell.
pub const CONTEXT: &str = "AppShell";
/// The context of the settings dialog, which stands outside the shell's and
/// takes the keys while it is open.
pub const SETTINGS_CONTEXT: &str = "Settings";

gpui_kit::actions!(
    shortcuts,
    [
        Rename,
        TogglePalette,
        ToggleSettings,
        NextWaiting,
        ToggleSidebar,
        OpenDashboard,
        OpenOverview,
        StartShell,
        Files,
        NewWindow,
        History,
        Quit,
        Close,
        Restore,
        Find,
        Previous,
        Next,
        Back,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        SaveEdit,
        CycleMode,
        CopyOrInterrupt,
        TerminalPaste,
    ]
);

/// Keep menu, palette and inline hints on the same platform mapping.
pub const fn key(mac: &'static str, win: &'static str) -> &'static str {
    if cfg!(windows) { win } else { mac }
}
pub const SETTINGS_KEY: &str = key("⌘,", "Ctrl+,");
pub const DASHBOARD_KEY: &str = key("⌘⇧D", "Ctrl+Shift+U");
pub const OVERVIEW_KEY: &str = key("⌘⇧M", "Ctrl+Shift+M");
pub const SIDEBAR_KEY: &str = key("⌘B", "Ctrl+B");
pub const SHELL_KEY: &str = key("⌘N", "Ctrl+N");
pub const FILES_KEY: &str = key("⌘O", "Ctrl+Shift+O");
pub const HISTORY_KEY: &str = key("⌘D", "Ctrl+Shift+H");
pub const WINDOW_KEY: &str = key("⌘T", "Ctrl+Shift+N");
pub const RESTORE_KEY: &str = key("⇧⌘T", "Ctrl+Shift+T");
pub const FIND_KEY: &str = key("⌘F", "Ctrl+F");
pub const PREVIOUS_KEY: &str = key("⌘[", "Ctrl+[");
pub const ZOOM_IN_KEY: &str = key("⌘+", "Ctrl++");
pub const ZOOM_OUT_KEY: &str = key("⌘−", "Ctrl+−");
pub const ZOOM_RESET_KEY: &str = key("⌘0", "Ctrl+0");

/// Bind the shortcuts. Call once, after the component library's own bindings.
pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([
        KeyBinding::new("ctrl-c", CopyOrInterrupt, Some("TerminalPreview")),
        KeyBinding::new("ctrl-v", TerminalPaste, Some("TerminalPreview")),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-shift-=", ZoomIn, context),
        KeyBinding::new("shift-tab", CycleMode, context),
        KeyBinding::new("cmd-s", SaveEdit, context),
        KeyBinding::new("cmd-=", ZoomIn, context),
        KeyBinding::new("cmd-+", ZoomIn, context),
        KeyBinding::new("cmd--", ZoomOut, context),
        KeyBinding::new("cmd-0", ZoomReset, context),
        KeyBinding::new("cmd-o", Files, context),
        KeyBinding::new("cmd-t", NewWindow, context),
        KeyBinding::new("cmd-w", Close, context),
        KeyBinding::new("cmd-shift-t", Restore, context),
        KeyBinding::new("cmd-f", Find, context),
        KeyBinding::new("cmd-[", Previous, context),
        KeyBinding::new("cmd-up", Back, context),
        KeyBinding::new("cmd-down", Next, context),
        KeyBinding::new("cmd-shift-m", OpenOverview, context),
        KeyBinding::new("cmd-k", TogglePalette, context),
        // The key opens the settings from the shell and closes them from inside.
        KeyBinding::new("cmd-,", ToggleSettings, context),
        KeyBinding::new("cmd-,", ToggleSettings, Some(SETTINGS_CONTEXT)),
        KeyBinding::new("cmd-.", NextWaiting, context),
        KeyBinding::new("cmd-b", ToggleSidebar, context),
        KeyBinding::new("cmd-shift-d", OpenDashboard, context),
        KeyBinding::new("cmd-d", History, context),
        KeyBinding::new("cmd-n", StartShell, context),
    ]);
    // Use real Ctrl chords on Windows. In particular the dashboard and history
    // are *not* direct translations of the macOS shortcuts.
    #[cfg(windows)]
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-r", Rename, context),
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("ctrl-shift-=", ZoomIn, context),
        KeyBinding::new("ctrl-s", SaveEdit, context),
        KeyBinding::new("ctrl-=", ZoomIn, context),
        KeyBinding::new("ctrl-+", ZoomIn, context),
        KeyBinding::new("ctrl--", ZoomOut, context),
        KeyBinding::new("ctrl-0", ZoomReset, context),
        KeyBinding::new("ctrl-shift-o", Files, context),
        KeyBinding::new("ctrl-shift-n", NewWindow, context),
        KeyBinding::new("ctrl-w", Close, context),
        KeyBinding::new("ctrl-shift-t", Restore, context),
        KeyBinding::new("ctrl-f", Find, context),
        KeyBinding::new("ctrl-[", Previous, context),
        KeyBinding::new("ctrl-up", Back, context),
        KeyBinding::new("ctrl-down", Next, context),
        KeyBinding::new("ctrl-shift-m", OpenOverview, context),
        KeyBinding::new("ctrl-k", TogglePalette, context),
        KeyBinding::new("ctrl-,", ToggleSettings, context),
        KeyBinding::new("ctrl-,", ToggleSettings, Some(SETTINGS_CONTEXT)),
        KeyBinding::new("ctrl-.", NextWaiting, context),
        KeyBinding::new("ctrl-b", ToggleSidebar, context),
        KeyBinding::new("ctrl-shift-u", OpenDashboard, context),
        KeyBinding::new("ctrl-shift-h", History, context),
        KeyBinding::new("ctrl-n", StartShell, context),
    ]);
}
