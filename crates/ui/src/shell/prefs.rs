//! What the user chose in the settings. Until the choices are kept on disk,
//! they last as long as the shell does.
use rust_i18n::{locale, t};

use super::backdrop::{Backdrop, Preset};

/// The theme chosen until the user picks another: the first of them.
pub const DEFAULT_THEME: usize = 0;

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
}

impl Locale {
    /// Every language, in the order the settings list them.
    pub const ALL: [Locale; 2] = [Locale::ZhCn, Locale::En];

    /// What rust-i18n calls the language.
    pub fn code(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::En => "en",
        }
    }

    /// The language's name, written in the language itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::ZhCn => "简体中文",
            Self::En => "English",
        }
    }

    /// The language's id in the interface.
    pub fn key(self) -> &'static str {
        match self {
            Self::ZhCn => "settings-locale-zh-cn",
            Self::En => "settings-locale-en",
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
    /// The dark theme, by its place among them.
    pub theme: usize,
    pub scene: Preset,
    /// Whether the scene holds still.
    pub still: bool,
    /// The terminal's font size, in points.
    pub font_size: u8,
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
}

impl Prefs {
    /// Put the appearance back to what it was: the theme, the scene and its
    /// still frame, the size of the terminal's font and of the interface.
    /// Nothing else moves.
    pub fn reset_appearance(&mut self) {
        let defaults = Self::default();
        self.theme = defaults.theme;
        self.scene = defaults.scene;
        self.still = defaults.still;
        self.font_size = defaults.font_size;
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
            scene: backdrop.preset(),
            still: backdrop.eco(),
            font_size: 18,
            scale: Scale::Standard,
            restore_workspace: true,
            copy_on_select: true,
            edge_strips: EdgeStrips::Waiting,
            enhanced_shell: true,
            proxy: Proxy::System,
            proxy_for_shell: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_is_always_in_a_language_it_knows() {
        let codes: Vec<_> = Locale::ALL.iter().map(|locale| locale.code()).collect();
        assert_eq!(codes, ["zh-CN", "en"]);
        assert!(Locale::ALL.contains(&Locale::current()));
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
