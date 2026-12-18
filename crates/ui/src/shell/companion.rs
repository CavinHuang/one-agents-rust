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
                surface_frame(c)
                    .p(ui(16.))
                    .gap(ui(8.))
                    .child(surface_caption(
                        c,
                        if ip { "IPv4" } else { "WeChat · ClawBot" },
                    ))
                    .child(
                        surface_title(c, status, 17.)
                            .id("probe-status")
                            .aria_label(status)
                            .test_support(),
                    )
                    .child(surface_caption(c, tr("ui.preview_only_no_network_request"))),
            )
            .child(surface_button(
                "preview-probe",
                action,
                true,
                c,
                move |s, _, c| {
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
                },
            ))
        }
        Page::Notifications | Page::Logs => {
            let notify = page == Page::Notifications;
            let mut list = body.child(surface_caption(c, tr("ui.preview_sessions_in_this_window")));
            let mut count = 0;
            for (pi, project) in s.data.projects.iter().enumerate() {
                for (si, item) in project.sessions.iter().enumerate() {
                    let unread = s.ui.unread.contains(&item.id);
                    if notify && !widgets::needs_user(item.status) && !unread {
                        continue;
                    }
                    count += 1;
                    list = list.child(click(
                        row()
                            .gap(ui(10.))
                            .p(ui(9.))
                            .rounded(ui(6.))
                            .child(surface_title(c, &project.name, 13.).min_w_0().truncate())
                            .child(surface_caption(c, &item.agent.name))
                            .child(spacer())
                            .child(surface_caption(
                                c,
                                if unread && !widgets::needs_user(item.status) {
                                    tr("prompt_search.unread").into()
                                } else {
                                    details::phase(item)
                                },
                            )),
                        ("preview-session", item.id),
                        c,
                        move |s, _, c| s.select((pi, si), c),
                    ));
                }
            }
            if count == 0 {
                list = list.child(surface_caption(c, tr("sidebar.all_ready")))
            }
            list
        }
        Page::Menu => main_menu(s, body, c),
    }
}

pub(super) const MENU_WIDTH: f32 = 306.;

