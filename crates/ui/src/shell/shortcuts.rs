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
        PromptSearch,
        MarkUnread,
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
pub const DASHBOARD_KEY: &str = key("⌘⇧D", "Ctrl+Shift+D");
pub const OVERVIEW_KEY: &str = key("⌘⇧M", "Ctrl+Shift+M");
pub const MATRIX_SLOTS: &str = "Ctrl+1…4";
pub const MATRIX_CYCLE: &str = "Ctrl+Shift+PgUp / PgDn";
pub const SIDEBAR_KEY: &str = key("⌘B", "Ctrl+B");
pub const SHELL_KEY: &str = key("⌘N", "Ctrl+N");
pub const FILES_KEY: &str = key("⌘O", "Ctrl+Shift+O");
pub const HISTORY_KEY: &str = key("⌘D", "Ctrl+Shift+H");
pub const PROMPT_SEARCH_KEY: &str = "Ctrl+Shift+F";
pub const UNREAD_KEY: &str = "Ctrl+Shift+U";
pub const WINDOW_KEY: &str = key("⌘T", "Ctrl+Shift+N");
pub const RESTORE_KEY: &str = key("⇧⌘T", "Ctrl+Shift+T");
pub const FIND_KEY: &str = key("⌘F", "Ctrl+F");
pub const PREVIOUS_KEY: &str = key("⌘[", "Ctrl+[");
pub const NEXT_KEY: &str = key("⌘]", "Ctrl+]");
pub const RENAME_KEY: &str = key("⌘⇧R", "Ctrl+Shift+R");
pub const ZOOM_IN_KEY: &str = key("⌘+", "Ctrl++");
pub const ZOOM_OUT_KEY: &str = key("⌘−", "Ctrl+−");
pub const ZOOM_RESET_KEY: &str = key("⌘0", "Ctrl+0");

/// The Windows submenu groups commands the way the native reference does.
#[derive(Clone, Copy)]
pub(super) enum ReferenceAction {
    Command(super::CommandId),
    Palette,
    Close,
    Quit,
    KeyOnly,
}
pub(super) struct ReferenceRow {
    pub group: usize,
    pub keys: &'static str,
    pub label: &'static str,
    pub action: ReferenceAction,
}

pub(super) fn reference() -> Vec<ReferenceRow> {
    use super::{CommandId as Cmd, palette::PALETTE_KEY, workbench::tr};
    use ReferenceAction::{Close, Command, KeyOnly, Palette, Quit};
    let mut rows = Vec::new();
    let mut add = |group, keys, label, action| {
        rows.push(ReferenceRow {
            group,
            keys,
            label: tr(label),
            action,
        });
    };

    add(0, PALETTE_KEY, "ui.commands", Palette);
    if cfg!(windows) {
        add(
            0,
            PROMPT_SEARCH_KEY,
            "prompt_search.title",
            Command(Cmd::PromptSearch),
        );
    }
    add(0, SETTINGS_KEY, "ui.settings", Command(Cmd::Settings));
    add(
        0,
        NEXT_WAITING_KEY,
        "ui.next_waiting_session",
        Command(Cmd::NextWaiting),
    );
    if cfg!(windows) {
        add(
            0,
            UNREAD_KEY,
            "prompt_search.mark_unread",
            Command(Cmd::MarkUnread),
        );
        add(
            0,
            PREVIOUS_KEY,
            "menu.previous_session",
            Command(Cmd::Previous),
        );
        add(0, "Ctrl+Up", "ui.previous_session", Command(Cmd::Previous));
        add(0, "Ctrl+Down", "ui.next_session", Command(Cmd::Next));
    }
    add(
        1,
        SIDEBAR_KEY,
        "ui.toggle_sidebar",
        Command(Cmd::ToggleSidebar),
    );
    add(
        1,
        OVERVIEW_KEY,
        "matrix.command",
        Command(Cmd::ProjectMatrix),
    );
    if cfg!(windows) {
        add(1, MATRIX_SLOTS, "shortcut_reference.matrix_slots", KeyOnly);
        add(1, MATRIX_CYCLE, "shortcut_reference.matrix_cycle", KeyOnly);
    }
    add(1, DASHBOARD_KEY, "nav.dashboard", Command(Cmd::Dashboard));
    add(1, FILES_KEY, "ui.project_files", Command(Cmd::Files));
    add(1, HISTORY_KEY, "menu.history", Command(Cmd::History));
    add(
        2,
        SHELL_KEY,
        "ui.new_shell",
        Command(Cmd::Agent(crate::placeholder::SHELL)),
    );
    add(2, WINDOW_KEY, "ui.new_window", Command(Cmd::NewWindow));
    add(2, RENAME_KEY, "ui.rename_session", Command(Cmd::Rename));
    add(2, key("⌘W", "Ctrl+W"), "ui.close_session", Close);
    add(2, ZOOM_IN_KEY, "menu.zoom_in", Command(Cmd::Zoom(1)));
    add(2, ZOOM_OUT_KEY, "menu.zoom_out", Command(Cmd::Zoom(-1)));
    add(2, ZOOM_RESET_KEY, "menu.zoom_reset", Command(Cmd::Zoom(0)));
    add(2, FIND_KEY, "menu.find", Command(Cmd::Find));
    add(2, key("⌘Q", "Ctrl+Q"), "ui.quit_onerust", Quit);
    rows
}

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
        KeyBinding::new("ctrl-shift-d", OpenDashboard, context),
        KeyBinding::new("ctrl-shift-u", MarkUnread, context),
        KeyBinding::new("ctrl-shift-h", History, context),
        KeyBinding::new("ctrl-shift-f", PromptSearch, context),
        KeyBinding::new("ctrl-shift-.", NextWaiting, context),
        KeyBinding::new("ctrl-n", StartShell, context),
    ]);
}
