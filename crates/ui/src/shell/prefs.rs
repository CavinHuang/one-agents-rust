//! What the user chose in the settings. Until the choices are kept on disk,
//! they last as long as the shell does.
use rust_i18n::{locale, t};

use super::backdrop::{Backdrop, Preset};

/// The default theme matches the reference workspace.
pub const DEFAULT_THEME: usize = 2;
#[cfg(not(target_os = "windows"))]
pub const FONTS: [&str; 4] = ["Menlo", "Monaco", "SF Mono", "Courier New"];
#[cfg(target_os = "windows")]
pub const FONTS: [&str; 4] = ["Consolas", "Cascadia Mono", "Cascadia Code", "Courier New"];

pub const DARK_PREVIEW_THEME: usize = 0;
pub const FIRST_LIGHT: usize = 7;
pub const PAPER_THEME: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeModeChoice {
    System,
    Light,
    Dark,
}
pub const THEMES: [(&str, u32, u32); 15] = [
    ("Catppuccin Mocha", 0x1e1e2e, 0xcba6f7),
    ("Tokyo Night", 0x1a1b26, 0x7aa2f7),
    ("Dracula", 0x282a36, 0xc9a7f8),
    ("Nord", 0x2e3440, 0x88c0d0),
    ("Gruvbox Dark", 0x282828, 0xfabd2f),
    ("Rosé Pine", 0x191724, 0xebbcba),
    ("Kanagawa Wave", 0x1f1f28, 0x7e9cd8),
    ("Pure", 0xf8f9fb, 0x2759aa),
    ("Catppuccin Latte", 0xeff1f5, 0x394aba),
    ("Solarized Light", 0xfdf6e3, 0x876600),
    ("Silver", 0xeceef0, 0x4d5667),
    ("Porcelain", 0xf1f7fa, 0x245e97),
    ("Lavender", 0xf5f0fa, 0x684498),
    ("Mint", 0xe9f6ef, 0x217457),
    ("Paper", 0xf7f3ea, 0x954321),
];
pub fn apply_theme(index: usize, cx: &mut gpui_kit::App) {
    use gpui_kit::component::{Theme, ThemeMode};
    let (_, surface, accent) = THEMES[index];
    let light = index >= FIRST_LIGHT;
    if Theme::global(cx).is_dark() == light {
        Theme::change(
            if light {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            },
            None,
            cx,
        );
    }
    crate::theme::select(index, cx);
    gpui_kit::component::Theme::update(cx, |t| {
        t.background = gpui_kit::rgb(surface).into();
        t.sidebar = gpui_kit::rgb(if index == DEFAULT_THEME {
            0x252732
        } else {
            surface - 0x040404
        })
        .into();
        t.accent = gpui_kit::rgb(accent).into();
        if light {
            let brand = gpui_kit::Hsla::from(gpui_kit::rgb(accent));
            t.primary = brand;
            t.primary_foreground = gpui_kit::white();
            t.accent_foreground = gpui_kit::white();
            t.title_bar = t.background;
        }
    });
    cx.refresh_windows();
}

/// Whether the strips at the window's right edge are shown, and for which
/// sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeStrips {
    /// Every session has one, in the color of its state.
    All,
    /// Only the sessions that wait for the user.
    Waiting,
    None,
}

impl EdgeStrips {
    /// Every mode, in the order the settings list them.
    pub const ALL: [Self; 3] = [Self::All, Self::Waiting, Self::None];

    /// What the settings call the mode.
    pub fn name(self) -> String {
        match self {
            Self::All => t!("settings.strips.all"),
            Self::Waiting => t!("settings.strips.waiting"),
            Self::None => t!("settings.strips.off"),
        }
        .to_string()
    }
}

/// Where agents, installers and terminals take their proxy from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proxy {
    /// Whatever the system uses.
    System,
    /// An address of the user's own.
    Custom,
    /// A direct connection.
    Off,
}