pub(super) fn main_menu(s: &AppShell, body: Div, c: &Ctx) -> Div {
    use gpui_kit::{
        ElementId, FontWeight,
        WindowAppearance::{Light, VibrantLight},
        rgb,
    };
    use prefs::{FIRST_LIGHT, Scale, THEMES};
    use widgets::{agent_mark, key_cap, label};

    let colors = shell_colors(c);
    let light = s.prefs.theme >= FIRST_LIGHT;
    let heading = |title: &str| label(title, 11., FontWeight::MEDIUM, colors.menu_icon);
    let section = || col().gap(ui(4.)).flex_shrink_0();
    let band = || row().gap(ui(4.)).flex_shrink_0().min_h(ui(26.));
    let rule = || {
        div()
            .h(px(1.))
            .w_full()
            .flex_shrink_0()
            .bg(colors.menu_rule)
    };
    let split = |title: &str, control: Div| {
        band()
            .child(heading(title).min_w_0().truncate())
            .child(spacer())
            .child(control.flex_shrink_0())
    };
    let item = |title: &str, shortcut: &str, glyph: &str| {
        band()
            .h(ui(25.))
            .px(ui(6.))
            .gap(ui(8.))
            .rounded(ui(6.))
            .child(
                label(glyph, 13., FontWeight::MEDIUM, colors.menu_icon)
                    .w(ui(16.))
                    .flex_shrink_0(),
            )
            .child(
                label(title, 12., FontWeight::NORMAL, colors.menu_text)
                    .min_w_0()
                    .truncate(),
            )
            .child(spacer())
            .when(!shortcut.is_empty(), |el| {
                el.child(key_cap(shortcut, c).flex_shrink_0())
            })
    };
    let chip = |id: ElementId, name: &str, selected: bool, action: MenuActionFn| {
        interactive(
            row()
                .px(ui(6.))
                .h(ui(22.))
                .rounded(ui(5.))
                .justify_center()
                .bg(if selected {
                    colors.menu_hover_fill
                } else {
                    colors.kbd_fill
                })
                .child(
                    label(
                        name,
                        11.,
                        if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        },
                        colors.menu_text,
                    )
                    .whitespace_nowrap(),
                ),
            id,
            c,
            None,
            action,
        )
    };
    let shortcut_anchor = s.ui.quick_keys_anchor.clone();
    let quick_keys = item(tr("ui.shortcut_reference"), "", "⌨")
        .relative()
        .when(s.ui.quick_keys_open, |it| it.bg(colors.menu_hover_fill))
        .child(widgets::icon(
            gpui_kit::assets::IconName::ChevronRight,
            12.,
            colors.menu_icon,
        ))
        .child(
            canvas(
                move |bounds, _, _| shortcut_anchor.set(Some(bounds)),
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .id("app-menu-keys")
        .when_some(s.ui.quick_keys_focus.as_ref(), |row, focus| {
            row.track_focus(focus).tab_stop(true)
        })
        .aria_label(tr("ui.shortcut_reference"))
        .cursor_pointer()
        .focus_visible(|style| style.bg(colors.menu_hover_fill))
        .hover(|style| style.bg(colors.menu_hover_fill))
        .on_hover(c.listener(|s, enter: &bool, _, c| {
            if *enter && !s.ui.quick_keys_open {
                s.ui.quick_keys_open = true;
                c.notify();
            }
        }))
        .on_click(c.listener(|s, _, w, c| {
            if let Some(focus) = &s.ui.quick_keys_focus {
                focus.focus(w, c);
            }
            s.ui.quick_keys_open = true;
            c.stop_propagation();
            c.notify();
        }))
        .on_key_down(c.listener(|s, e: &gpui_kit::KeyDownEvent, _, c| {
            if !e.keystroke.modifiers.modified()
                && matches!(
                    e.keystroke.key.as_str(),
                    "enter" | "space" | "right" | "left"
                )
            {
                s.ui.quick_keys_open = e.keystroke.key != "left";
                c.stop_propagation();
                c.notify();
            }
        }))
        .test_support();
    let action_item = |id: &'static str, title: &str, shortcut: &str, glyph: &str, command| {
        click(item(title, shortcut, glyph), id, c, move |s, w, c| {
            s.dismiss(w, c);
            s.run(command, w, c)
        })
    };
    let foot = |id: &'static str, title: &str, command| {
        chip(
            id.into(),
            title,
            false,
            Box::new(move |s, w, c| {
                s.dismiss(w, c);
                s.run(command, w, c)
            }),
        )
    };
    let tools = section()
        .px(ui(3.))
        .child(
            band()
                .child(heading(tr("ui.launch_with")))
                .child(spacer())
                .child(heading(tr("ui.preview"))),
        )
        .children(
            s.data
                .agents
                .iter()
                .take(placeholder::SHELL)
                .collect::<Vec<_>>()
                .chunks(5)
                .enumerate()
                .map(|(row_index, agents)| {
                    band()
                        .gap(ui(2.))
                        .children(agents.iter().enumerate().map(|(offset, agent)| {
                            let i = row_index * 5 + offset;
                            let on = s.ui.installed[i];
                            interactive(
                                col()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap(ui(4.))
                                    .py(ui(6.))
                                    .rounded(ui(6.))
                                    .border_1()
                                    .border_color(colors.menu_rule)
                                    .bg(colors.kbd_fill)
                                    .child(row().gap(ui(1.)).child(agent_mark(agent, 16.)).child(
                                        div().size(ui(4.)).rounded_full().bg(if on {
                                            colors.lamp_ready
                                        } else {
                                            colors.stat_dot
                                        }),
                                    ))
                                    .child(
                                        label(
                                            widgets::agent_short_name(agent),
                                            10.,
                                            FontWeight::MEDIUM,
                                            colors.menu_text,
                                        )
                                        .truncate(),
                                    ),
                                ("app-agent", i),
                                c,
                                Some(agent.name.clone()),
                                move |s, w, c| {
                                    s.dismiss(w, c);
                                    s.run(CommandId::Agent(i), w, c);
                                },
                            )
                        }))
                        .children((agents.len()..5).map(|_| div().flex_1()))
                }),
        );
    let modes = band()
        .gap(ui(3.))
        .children(
            settings::theme_modes()
                .into_iter()
                .enumerate()
                .map(|(i, (mode, name))| {
                    chip(
                        ("app-mode", i).into(),
                        name,
                        mode == s.prefs.theme_mode,
                        Box::new(move |s, w, c| {
                            let mut next = s.prefs;
                            next.select_theme_mode(
                                mode,
                                matches!(w.appearance(), Light | VibrantLight),
                            );
                            s.apply(next, c);
                        }),
                    )
                }),
        );
    let themes = band().gap(ui(3.)).children(
        THEMES
            .iter()
            .enumerate()
            .filter(|(i, _)| (*i >= FIRST_LIGHT) == light)
            .map(|(i, &(name, surface, accent))| {
                interactive(
                    row()
                        .justify_center()
                        .size(ui(16.))
                        .rounded_full()
                        .border_1()
                        .border_color(if s.prefs.theme == i {
                            rgb(accent).into()
                        } else {
                            colors.menu_border
                        })
                        .bg(rgb(surface))
                        .child(div().rounded_full().size(ui(11.)).bg(rgb(accent))),
                    ("app-color", i),
                    c,
                    Some(name.into()),
                    move |s, w, c| s.run(CommandId::Theme(i), w, c),
                )
            }),
    );
    let scenes = band().gap(ui(3.)).flex_wrap().children(
        [
            Preset::Rainy,
            Preset::Starfall,
            Preset::Bokeh,
            Preset::Fireflies,
            Preset::Off,
        ]
        .into_iter()
        .map(|scene| {
            chip(
                ("app-scene", scene as usize).into(),
                scene_label(scene),
                scene == s.backdrop.preset(),
                Box::new(move |s, w, c| s.run(CommandId::Scene(scene), w, c)),
            )
        }),
    );
    let scales = band()
        .gap(ui(3.))
        .children(Scale::ALL.into_iter().enumerate().map(|(i, scale)| {
            chip(
                ("app-scale", i).into(),
                &format!("{:.0}%", 100. * scale.factor()),
                scale == s.prefs.scale,
                Box::new(move |s, w, c| s.run(CommandId::Scale(scale), w, c)),
            )
        }));
    let show_languages = s.ui.option == 1;
    let language = band().child(chip(
        "app-menu-language".into(),
        &format!("{}  ⌄", s.prefs.locale.name()),
        show_languages,
        Box::new(move |s, _, _| {
            s.ui.option = usize::from(!show_languages);
        }),
    ));
    let languages = band()
        .flex_wrap()
        .children(Locale::ALL.into_iter().enumerate().map(|(i, locale)| {
            chip(
                ("app-language", i).into(),
                locale.name(),
                locale == s.prefs.locale,
                Box::new(move |s, w, c| {
                    s.ui.option = 0;
                    s.run(CommandId::Language(locale), w, c);
                }),
            )
        }));
    body.bg(colors.menu_fill)
        .border_color(colors.menu_border)
        .gap(ui(6.))
        .child(
            section()
                .child(click(
                    item(tr("ui.quick_commands"), palette::PALETTE_KEY, "⌕"),
                    "app-menu-commands",
                    c,
                    |s, w, c| {
                        s.dismiss(w, c);
                        s.toggle_palette(w, c)
                    },
                ))
                .child(action_item(
                    "app-menu-new",
                    tr("ui.new_window"),
                    shortcuts::WINDOW_KEY,
                    "◇",
                    CommandId::NewWindow,
                )),
        )
        .child(tools)
        .child(rule())
        .child(
            section()
                .child(heading(tr("ui.appearance")))
                .child(split(tr("ui.appearance"), modes))
                .child(split(tr("ui.themes"), themes))
                .child(heading(tr("settings.scenes")))
                .child(scenes)
                .child(split(tr("ui.interface_scale"), scales))
                .child(split(tr("ui.language"), language))
                .when(show_languages, |v| v.child(languages)),
        )
        .child(rule())
        .child(
            section()
                .child(click(
                    item(tr("companion.wechat"), "", "◫"),
                    "app-menu-remote",
                    c,
                    |s, w, c| {
                        s.show(Panel::Companion(Page::WeChat), w, c);
                    },
                ))
                .child(quick_keys)
                .child(action_item(
                    "app-menu-accounts",
                    tr("ui.accounts_and_connections"),
                    "",
                    "ϟ",
                    CommandId::Agents,
                ))
                .child(action_item(
                    "app-menu-settings",
                    tr("menu.settings"),
                    shortcuts::SETTINGS_KEY,
                    "☷",
                    CommandId::Settings,
                ))
                .child(action_item(
                    "app-menu-update",
                    tr("ui.check_for_updates"),
                    "",
                    "⟳",
                    CommandId::CheckUpdate,
                ))
                .child(
                    band()
                        .justify_center()
                        .flex_wrap()
                        .child(foot(
                            "app-menu-guide",
                            tr("menu.setup_guide"),
                            CommandId::Guide,
                        ))
                        .child(foot(
                            "app-menu-scan",
                            tr("ui.rescan_connections"),
                            CommandId::Rescan,
                        ))
                        .child(foot(
                            "app-menu-data",
                            tr("ui.data_directory"),
                            CommandId::DataDir,
                        )),
                )
                .child(
                    band()
                        .justify_center()
                        .flex_wrap()
                        .child(foot(
                            "app-menu-about",
                            tr("ui.about_onerust"),
                            CommandId::About,
                        ))
                        .child(chip(
                            "app-menu-quit".into(),
                            tr("ui.quit_onerust"),
                            false,
                            Box::new(|_, _, c| c.quit()),
                        )),
                ),
        )
}

