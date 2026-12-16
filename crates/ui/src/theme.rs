//! OneRust's theme: the component library's theme plus the shell's own colors.
use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{App, Global, Hsla};
use serde::Deserialize;

use crate::shell::backdrop::Preset;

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
    /// A context menu: what it is drawn on, its frame and the rule between
    /// two of its groups; what it says and its icons; the icon of the one
    /// entry that stands in the color of what it does.
    pub menu_fill: Hsla,
    pub menu_border: Hsla,
    pub menu_rule: Hsla,
    pub menu_text: Hsla,
    pub menu_icon: Hsla,
    pub menu_accent: Hsla,
    /// The line of a menu under the pointer: its fill, its frame, the lines
    /// along its top and its bottom inside the frame, and what it says.
    pub menu_hover_fill: Hsla,
    pub menu_hover_border: Hsla,
    pub menu_hover_edge: Hsla,
    pub menu_hover_under: Hsla,
    pub menu_hover_text: Hsla,
    /// The shadow a menu throws on what is under it.
    pub menu_shadow: Hsla,
    /// The card with an agent's quota: its frame; what it is painted on,
    /// and what it darkens to toward its footer; the footer with the way to
    /// the dashboard,
    /// the line above the footer and the rule under the agent's name; and
    /// the shadow it throws.
    pub quota_border: Hsla,
    pub quota_fill: Hsla,
    pub quota_fill_bottom: Hsla,
    pub quota_footer: Hsla,
    pub quota_footer_line: Hsla,
    /// The footer is sunk into the card: the shadow along its top and along
    /// its bottom.
    pub quota_footer_shadow: Hsla,
    /// The rule under the agent's name, over the middle of the card.
    pub quota_rule: Hsla,
    pub quota_shadow: Hsla,
    /// What the card says: the agent's name; how long it has been running;
    /// the window's name and when it resets; how much is left, the word
    /// before it and the sign after it.
    pub quota_name: Hsla,
    pub quota_muted: Hsla,
    pub quota_detail: Hsla,
    pub quota_window: Hsla,
    pub quota_figure: Hsla,
    pub quota_label: Hsla,
    pub quota_percent: Hsla,
    /// How ready the agent is, as a lamp and a word: with plenty left, with
    /// little enough to mind, with nearly none, and with nothing known.
    pub quota_plenty: Hsla,
    pub quota_tight: Hsla,
    pub quota_low: Hsla,
    pub quota_unknown: Hsla,
    /// The bar of the window: what is left of the quota, from the color it
    /// starts in to the color it ends in; the rest of the bar; and the dot
    /// that marks how far the window has got.
    pub quota_bar_from: Hsla,
    pub quota_bar_to: Hsla,
    pub quota_track: Hsla,
    pub quota_marker: Hsla,
    /// The way to the dashboard, and the same under the pointer.
    pub quota_link: Hsla,
    pub quota_link_hover: Hsla,
}

/// The colors of one tone, as a badge or a banner wears it.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
pub struct Tone {
    /// What it is painted on: clear for an outline.
    pub fill: Hsla,
    pub border: Hsla,
    pub text: Hsla,
}

/// Colors of the settings dialog and its controls.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct SettingsColors {
    /// The column of tabs on the left, and the cards of the sections.
    pub fill: Hsla,
    /// The band above the sections, with the name of the tab.
    pub header: Hsla,
    /// Behind the sections.
    pub body: Hsla,
    /// The frame of the dialog: its line at the sides and at both ends of the
    /// top, the upper and the lower strip of the line along the top over the
    /// middle of the dialog, and the shadow under the rule below the band.
    pub frame: Hsla,
    pub under: Hsla,
    pub sheen: Hsla,
    pub shadow: Hsla,
    /// The column's right edge, and the rule under the band and the rules
    /// between a section's rows.
    pub divider: Hsla,
    pub rule: Hsla,
    /// The line along the right of the pane the sections are in, and the
    /// start of it.
    pub rail: Hsla,
    pub rail_head: Hsla,
    /// The frame of a card, and of a tile of a scene on it.
    pub card: Hsla,
    pub tile: Hsla,
    /// The frame of a chip, a segment or a step that is not the one chosen,
    /// and of the one chosen among the segments of a row.
    pub choice_border: Hsla,
    pub segment_border: Hsla,
    /// A title or a label, in white; a name under a picture, in a light gray;
    /// what a chip that is not chosen says; a description or a note.
    pub text: Hsla,
    pub label: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    /// A switch that is on, the main button and the icon before a title; and
    /// what is written on it, beside it and on the button.
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub on_accent: Hsla,
    /// The tab, chip or segment that is chosen.
    pub selected_fill: Hsla,
    pub selected_border: Hsla,
    /// A button: what it is painted on, its frame and its label.
    pub button_fill: Hsla,
    pub button_border: Hsla,
    pub button_text: Hsla,
    /// A button that stands out a little: what it is painted on and its frame.
    pub outline_fill: Hsla,
    pub outline_border: Hsla,
    /// The less and the more of a stepper, and what is drawn on them.
    pub step_fill: Hsla,
    pub step_text: Hsla,
    /// A field to type in or choose from.
    pub field_fill: Hsla,
    pub field_border: Hsla,
    /// A switch that is off: its track, its frame, and in both states the
    /// knob with the ring that sets it off from the track.
    pub track: Hsla,
    pub track_border: Hsla,
    pub knob: Hsla,
    pub knob_ring: Hsla,
    /// Badges and banners by what they say.
    pub ok: Tone,
    pub info: Tone,
    pub neutral: Tone,
    pub missing: Tone,
    /// The banner in an agent's row for a folder that waits to be taken
    /// over, and the button in it.
    pub banner: Tone,
    pub banner_button: Tone,
    /// A card of a theme, and the little picture of the theme on it.
    pub theme_card: Hsla,
    pub preview: Hsla,
    /// The card at the bottom of the column: a fill that runs from its left
    /// edge to its right one, with its frame and the version written on it.
    pub about_from: Hsla,
    pub about_to: Hsla,
    pub about_border: Hsla,
    pub about_text: Hsla,
    /// The cards of the scenes in the Appearance tab.
    pub scenes: SceneTints,
}

