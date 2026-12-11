//! OneRust's theme: the component library's theme plus the shell's own colors.
use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{App, Global, Hsla};
use serde::Deserialize;

/// The theme file, compiled into the binary.
pub const DARK_THEME: &str = include_str!("../themes/onerust-dark.json");

/// Name of the dark theme inside [`DARK_THEME`].
pub const DARK_THEME_NAME: &str = "OneRust Dark";

/// Colors the shell paints that the component library has no token for.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct ShellColors {
    /// Status lamp of a session waiting for input.
    pub lamp_ready: Hsla,
    /// Status lamp of a session working on a request.
    pub lamp_running: Hsla,
    /// Status lamp of a session waiting for the user to confirm something.
    pub lamp_waiting: Hsla,
    /// Status lamp of a session that was stopped or failed.
    pub lamp_stopped: Hsla,
    /// Text that ranks below a heading, such as a session's title.
    pub secondary_text: Hsla,
    /// The memory figure in the title bar.
    pub memory: Hsla,
    /// Tint of the selected project and of the lines linking it to its sessions.
    pub project_tint: Hsla,
    /// The checklist capsule above the dock.
    pub capsule: Hsla,
    /// Border of the checklist capsule.
    pub capsule_border: Hsla,
    /// The status strip at the bottom of the sidebar.
    pub dock: Hsla,
    /// Small count badges.
    pub badge: Hsla,
    /// Top of the selected session card's gradient.
    pub session_selected_top: Hsla,
    /// Bottom of the selected session card's gradient.
    pub session_selected_bottom: Hsla,
    /// Border of the selected session card.
    pub session_selected_border: Hsla,
    /// Top of the agent pill's gradient in the title bar.
    pub agent_pill_top: Hsla,
    /// Bottom of the agent pill's gradient in the title bar.
    pub agent_pill_bottom: Hsla,
    /// Top of the quota pill's gradient in the title bar.
    pub quota_pill_top: Hsla,
    /// Bottom of the quota pill's gradient in the title bar.
    pub quota_pill_bottom: Hsla,
    /// Border of the agent and quota capsule in the title bar.
    pub pill_border: Hsla,
    /// The project that holds the focused session.
    pub project_selected: Hsla,
    /// Border of the selected project.
    pub project_selected_border: Hsla,
    /// The files row of the selected project.
    pub project_files: Hsla,
    /// The line between a project's header and its files row.
    pub card_divider: Hsla,
}

struct Palette(&'static ShellColors);

impl Global for Palette {}

/// The shell's colors. Call [`init`] first.
pub fn shell_colors(cx: &App) -> &'static ShellColors {
    cx.global::<Palette>().0
}

/// Load the dark theme, make it the active one and publish the shell colors.
pub fn init(cx: &mut App) {
    ThemeRegistry::global_mut(cx)
        .load_themes_from_str(DARK_THEME)
        .expect("themes/onerust-dark.json is a valid theme set");
    let dark = ThemeRegistry::global(cx)
        .themes()
        .get(DARK_THEME_NAME)
        .expect("the theme set contains the dark theme")
        .clone();
    Theme::global_mut(cx).dark_theme = dark;
    Theme::change(ThemeMode::Dark, None, cx);
    let file: serde_json::Value =
        serde_json::from_str(DARK_THEME).expect("themes/onerust-dark.json is a valid theme file");
    let shell = serde_json::from_value(file["shell"].clone())
        .expect("themes/onerust-dark.json has shell colors");
    cx.set_global(Palette(Box::leak(Box::new(shell))));
}
