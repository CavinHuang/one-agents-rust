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
    /// The history button in the title bar.
    pub history_icon: Hsla,
    /// The switch that shows or hides the sidebar.
    pub toggle_icon: Hsla,
    /// The line under the title bar.
    pub title_border: Hsla,
    /// Tint of the selected project and of the lines linking it to its sessions.
    pub project_tint: Hsla,
    /// The checklist capsule above the dock.
    pub capsule: Hsla,
    /// Border of the checklist capsule.
    pub capsule_border: Hsla,
    /// The status strip at the bottom of the sidebar.
    pub dock: Hsla,
    /// The message of a dock where a session waits for the user, and the
    /// two ends of the fill of the key cap beside it.
    pub dock_waiting_text: Hsla,
    pub dock_cap_left: Hsla,
    pub dock_cap_right: Hsla,
    /// Small count badges.
    pub badge: Hsla,
    /// Top of the selected session card's gradient.
    pub session_selected_top: Hsla,
    /// Bottom of the selected session card's gradient.
    pub session_selected_bottom: Hsla,
    /// Border of the selected session card.
    pub session_selected_border: Hsla,
    /// Top of the capsule's fill in the title bar.
    pub pill_top: Hsla,
    /// Bottom of the same fill.
    pub pill_bottom: Hsla,
    /// Top of the capsule's border.
    pub pill_border_top: Hsla,
    /// Bottom of the same border.
    pub pill_border_bottom: Hsla,
    /// Top of the line between the agent and its quota in the capsule.
    pub pill_split_top: Hsla,
    /// Bottom of the same line.
    pub pill_split_bottom: Hsla,
    /// The line along the top inside the capsule, brightest in the middle:
    /// its cool reach and the shorter warm one over it.
    pub pill_sheen_cool: Hsla,
    pub pill_sheen_warm: Hsla,
    /// The part of the quota ring that is not used yet.
    pub ring_track: Hsla,
    /// The time left until the quota resets, beside the ring.
    pub quota_reset: Hsla,
    /// The `CPU` and `MEM` labels in the title bar.
    pub stat_label: Hsla,
    /// The processor's load, and the line over its history.
    pub stat_cpu: Hsla,
    /// The area under the processor's history.
    pub spark_fill: Hsla,
    /// The dot between the two figures and the line before the history button.
    pub stat_dot: Hsla,
    pub stat_divider: Hsla,
    /// The project's name in brackets at the left of the title bar.
    pub project_tag: Hsla,
    /// The project that holds the focused session: the bottom of its header's gradient.
    pub project_selected: Hsla,
    /// The top of the selected project's header gradient.
    pub project_selected_top: Hsla,
    /// The body of the selected project, around its session cards.
    pub project_group: Hsla,
    /// Border of the selected project.
    pub project_selected_border: Hsla,
    /// The top of the selected project's files row.
    pub project_files_top: Hsla,
    /// The bottom of the same gradient.
    pub project_files_bottom: Hsla,
    /// The line between a project's header and its files row.
    pub card_divider: Hsla,
    /// The line under the selected project's files row.
    pub files_row_border: Hsla,
    /// The frame of an agent's tile.
    pub agent_tile_border: Hsla,
    /// The button that marks a project as the current one: its frame, fill,
    /// the ring inside it and the dot in the ring.
    pub target_border: Hsla,
    pub target_fill: Hsla,
    pub target_ring: Hsla,
    pub target_dot: Hsla,
    /// A key cap: its frame, fill and text.
    pub kbd_border: Hsla,
    pub kbd_fill: Hsla,
    pub kbd_text: Hsla,
    /// The small icon at the end of a project's header.
    pub unfold_icon: Hsla,
    /// A destination tile in the compact rail: its fill and frame.
    pub rail_tile: Hsla,
    pub rail_tile_border: Hsla,
    /// The handle that marks the focused session's row on the divider.
    pub session_tab: Hsla,
    /// The button that starts a session: its frame and fill.
    pub new_session_border: Hsla,
    pub new_session_fill: Hsla,
    /// The upper band of the identity block.
    pub identity_top: Hsla,
    /// The lower band of the identity block, above the sidebar's own color.
    pub identity_band: Hsla,
    /// The glow behind the product's name, drawn over `identity_top` at low alpha.
    pub identity_glow: Hsla,
    /// The arc drawn under the product's slogan.
    pub identity_arc: Hsla,
    /// The short lines on both sides of the slogan.
    pub identity_dash: Hsla,
    /// The product's name.
    pub identity_name: Hsla,
    /// The command palette: its fill, its frame and the line along the top,
    /// which is brightest over the middle.
    pub palette_fill: Hsla,
    pub palette_border: Hsla,
    pub palette_sheen: Hsla,
    /// The key drawn in the palette's field.
    pub palette_accent: Hsla,
    /// The highlighted row: its fill and its frame.
    pub palette_bar_fill: Hsla,
    pub palette_bar_border: Hsla,
    /// A command's name, and what it does beside it, on any row and on the
    /// highlighted one.
    pub palette_title: Hsla,
    /// The muted text of the palette: what a command does beside its name,
    /// the names of the groups, what the field says before anything is
    /// typed in it and the hints under the list.
    pub palette_muted: Hsla,
    pub palette_bar_muted: Hsla,
    /// The count of commands a query leaves: its frame and its figure.
    pub palette_badge_border: Hsla,
    pub palette_badge_text: Hsla,
    /// A key cap in the palette: its frame, its fill and the key in it.
    pub palette_cap_border: Hsla,
    pub palette_cap_fill: Hsla,
    pub palette_cap_text: Hsla,
    /// The dots between the hints under the palette's list.
    pub palette_dot: Hsla,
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