/// The colors of the cards of the scenes: the fill from the left edge of the
/// card to its right, and the icon on it.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct SceneTints {
    pub rainy: [Hsla; 3],
    pub fireflies: [Hsla; 3],
    pub starfall: [Hsla; 3],
    pub bokeh: [Hsla; 3],
}

impl SceneTints {
    /// The colors of the card of `preset`: the fill from the left edge of
    /// the card to its right, and the icon on it.
    pub fn get(self, preset: Preset, plain: Hsla) -> [Hsla; 3] {
        match preset {
            Preset::Off => [plain; 3],
            Preset::Rainy => self.rainy,
            Preset::Fireflies => self.fireflies,
            Preset::Starfall => self.starfall,
            Preset::Bokeh => self.bokeh,
        }
    }
}

/// One immutable set per theme. Canvas paint callbacks may outlive the render
/// pass, so the seven palettes are shared across windows and test contexts.
struct Palette(usize);
impl Global for Palette {}
type Colors = (ShellColors, SettingsColors);
fn variants() -> &'static [Colors; 7] {
    use crate::shell::prefs::{DEFAULT_THEME, THEMES};
    static COLORS: std::sync::OnceLock<[Colors; 7]> = std::sync::OnceLock::new();
    COLORS.get_or_init(|| {
        let file: serde_json::Value = serde_json::from_str(DARK_THEME).expect("invalid theme");
        let shell: ShellColors =
            serde_json::from_value(file["shell"].clone()).expect("shell colors");
        let studio: SettingsColors =
            serde_json::from_value(file["settings"].clone()).expect("settings colors");
        std::array::from_fn(|index| {
            let (mut s, mut t) = (shell, studio);
            if index == DEFAULT_THEME {
                return (s, t);
            }
            let (_, base, tint) = THEMES[index];
            let bg = Hsla::from(gpui_kit::rgb(base));
            let accent = Hsla::from(gpui_kit::rgb(tint));
            let shade = |delta: f32| Hsla {
                l: (bg.l + delta).clamp(0., 1.),
                ..bg
            };
            let wash = |alpha: f32| bg.blend(accent.opacity(alpha));
            s.dock = shade(-0.02);
            s.capsule = shade(0.01);
            s.session_selected_top = wash(0.26);
            s.session_selected_bottom = wash(0.12);
            s.session_selected_border = wash(0.55);
            s.target_fill = wash(0.12);
            s.target_border = wash(0.3);
            s.new_session_fill = wash(0.24);
            s.new_session_border = wash(0.55);
            s.project_group = shade(0.015);
            s.project_selected = wash(0.12);
            s.project_selected_top = wash(0.17);
            s.palette_fill = shade(-0.024);
            s.palette_accent = accent;
            s.palette_bar_fill = wash(0.19);
            s.palette_bar_border = wash(0.47);
            s.palette_sheen = accent;
            s.menu_fill = shade(-0.01);
            s.menu_hover_fill = wash(0.22);
            s.menu_hover_border = wash(0.24);
            s.quota_fill = shade(-0.025);
            s.quota_fill_bottom = shade(-0.04);
            t.fill = shade(-0.01);
            t.header = shade(-0.025);
            t.body = shade(-0.03);
            t.accent = accent;
            t.accent_text = accent;
            t.sheen = accent;
            t.card = shade(0.08);
            t.selected_fill = wash(0.19);
            t.selected_border = wash(0.57);
            t.segment_border = wash(0.47);
            t.field_fill = shade(0.03);
            t.button_fill = wash(0.12);
            t.step_fill = wash(0.22);
            (s, t)
        })
    })
}
pub(crate) fn select(index: usize, cx: &mut App) {
    cx.set_global(Palette(index))
}
pub fn shell_colors(cx: &App) -> &'static ShellColors {
    &variants()[cx.global::<Palette>().0].0
}
pub fn settings_colors(cx: &App) -> &'static SettingsColors {
    &variants()[cx.global::<Palette>().0].1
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
    select(crate::shell::prefs::DEFAULT_THEME, cx);
}