impl Proxy {
    /// Validate the preview field without making a connection.
    pub(super) fn valid(self, address: &str) -> bool {
        self != Self::Custom
            || ["http://", "https://", "socks5://"]
                .into_iter()
                .any(|scheme| {
                    address.trim().strip_prefix(scheme).is_some_and(|host| {
                        !host.is_empty()
                            && !host.starts_with('/')
                            && !host.contains(char::is_whitespace)
                    })
                })
    }
    /// Every mode, in the order the settings list them.
    pub const ALL: [Self; 3] = [Self::System, Self::Custom, Self::Off];

    /// What the settings call the mode.
    pub fn name(self) -> String {
        match self {
            Self::System => t!("settings.proxy_mode.system"),
            Self::Custom => t!("settings.proxy_mode.custom"),
            Self::Off => t!("settings.proxy_mode.off"),
        }
        .to_string()
    }
}

/// How large the interface is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    Compact,
    Standard,
    Roomy,
    ExtraLarge,
}

impl Scale {
    pub fn factor(self) -> f32 {
        [0.9, 1., 1.1, 1.2][self as usize]
    }
    /// Every step, in the order the settings list them.
    pub const ALL: [Self; 4] = [Self::Compact, Self::Standard, Self::Roomy, Self::ExtraLarge];

    /// What the settings call the step.
    pub fn name(self) -> String {
        match self {
            Self::Compact => t!("settings.scale.compact"),
            Self::Standard => t!("settings.scale.standard"),
            Self::Roomy => t!("settings.scale.roomy"),
            Self::ExtraLarge => t!("settings.scale.extra_large"),
        }
        .to_string()
    }
}

/// A language the interface speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    ZhCn,
    En,
    ZhTw,
    Ja,
    Ko,
    Es,
}

impl Locale {
    /// Every language, in the order the settings list them.
    pub const ALL: [Locale; 6] = [
        Self::ZhCn,
        Self::En,
        Self::ZhTw,
        Self::Ja,
        Self::Ko,
        Self::Es,
    ];

    /// What rust-i18n calls the language.
    pub fn code(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::En => "en",
            Self::ZhTw => "zh-TW",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Es => "es",
        }
    }

    /// The language's name, written in the language itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::ZhCn => "简体中文",
            Self::En => "English",
            Self::ZhTw => "繁體中文",
            Self::Ja => "日本語",
            Self::Ko => "한국어",
            Self::Es => "Español",
        }
    }

    /// The language's id in the interface.
    pub fn key(self) -> &'static str {
        match self {
            Self::ZhCn => "settings-locale-zh-cn",
            Self::En => "settings-locale-en",
            Self::ZhTw => "settings-locale-zh-tw",
            Self::Ja => "settings-locale-ja",
            Self::Ko => "settings-locale-ko",
            Self::Es => "settings-locale-es",
        }
    }

    /// The language the interface has now.
    pub fn current() -> Self {
        Self::ALL
            .iter()
            .copied()
            .find(|candidate| candidate.code() == &*locale())
            .unwrap_or(Self::En)
    }
}

/// The choices the settings stand for. The shell keeps them and applies the
/// ones that have an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefs {
    pub locale: Locale,
    /// The effective palette, by its place in the theme table.
    pub theme: usize,
    pub theme_mode: ThemeModeChoice,
    /// The last palette picked for dark and light, respectively.
    pub remembered_themes: [usize; 2],
    pub scene: Preset,
    /// Whether the scene holds still.
    pub still: bool,
    /// The terminal's font size, in points.
    pub font_size: u8,
    pub font: usize,
    pub scale: Scale,
    /// Whether the projects and sessions that were open come back at launch.
    pub restore_workspace: bool,
    /// Whether text dragged out in the terminal goes to the clipboard at once.
    pub copy_on_select: bool,
    pub edge_strips: EdgeStrips,
    /// Whether new shell sessions get the enhancements.
    pub enhanced_shell: bool,
    pub proxy: Proxy,
    /// Whether plain shell sessions get the proxy too.
    pub proxy_for_shell: bool,
    pub preview: super::settings::Preview,
}

