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
    ]
);

/// The key that opens the settings, as a key cap writes it.
pub const SETTINGS_KEY: &str = "\u{2318},";
pub const DASHBOARD_KEY: &str = "\u{2318}D";
pub const OVERVIEW_KEY: &str = "\u{2318}M";
pub const SIDEBAR_KEY: &str = "\u{2318}B";
pub const SHELL_KEY: &str = "\u{2318}N";

/// Bind the shortcuts. Call once, after the component library's own bindings.
pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("cmd-k", TogglePalette, context),
        // The key opens the settings from the shell and closes them from inside.
        KeyBinding::new("cmd-,", ToggleSettings, context),
        KeyBinding::new("cmd-,", ToggleSettings, Some(SETTINGS_CONTEXT)),
        KeyBinding::new("cmd-.", NextWaiting, context),
        KeyBinding::new("cmd-b", ToggleSidebar, context),
        KeyBinding::new("cmd-d", OpenDashboard, context),
        KeyBinding::new("cmd-m", OpenOverview, context),
        KeyBinding::new("cmd-n", StartShell, context),
    ]);
}
