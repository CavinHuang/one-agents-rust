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

/// The key that opens the settings, as a key cap writes it.
pub const SETTINGS_KEY: &str = "\u{2318},";
pub const DASHBOARD_KEY: &str = "\u{2318}⇧D";
pub const OVERVIEW_KEY: &str = "\u{2318}⇧M";
pub const SIDEBAR_KEY: &str = "\u{2318}B";
pub const SHELL_KEY: &str = "\u{2318}N";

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
}