impl Prefs {
    /// Switch families, keeping the selected palette when it already belongs
    /// to the requested family. System uses the current window appearance.
    pub fn select_theme_mode(&mut self, mode: ThemeModeChoice, system_light: bool) {
        self.theme_mode = mode;
        let light = match mode {
            ThemeModeChoice::System => system_light,
            ThemeModeChoice::Light => true,
            ThemeModeChoice::Dark => false,
        };
        let current_light = self.theme >= FIRST_LIGHT;
        self.remembered_themes[usize::from(current_light)] = self.theme;
        if light != current_light {
            self.theme = self.remembered_themes[usize::from(light)];
        }
    }

    /// Put the appearance back to what it was: the theme, the scene and its
    /// still frame, the size of the terminal's font and of the interface.
    /// Nothing else moves.
    pub fn reset_appearance(&mut self) {
        let defaults = Self::default();
        self.theme = defaults.theme;
        self.theme_mode = defaults.theme_mode;
        self.remembered_themes = defaults.remembered_themes;
        self.preview = super::settings::Preview {
            external_images: self.preview.external_images,
            wechat: self.preview.wechat,
            ip: self.preview.ip,
            ..Default::default()
        };
        self.scene = defaults.scene;
        self.still = defaults.still;
        self.font_size = defaults.font_size;
        self.font = defaults.font;
        self.scale = defaults.scale;
    }
}

impl Default for Prefs {
    fn default() -> Self {
        // The scene is whatever the backdrop starts with, so that the two agree.
        let backdrop = Backdrop::default();
        Self {
            locale: Locale::current(),
            theme: DEFAULT_THEME,
            theme_mode: ThemeModeChoice::Dark,
            remembered_themes: [DARK_PREVIEW_THEME, PAPER_THEME],
            scene: backdrop.preset(),
            still: backdrop.eco(),
            font_size: 18,
            font: 0,
            scale: Scale::Standard,
            restore_workspace: true,
            copy_on_select: true,
            edge_strips: EdgeStrips::Waiting,
            enhanced_shell: true,
            proxy: Proxy::System,
            proxy_for_shell: false,
            preview: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_is_always_in_a_language_it_knows() {
        let codes: Vec<_> = Locale::ALL.iter().map(|locale| locale.code()).collect();
        assert_eq!(codes, ["zh-CN", "en", "zh-TW", "ja", "ko", "es"]);
        assert!(Locale::ALL.contains(&Locale::current()));
    }

    #[test]
    fn system_appearance_uses_the_selected_family_and_remembers_each_palette() {
        let mut prefs = Prefs {
            theme: 1,
            ..Default::default()
        };
        prefs.select_theme_mode(ThemeModeChoice::System, true);
        assert_eq!(prefs.theme, PAPER_THEME);
        prefs.theme = FIRST_LIGHT + 3;
        prefs.select_theme_mode(ThemeModeChoice::Dark, true);
        assert_eq!(prefs.theme, 1);
        prefs.select_theme_mode(ThemeModeChoice::Light, false);
        assert_eq!(prefs.theme, FIRST_LIGHT + 3);
    }

    #[test]
    fn resetting_the_appearance_leaves_the_rest_alone() {
        let defaults = Prefs::default();
        let mut prefs = Prefs {
            theme: 4,
            scene: Preset::Bokeh,
            still: true,
            font_size: 22,
            scale: Scale::ExtraLarge,
            restore_workspace: false,
            copy_on_select: false,
            edge_strips: EdgeStrips::None,
            proxy: Proxy::Off,
            ..defaults
        };
        prefs.reset_appearance();
        assert_eq!(
            (
                prefs.theme,
                prefs.scene,
                prefs.still,
                prefs.font_size,
                prefs.scale
            ),
            (
                defaults.theme,
                defaults.scene,
                defaults.still,
                defaults.font_size,
                defaults.scale
            )
        );
        assert!(!prefs.restore_workspace);
        assert!(!prefs.copy_on_select);
        assert_eq!(prefs.edge_strips, EdgeStrips::None);
        assert_eq!(prefs.proxy, Proxy::Off);
    }
}
