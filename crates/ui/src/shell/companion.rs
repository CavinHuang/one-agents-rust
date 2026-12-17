//! In-memory views only: no pairing, IP lookup, filesystem logs or OS notifications.
use super::{widgets::ui, workbench::*, *};
use gpui_kit::Div;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    WeChat,
    Ip,
    Logs,
    Notifications,
    Menu,
}
impl Page {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::WeChat => tr("companion.wechat"),
            Self::Ip => tr("companion.ip"),
            Self::Logs => tr("companion.log"),
            Self::Notifications => tr("ui.notifications"),
            Self::Menu => "OneRust",
        }
    }
}

pub(super) fn render(page: Page, s: &AppShell, body: Div, c: &Ctx) -> Div {
    match page {
        Page::WeChat | Page::Ip => {
            let ip = page == Page::Ip;
            let state = s.ui.option;
            let (status, action) = match (ip, state) {
                (false, 0) => (tr("companion.pair"), tr("companion.pair_mock")),
                (true, 0) => ("—", tr("companion.ip")),
                (_, 1) => (
                    if ip {
                        tr("companion.probe")
                    } else {
                        tr("companion.pending")
                    },
                    tr("ui.cancel"),
                ),
                (_, 2) => (tr("companion.timeout"), tr("guide.retry")),
                _ => ("192.0.2.8", tr("ui.refresh")),
            };
            body.child(
                frame()
                    .p(ui(16.))
                    .gap(ui(8.))
                    .child(muted(if ip { "IPv4" } else { "WeChat · ClawBot" }))
                    .child(
                        bold(status, 17.)
                            .id("probe-status")
                            .aria_label(status)
                            .test_support(),
                    )
                    .child(muted(tr("ui.preview_only_no_network_request"))),
            )
            .child(button("preview-probe", action, true, c, move |s, _, c| {
                s.ui.probe = None;
                if state == 1 {
                    s.ui.option = 0;
                    return;
                }
                s.ui.option = 1;
                s.ui.probe = Some(c.spawn(async move |this, c| {
                    c.background_executor()
                        .timer(std::time::Duration::from_millis(900))
                        .await;
                    let _ = this.update(c, |s, c| {
                        if s.ui.panel == Some(Panel::Companion(page)) && s.ui.option == 1 {
                            s.ui.option = if ip && state == 2 { 3 } else { 2 };
                            c.notify()
                        }
                    });
                }));
            }))
        }
        Page::Notifications | Page::Logs => {
            let notify = page == Page::Notifications;
            let mut list = body.child(muted(tr("ui.preview_sessions_in_this_window")));
            let mut count = 0;
            for (pi, project) in s.data.projects.iter().enumerate() {
                for (si, item) in project.sessions.iter().enumerate() {
                    if notify && !widgets::needs_user(item.status) {
                        continue;
                    }
                    count += 1;
                    list = list.child(click(
                        row()
                            .gap(ui(10.))
                            .p(ui(9.))
                            .rounded(ui(6.))
                            .child(bold(&project.name, 13.).min_w_0().truncate())
                            .child(muted(&item.agent.name))
                            .child(spacer())
                            .child(muted(details::phase(item))),
                        ("preview-session", item.id),
                        c,
                        move |s, _, c| s.select((pi, si), c),
                    ));
                }
            }
            if count == 0 {
                list = list.child(muted(tr("sidebar.all_ready")))
            }
            list
        }
        Page::Menu => main_menu(s, body, c),
    }
}