pub(super) fn quick_keys(s: &AppShell, w: &Window, c: &Ctx) -> Option<AnyElement> {
    use shortcuts::ReferenceAction;
    let anchor = s.ui.quick_keys_anchor.get()?;
    let window = w.bounds().size;
    let colors = shell_colors(c);
    let scaled = |value| px(value * s.prefs.scale.factor());
    let width = scaled(292.).min(window.width - px(16.));
    let right = anchor.right() + scaled(21.);
    let x = if right + width <= window.width - scaled(6.) {
        right
    } else {
        (anchor.left() - width - scaled(12.)).max(scaled(6.))
    };
    let y = px(title_bar::HEIGHT + 4.);
    let groups = [
        tr("shortcut_reference.navigation"),
        tr("shortcut_reference.views"),
        tr("shortcut_reference.terminal"),
    ];
    let mut entries: Vec<AnyElement> = Vec::new();
    let mut group = None;
    for (i, shortcut) in shortcuts::reference().into_iter().enumerate() {
        if group != Some(shortcut.group) {
            entries.push(
                surface_ink(groups[shortcut.group], 11., colors.menu_icon)
                    .px(ui(6.))
                    .pt(ui(if i == 0 { 2. } else { 10. }))
                    .pb(ui(3.))
                    .flex_shrink_0()
                    .into_any_element(),
            );
            group = Some(shortcut.group);
        }
        let name = shortcut.label;
        let keys = shortcut.keys;
        let item = row()
            .h(ui(26.))
            .flex_shrink_0()
            .px(ui(6.))
            .gap(ui(8.))
            .rounded(ui(5.))
            .child(
                surface_ink(name, 12., colors.menu_text)
                    .min_w_0()
                    .truncate(),
            )
            .child(spacer())
            .child(widgets::key_cap(keys, c).flex_shrink_0());
        entries.push(match shortcut.action {
            ReferenceAction::KeyOnly => item
                .id(("shortcut-reference-row", i))
                .aria_label(format!("{name} {keys}"))
                .test_support()
                .into_any_element(),
            action => click(item, ("shortcut-reference-row", i), c, move |s, w, c| {
                s.dismiss(w, c);
                match action {
                    ReferenceAction::Command(id) => s.run(id, w, c),
                    ReferenceAction::Palette => s.toggle_palette(w, c),
                    ReferenceAction::Close => s.close_session(s.data.focused, c),
                    ReferenceAction::Quit => c.quit(),
                    ReferenceAction::KeyOnly => {}
                }
            }),
        });
    }
    Some(
        frame()
            .id("shortcut-reference")
            .occlude()
            .absolute()
            .left(x)
            .top(y)
            .w(width)
            .max_h((window.height - y - px(9.)).max(px(0.)))
            .overflow_y_scroll()
            .p(ui(8.))
            .gap(ui(0.))
            .bg(colors.menu_fill)
            .border_color(colors.menu_border)
            .shadow_lg()
            .child(
                row()
                    .h(ui(22.))
                    .flex_shrink_0()
                    .px(ui(6.))
                    .gap(ui(8.))
                    .child(surface_title(c, tr("ui.shortcut_reference"), 12.))
                    .child(spacer())
                    .child(
                        surface_ink(tr("shortcut_reference.click"), 10., colors.menu_icon)
                            .truncate(),
                    )
                    .child(click(
                        row().px(ui(4.)).rounded(ui(4.)).child(surface_ink(
                            "×",
                            12.,
                            colors.menu_text,
                        )),
                        "shortcut-reference-close",
                        c,
                        |s, w, c| {
                            s.ui.quick_keys_open = false;
                            if let Some(focus) = &s.ui.quick_keys_focus {
                                focus.focus(w, c);
                            }
                            c.notify();
                        },
                    )),
            )
            .children(entries)
            .test_support()
            .into_any_element(),
    )
}

type MenuActionFn = Box<dyn Fn(&mut AppShell, &mut Window, &mut Ctx)>;

fn scene_label(scene: Preset) -> &'static str {
    let labels = match scene {
        Preset::Rainy => ["落雨", "Rain", "落雨", "雨", "비", "Lluvia"],
        Preset::Starfall => ["星坠", "Meteors", "星墜", "流星", "유성", "Meteoros"],
        Preset::Bokeh => ["暖灯", "Lights", "暖燈", "灯り", "조명", "Luces"],
        Preset::Fireflies => ["萤火", "Fireflies", "螢火", "蛍", "반딧불", "Luciérnagas"],
        Preset::Off => ["关闭", "Off", "關閉", "なし", "끄기", "No"],
    };
    labels[Locale::current() as usize]
}
