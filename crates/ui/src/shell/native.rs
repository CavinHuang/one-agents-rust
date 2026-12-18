//! macOS menus dispatch the same actions as the keyboard and command palette.
use super::{
    AppShell, CommandId, Preset,
    prefs::{Locale, Scale, THEMES},
    shortcuts::*,
    workbench::tr,
};
use gpui_kit::{App, Context, Menu, MenuItem as Item, Window};

#[derive(Clone, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace=onerust,no_json)]
pub(super) struct Invoke(pub CommandId);

fn command(text: impl Into<String>, id: CommandId) -> Item {
    Item::action(text.into(), Invoke(id))
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct MenuState {
    theme: usize,
    scale: Scale,
    scene: Preset,
    still: bool,
    locale: Locale,
    installed: [bool; crate::placeholder::TOOL_SLOTS],
}

pub(super) const DEFAULT_TOOLS: [bool; crate::placeholder::TOOL_SLOTS] = [
    true, true, true, false, false, false, false, false, false, true,
];
pub(super) const DEFAULT_SYNCED: [bool; crate::placeholder::TOOL_SLOTS] = [
    true, false, true, false, false, false, false, false, false, true,
];

/// macOS asks for the application menu before a background window has focus.
/// Install it once with startup preferences, then track the active window.
pub(super) fn install_initial_menus(cx: &App) {
    let prefs = super::Prefs::default();
    cx.set_menus(
        MenuState {
            theme: prefs.theme,
            scale: prefs.scale,
            scene: prefs.scene,
            still: prefs.still,
            locale: prefs.locale,
            installed: DEFAULT_TOOLS,
        }
        .menus(),
    );
}

impl MenuState {
    pub(super) fn of(shell: &AppShell) -> Self {
        Self {
            theme: shell.prefs.theme,
            scale: shell.prefs.scale,
            scene: shell.backdrop.preset(),
            still: shell.backdrop.eco(),
            locale: Locale::current(),
            installed: shell.ui.installed,
        }
    }
    fn menus(&self) -> Vec<Menu> {
        let application = Menu::new("OneRust").items([
            command(tr("ui.about_onerust"), CommandId::About),
            command(tr("ui.check_for_updates_action"), CommandId::CheckUpdate),
            Item::separator(),
            Item::action(tr("menu.settings_dialog"), ToggleSettings),
            Item::action(tr("menu.quick_commands"), TogglePalette),
            Item::action(tr("ui.new_window"), NewWindow),
            command(tr("ui.show_setup_guide"), CommandId::Guide),
            command(tr("menu.open_data"), CommandId::DataDir),
            Item::separator(),
            Item::action(tr("ui.quit_onerust"), Quit),
        ]);
        let mut backgrounds = Menu::new(format!("{} · {}", tr("ui.backdrop"), self.scene.title()))
            .items(
                [
                    Preset::Rainy,
                    Preset::Fireflies,
                    Preset::Starfall,
                    Preset::Bokeh,
                    Preset::Off,
                ]
                .map(|p| command(p.title(), CommandId::Scene(p)).checked(self.scene == p)),
            );
        backgrounds.items.extend([
            Item::separator(),
            command(tr("ui.freeze_0_fps"), CommandId::Still(!self.still)).checked(self.still),
        ]);
        let scale = Menu::new(format!(
            "{} · {:.0}%",
            tr("ui.interface_scale"),
            self.scale.factor() * 100.
        ))
        .items(Scale::ALL.map(|value| {
            command(value.name(), CommandId::Scale(value)).checked(value == self.scale)
        }));
        let mut appearance =
            Menu::new(tr("ui.appearance")).items(THEMES.iter().enumerate().map(
                |(i, (name, _, _))| command(*name, CommandId::Theme(i)).checked(i == self.theme),
            ));
        appearance.items.extend([
            Item::separator(),
            Item::submenu(backgrounds),
            Item::submenu(scale),
            Item::separator(),
            Item::action(tr("ui.font_and_appearance"), ToggleSettings),
        ]);
        let mut agents = Menu::new("Agents").items(
            crate::placeholder::agents()
                .into_iter()
                .take(crate::placeholder::SHELL)
                .enumerate()
                .map(|(i, agent)| {
                    if self.installed[i] {
                        command(agent.name, CommandId::Agent(i))
                    } else {
                        command(
                            format!("{} · {}", agent.name, tr("ui.install")),
                            CommandId::Install(i),
                        )
                    }
                }),
        );
        agents.items.extend([
            Item::separator(),
            command(tr("ui.add_agent_account_action"), CommandId::AddAccount),
            command(tr("ui.rescan_connections"), CommandId::Rescan),
            command(tr("ui.accounts_and_connections"), CommandId::Agents),
        ]);
        let language = Menu::new(tr("ui.language")).items(
            Locale::ALL
                .map(|l| command(l.name(), CommandId::Language(l)).checked(l == self.locale)),
        );
        let shortcuts = Menu::new(tr("ui.shortcuts")).items([
            Item::action(tr("ui.quick_commands"), TogglePalette),
            Item::action(tr("menu.settings"), ToggleSettings),
            Item::action(tr("ui.next_waiting_session"), NextWaiting),
            Item::action(tr("ui.previous_focus"), Previous),
            Item::action(tr("palette.previous_session"), Back),
            Item::action(tr("ui.next_session"), Next),
            Item::separator(),
            Item::action(tr("ui.toggle_sidebar"), ToggleSidebar),
            Item::action(tr("matrix.command"), OpenOverview),
            Item::action(tr("menu.usage"), OpenDashboard),
            Item::action(tr("ui.files_and_changes"), Files),
            Item::action(tr("ui.prompt_history"), History),
            Item::separator(),
            Item::action(tr("ui.new_terminal"), StartShell),
            Item::action(tr("ui.new_window"), NewWindow),
            Item::action(tr("ui.close_session"), Close),
            Item::action(tr("ui.zoom_in"), ZoomIn),
            Item::action(tr("ui.zoom_out"), ZoomOut),
            Item::action(tr("menu.zoom_reset"), ZoomReset),
            Item::action(tr("menu.find"), Find),
            Item::separator(),
            Item::action(tr("ui.quit_onerust"), Quit),
        ]);
        vec![application, appearance, agents, language, shortcuts]
    }
}
impl AppShell {
    pub(super) fn sync_menus(&mut self, w: &Window, c: &App) {
        if !w.is_window_active() {
            self.native_menu = None;
            return;
        }
        self.publish_menus(c);
    }
    fn publish_menus(&mut self, c: &App) {
        let state = MenuState::of(self);
        if self.native_menu.as_ref() != Some(&state) {
            c.set_menus(state.menus());
            self.native_menu = Some(state);
        }
    }
    pub(super) fn invoke(&mut self, invoke: &Invoke, w: &mut Window, c: &mut Context<Self>) {
        self.close_palette(w, c);
        self.close_menu(c);
        self.close_quota(c);
        // Preferences apply in place. In particular, do not discard an
        // account form or a partially filled project name on a language change.
        let mut prefs = self.prefs;
        prefs.scene = self.backdrop.preset();
        prefs.still = self.backdrop.eco();
        prefs.locale = Locale::current();
        match invoke.0 {
            CommandId::About => return super::about::open(w, c),
            CommandId::Language(locale) => prefs.locale = locale,
            CommandId::Theme(index) => prefs.theme = index,
            CommandId::Scene(preset) => prefs.scene = preset,
            CommandId::Still(still) => prefs.still = still,
            CommandId::Scale(scale) => prefs.scale = scale,
            id => {
                self.close_settings(w, c);
                self.dismiss(w, c);
                self.run(id, w, c);
                w.refresh();
                c.notify();
                return;
            }
        }
        self.apply(prefs, c);
        if let Some(settings) = self.settings() {
            settings.update(c, |s, c| s.sync_preferences(prefs, c));
        }
        self.sync_language(w, c);
        self.publish_menus(c);
        w.refresh();
        c.notify();
        // A native menu action can arrive while macOS has suspended the
        // window's display link. Publish updated input handlers and the
        // accessibility tree before the next keystroke, after releasing
        // the shell's mutable borrow. GPUI presents the frame when visible.
        w.defer(c, |w, c| w.draw(c).clear(c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mac_menus_reflect_current_preferences() {
        let state = MenuState {
            theme: 3,
            scale: Scale::Roomy,
            scene: Preset::Bokeh,
            still: true,
            locale: Locale::En,
            installed: DEFAULT_TOOLS,
        };
        let menus = state.menus();
        assert_eq!(menus.len(), 5);
        assert_eq!(menus[0].name.as_ref(), "OneRust");
        assert_eq!(
            menus[1].items.iter().filter(|el| el.is_checked()).count(),
            1
        );
        assert!(menus[1].items[3].is_checked());
        assert!(menus[3].items[1].is_checked());
        assert_eq!(menus[4].items.len(), 22);
        assert_eq!(menus[2].items.len(), crate::placeholder::SHELL + 4);
        let Item::Submenu(scene) = &menus[1].items[THEMES.len() + 1] else {
            panic!("missing scene menu")
        };
        assert_eq!(scene.items.len(), 7);
        assert!(scene.items[3].is_checked());
        assert!(scene.items[6].is_checked());
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    use gpui_kit::{AppContext as _, TestAppContext, base::Root, px, size, test::TestWindowExt};
    #[gpui_kit::test]
    fn menu_changes_preserve_open_forms_and_rebuild_the_menu(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::init(cx);
            crate::shell::init(cx);
        });
        let mut shell = None;
        let window = cx.open_window(size(px(1280.), px(720.)), |w, c| {
            let view = c.new(AppShell::new);
            shell = Some(view.clone());
            Root::new(view, w, c)
        });
        let shell = shell.unwrap();
        cx.update_window(window.into(), |_, w, c| {
            w.click("new-session", c);
            w.input("local-only", c);
            w.dispatch_action(Box::new(Invoke(CommandId::Language(Locale::Ja))), c);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window.into(), |_, w, c| {
            assert_eq!(c.get_menus().unwrap()[3].name.as_ref(), "言語");
            assert_eq!(
                shell.read(c).ui.field.as_ref().unwrap().text(c),
                "local-only"
            );
            w.click("panel-confirm", c);
            w.press("cmd-f", c);
            w.input("mode", c);
            w.dispatch_action(Box::new(Invoke(CommandId::Language(Locale::ZhCn))), c);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window.into(), |_, _, c| {
            assert_eq!(c.get_menus().unwrap()[3].name.as_ref(), "语言");
            assert_eq!(
                shell.read(c).ui.find.as_ref().unwrap().field.text(c),
                "mode"
            );
        })
        .unwrap();
        crate::set_locale("en");
    }
}