pub(super) fn main_menu(s: &AppShell, body: Div, c: &Ctx) -> Div {
    use gpui_kit::{
        WindowAppearance::{Light, VibrantLight},
        rgb,
    };
    use prefs::{FIRST_LIGHT, Scale, THEMES};
    let actions = [
        (
            "new",
            tr("ui.new_window"),
            shortcuts::WINDOW_KEY,
            CommandId::NewWindow,
        ),
        (
            "grid",
            tr("ui.mission_control"),
            shortcuts::OVERVIEW_KEY,
            CommandId::Overview,
        ),
        (
            "dashboard",
            tr("nav.dashboard"),
            shortcuts::DASHBOARD_KEY,
            CommandId::Dashboard,
        ),
        (
            "keys",
            tr("ui.keyboard_shortcuts"),
            "",
            CommandId::Shortcuts,
        ),
        (
            "accounts",
            tr("ui.accounts_and_connections"),
            "",
            CommandId::Agents,
        ),
        (
            "settings",
            tr("menu.settings"),
            shortcuts::SETTINGS_KEY,
            CommandId::Settings,
        ),
        (
            "update",
            tr("ui.check_for_updates"),
            "",
            CommandId::CheckUpdate,
        ),
        ("guide", tr("ui.show_setup_guide"), "", CommandId::Guide),
        ("data", tr("menu.open_data"), "", CommandId::DataDir),
        ("about", tr("ui.about_onerust"), "", CommandId::About),
    ];
    let entry = |title: &str, key: &str| {
        row()
            .h(ui(29.))
            .flex_shrink_0()
            .gap(ui(6.))
            .rounded(ui(6.))
            .px(ui(7.))
            .child(bold(title, 12.).min_w_0().truncate())
            .child(spacer())
            .child(muted(key).flex_shrink_0())
    };
    let group = || {
        row()
            .w_full()
            .gap(ui(5.))
            .flex_wrap()
            .flex_shrink_0()
            .py(ui(3.))
    };
    let light = s.prefs.theme >= FIRST_LIGHT;
    let colors = THEMES
        .iter()
        .enumerate()
        .filter(move |(i, _)| (*i >= FIRST_LIGHT) == light);
    let themes = group()
        .children(colors.map(|(i, &(name, surface, accent))| {
            interactive(
                row()
                    .justify_center()
                    .size(ui(28.))
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(if s.prefs.theme == i { accent } else { 0x464853 }))
                    .bg(rgb(surface))
                    .child(div().rounded_full().size(ui(12.)).bg(rgb(accent))),
                ("app-color", i),
                c,
                Some(name.into()),
                move |s, w, c| s.run(CommandId::Theme(i), w, c),
            )
        }))
        .child(muted(THEMES[s.prefs.theme].0));
    let modes = group().children(settings::theme_modes().into_iter().enumerate().map(
        |(i, (mode, name))| {
            button(
                ("app-mode", i),
                name,
                mode == s.prefs.theme_mode,
                c,
                move |s, w, c| {
                    let mut next = s.prefs;
                    next.select_theme_mode(mode, matches!(w.appearance(), Light | VibrantLight));
                    s.apply(next, c);
                },
            )
        },
    ));
    let scenes = group().children(
        [
            Preset::Off,
            Preset::Rainy,
            Preset::Fireflies,
            Preset::Starfall,
            Preset::Bokeh,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, scene)| {
            button(
                ("app-scene", i),
                scene.title(),
                scene == s.backdrop.preset(),
                c,
                move |s, w, c| s.run(CommandId::Scene(scene), w, c),
            )
        }),
    );
    let scales = group().children(Scale::ALL.into_iter().enumerate().map(|(i, scale)| {
        button(
            ("app-scale", i),
            format!("{:.0}%", 100. * scale.factor()),
            scale == s.prefs.scale,
            c,
            move |s, w, c| s.run(CommandId::Scale(scale), w, c),
        )
    }));
    let languages = group().children(Locale::ALL.into_iter().enumerate().map(|(i, locale)| {
        button(
            ("app-language", i),
            locale.name(),
            locale == s.prefs.locale,
            c,
            move |s, w, c| s.run(CommandId::Language(locale), w, c),
        )
    }));
    let action_row = |(id, title, key, action)| {
        click(
            entry(title, key),
            gpui_kit::SharedString::from(format!("app-menu-{id}")),
            c,
            move |s, w, c| {
                s.dismiss(w, c);
                s.run(action, w, c);
            },
        )
    };
    let heading = |title: &str| muted(title).mt(ui(5.)).flex_shrink_0();
    body.gap(ui(2.))
        .child(click(
            entry(tr("ui.quick_commands"), palette::PALETTE_KEY),
            "app-menu-commands",
            c,
            |s, w, c| {
                s.dismiss(w, c);
                s.toggle_palette(w, c)
            },
        ))
        .children(actions[..3].iter().copied().map(action_row))
        .child(heading(tr("ui.appearance")))
        .child(modes)
        .child(themes)
        .child(heading(tr("settings.scenes")))
        .child(scenes)
        .child(heading(tr("ui.interface_scale")))
        .child(scales)
        .child(heading(tr("ui.language")))
        .child(languages)
        .child(click(
            entry(tr("companion.wechat"), ""),
            "app-menu-remote",
            c,
            |s, w, c| s.show(Panel::Companion(Page::WeChat), w, c),
        ))
        .children(actions[3..].iter().copied().map(action_row))
        .child(click(
            entry(tr("ui.quit_onerust"), shortcuts::key("⌘Q", "Ctrl+Q")),
            "app-menu-quit",
            c,
            |_, _, c| c.quit(),
        ))
}
