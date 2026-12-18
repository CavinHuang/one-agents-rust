//! Full-window onboarding for the UI preview. This only changes in-memory
//! appearance and selection; the existing setup simulator owns tool states.
use super::{
    prefs::{DARK_PREVIEW_THEME, FIRST_LIGHT, PAPER_THEME, THEMES, ThemeModeChoice},
    setup::Stage,
    widgets::{self, ui},
    workbench::*,
    *,
};
use gpui_kit::{Div, ElementId, FontWeight, relative, rgb};
use std::time::Instant;

fn text(value: impl Into<String>, size: f32, ink: Hsla) -> Div {
    div()
        .text_size(ui(size))
        .line_height(ui(size * 1.38))
        .text_color(ink)
        .child(value.into())
}

fn heading(value: impl Into<String>, size: f32, c: &Ctx) -> Div {
    text(value, size, c.theme().foreground).font_weight(FontWeight::BOLD)
}

fn sub(value: impl Into<String>, c: &Ctx) -> Div {
    text(value, 12., c.theme().muted_foreground)
}

fn message(en: &'static str, cn: &'static str, tw: &'static str) -> &'static str {
    match Locale::current() {
        Locale::ZhCn => cn,
        Locale::ZhTw => tw,
        _ => en,
    }
}

fn cards(c: &Ctx) -> Div {
    col()
        .rounded(ui(13.))
        .border_1()
        .border_color(c.theme().border)
        .p(ui(14.))
        .gap(ui(10.))
        .bg(c.theme().sidebar)
}

fn choice(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    selected: bool,
    primary: bool,
    c: &Ctx,
    action: impl Fn(&mut AppShell, &mut Window, &mut Ctx) + 'static,
) -> AnyElement {
    let theme = c.theme();
    click(
        row()
            .h(ui(if primary { 42. } else { 31. }))
            .px(ui(if primary { 18. } else { 10. }))
            .justify_center()
            .flex_shrink_0()
            .border_1()
            .rounded(ui(8.))
            .border_color(if primary || selected {
                theme.primary
            } else {
                theme.border
            })
            .bg(if primary {
                theme.primary
            } else if selected {
                theme.background.blend(theme.primary.opacity(0.13))
            } else {
                theme.background
            })
            .child(
                text(
                    label,
                    12.,
                    if primary {
                        theme.primary_foreground
                    } else {
                        theme.foreground
                    },
                )
                .font_weight(if primary || selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .whitespace_nowrap(),
            ),
        id,
        c,
        action,
    )
}

pub(super) fn render(s: &AppShell, window: &Window, c: &Ctx) -> Div {
    let step = if s.ui.guide_theme {
        0
    } else if s.ui.option == 1 {
        2
    } else {
        1
    };
    let labels = [
        message("Theme", "主题", "主題"),
        "Agent",
        message("Workspace", "工作区", "工作區"),
    ];
    let locale = Locale::current();
    let header = row()
        .h(ui(54.))
        .w_full()
        .px(ui(20.))
        .border_b_1()
        .border_color(c.theme().border)
        .child(row().w(ui(140.)).child(heading("❯  OneRust", 17., c)))
        .child(spacer())
        .child(
            row()
                .gap(ui(3.))
                .p(ui(3.))
                .rounded_full()
                .bg(c.theme().sidebar)
                .children(labels.iter().enumerate().map(|(i, label)| {
                    choice(
                        ("guide-step", i),
                        format!(
                            "{}  {label}",
                            if i < step {
                                "✓".to_string()
                            } else {
                                format!("0{}", i + 1)
                            }
                        ),
                        i == step,
                        false,
                        c,
                        move |s, w, c| {
                            s.ui.guide_theme = i == 0;
                            if i == 2 {
                                if s.ui.option != 1 {
                                    s.ui.option = 0;
                                    s.confirm(w, c);
                                }
                            } else {
                                s.ui.option = 0;
                                s.focus.focus(w, c);
                            }
                        },
                    )
                })),
        )
        .child(spacer())
        .child(
            row()
                .w(ui(140.))
                .justify_end()
                .gap(ui(5.))
                .child(sub(format!("{:.0}%", s.prefs.scale.factor() * 100.), c))
                .children(
                    [(Locale::ZhCn, "简中"), (Locale::En, "EN")].map(|(lang, title)| {
                        choice(
                            ("guide-language", lang as usize),
                            title,
                            locale == lang,
                            false,
                            c,
                            move |s, _, c| {
                                let mut next = s.prefs;
                                next.locale = lang;
                                s.apply(next, c);
                            },
                        )
                    }),
                ),
        );
    let header = if cfg!(target_os = "windows") {
        // A fullscreen guide covers the working title bar. Render another
        // scoped native caption so minimize, restore and close stay reachable.
        div()
            .id("guide-title-chrome")
            .test_support()
            .w_full()
            .flex_shrink_0()
            .child(
                row()
                    .h(ui(54.))
                    .bg(c.theme().background)
                    .border_b_1()
                    .border_color(c.theme().border)
                    .child(header.flex_1().min_w_0().border_b_0())
                    .child(super::title_bar::windows_controls(window, c)),
            )
            .into_any_element()
    } else {
        header.flex_shrink_0().into_any_element()
    };
    let page = match step {
        0 => theme(s, c),
        1 => agents(s, c),
        _ => workspace(s, c),
    };
    col()
        .absolute()
        .inset_0()
        .bg(c.theme().background)
        .children(s.backdrop.render(0., Instant::now(), true, c))
        .child(header)
        .child(
            col()
                .id("guide-scroll")
                .size_full()
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .px(ui(22.))
                .child(
                    col()
                        .min_h_full()
                        .w_full()
                        .justify_center()
                        .items_center()
                        .py(ui(20.))
                        .child(page),
                ),
        )
        .child(
            row()
                .w_full()
                .h(ui(44.))
                .px(ui(20.))
                .child(sub("OneRust  ·  All agents in one", c))
                .child(spacer())
                .child(choice(
                    "skip-guide",
                    tr("guide.skip"),
                    false,
                    false,
                    c,
                    AppShell::dismiss,
                )),
        )
}

fn theme(s: &AppShell, c: &Ctx) -> Div {
    let light = s.prefs.theme >= FIRST_LIGHT;
    let expanded = s.ui.expanded == Some(0);
    let indexes: Vec<usize> = if expanded {
        if light {
            (FIRST_LIGHT..THEMES.len()).collect()
        } else {
            (0..FIRST_LIGHT).collect()
        }
    } else if light {
        vec![FIRST_LIGHT, PAPER_THEME, FIRST_LIGHT + 1, FIRST_LIGHT + 4]
    } else {
        vec![0, 1, 2, 6]
    };
    col()
        .w_full()
        .max_w(ui(864.))
        .items_center()
        .gap(ui(14.))
        .child(sub(
            message(
                "STEP 01  ·  APPEARANCE",
                "STEP 01  ·  工作台主题",
                "STEP 01  ·  工作台主題",
            ),
            c,
        ))
        .child(heading(
            message(
                "Pick a look for your workspace",
                "先选一种顺眼的工作台主题",
                "先選一種順眼的工作台主題",
            ),
            26.,
            c,
        ))
        .child(row().w_full().gap(ui(12.)).children(
            [(false, DARK_PREVIEW_THEME), (true, PAPER_THEME)].map(|(is_light, index)| {
                let chosen = is_light == light;
                let mode = if is_light {
                    ThemeModeChoice::Light
                } else {
                    ThemeModeChoice::Dark
                };
                let title = if is_light {
                    message("Light", "浅色", "淺色")
                } else {
                    message("Dark", "深色", "深色")
                };
                click(
                    cards(c)
                        .flex_1()
                        .min_w_0()
                        .border_color(if chosen {
                            c.theme().primary
                        } else {
                            c.theme().border
                        })
                        .child(mock_window(index))
                        .child(
                            row()
                                .child(heading(title, 16., c))
                                .child(spacer())
                                .child(sub(THEMES[index].0, c))
                                .when(chosen, |v| v.child(sub("  ✓", c))),
                        ),
                    ("guide-theme-mode", index),
                    c,
                    move |s, _, c| {
                        let mut next = s.prefs;
                        next.select_theme_mode(mode, is_light);
                        s.apply(next, c);
                    },
                )
            }),
        ))
        .child(
            cards(c)
                .w_full()
                .child(
                    row()
                        .gap(ui(6.))
                        .flex_wrap()
                        .child(heading(THEMES[s.prefs.theme].0, 14., c))
                        .child(spacer())
                        .child(choice(
                            "guide-background",
                            if s.prefs.scene == Preset::Off {
                                message("Backdrop off", "动态背景 · 关", "動態背景 · 關")
                            } else {
                                message("Backdrop on", "动态背景 · 开", "動態背景 · 開")
                            },
                            s.prefs.scene != Preset::Off,
                            false,
                            c,
                            |s, _, c| {
                                let mut next = s.prefs;
                                next.scene = if next.scene == Preset::Off {
                                    Preset::Rainy
                                } else {
                                    Preset::Off
                                };
                                s.apply(next, c);
                            },
                        ))
                        .child(choice(
                            "guide-all-themes",
                            if expanded {
                                message("Show fewer", "收起", "收起")
                            } else {
                                message("All themes", "展开全部", "展開全部")
                            },
                            expanded,
                            false,
                            c,
                            |s, _, _| {
                                s.ui.expanded = (s.ui.expanded != Some(0)).then_some(0);
                            },
                        )),
                )
                .child(
                    row()
                        .gap(ui(7.))
                        .flex_wrap()
                        .children(indexes.into_iter().map(|index| {
                            choice(
                                ("guide-theme", index),
                                THEMES[index].0,
                                s.prefs.theme == index,
                                false,
                                c,
                                move |s, _, c| {
                                    let mut next = s.prefs;
                                    next.theme = index;
                                    s.apply(next, c);
                                },
                            )
                        })),
                ),
        )
        .child(choice(
            "guide-theme-next",
            message(
                "Continue to Agents  →",
                "继续 · 连接 AI →",
                "繼續 · 連接 AI →",
            ),
            true,
            true,
            c,
            AppShell::confirm,
        ))
}

fn mock_window(index: usize) -> Div {
    let (_, base, brand) = THEMES[index];
    let bg = color(base);
    let accent = color(brand);
    let ink = color(if index < FIRST_LIGHT {
        0xffffff
    } else {
        0x38362f
    });
    let bar = |fraction, height, alpha| {
        div()
            .w(relative(fraction))
            .h(ui(height))
            .rounded_full()
            .bg(ink.opacity(alpha))
    };
    col()
        .w_full()
        .h(ui(147.))
        .rounded(ui(8.))
        .overflow_hidden()
        .bg(bg)
        .border_1()
        .border_color(ink.opacity(0.15))
        .child(
            row()
                .h(ui(22.))
                .px(ui(8.))
                .gap(ui(4.))
                .bg(ink.opacity(0.05))
                .children(
                    [0xd46760, 0xd6aa56, 0x78a57e]
                        .map(|tone| div().size(ui(5.)).rounded_full().bg(rgb(tone))),
                ),
        )
        .child(
            div()
                .flex()
                .w_full()
                .flex_1()
                .gap(ui(11.))
                .child(
                    col()
                        .w(relative(0.26))
                        .px(ui(8.))
                        .py(ui(11.))
                        .gap(ui(9.))
                        .bg(ink.opacity(0.07))
                        .children([0.72, 0.52, 0.65, 0.46].map(|f| bar(f, 4., 0.28))),
                )
                .child(
                    col()
                        .flex_1()
                        .p(ui(11.))
                        .gap(ui(8.))
                        .child(div().w(relative(0.37)).h(ui(5.)).rounded_full().bg(accent))
                        .children([0.73, 0.58, 0.82].map(|f| bar(f, 5., 0.23)))
                        .child(spacer())
                        .child(bar(0.91, 11., 0.09)),
                ),
        )
}

fn dial(s: &AppShell, c: &Ctx, select: bool) -> Div {
    let scale = 290.;
    let choices = s
        .data
        .agents
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            if select {
                *i == placeholder::SHELL || s.ui.installed[*i]
            } else {
                *i != placeholder::SHELL
            }
        })
        .collect::<Vec<_>>();
    let count = choices.len().max(1) as f32;
    let theme = c.theme();
    let center = s.data.agents.get(s.ui.agent);
    div()
        .relative()
        .size(ui(scale))
        .flex_shrink_0()
        .child(
            div()
                .size(ui(242.))
                .absolute()
                .top(ui(24.))
                .left(ui(24.))
                .rounded_full()
                .border_1()
                .border_color(theme.border)
                .bg(theme.sidebar),
        )
        .child(
            div()
                .size(ui(159.))
                .absolute()
                .top(ui(65.5))
                .left(ui(65.5))
                .rounded_full()
                .border_1()
                .border_color(theme.border),
        )
        .child(
            col()
                .size(ui(69.))
                .absolute()
                .top(ui(110.5))
                .left(ui(110.5))
                .justify_center()
                .items_center()
                .rounded_full()
                .border_1()
                .border_color(theme.primary)
                .bg(theme.background)
                .when(select, |v| {
                    v.when_some(center, |v, a| {
                        v.child(widgets::agent_mark(a, 22.)).child(text(
                            widgets::agent_short_name(a),
                            9.,
                            theme.foreground,
                        ))
                    })
                })
                .when(!select, |v| {
                    let installed = choices.iter().filter(|(i, _)| s.ui.installed[*i]).count();
                    v.child(heading("❯", 23., c)).child(text(
                        format!("{installed}/{}", choices.len()),
                        10.,
                        theme.primary,
                    ))
                }),
        )
        .children(
            choices
                .into_iter()
                .enumerate()
                .map(|(slot, (index, agent))| {
                    let angle = (slot as f32 / count - 0.25) * std::f32::consts::TAU;
                    let (dy, dx) = angle.sin_cos();
                    let enabled = s.ui.installed[index] || index == placeholder::SHELL;
                    let active = s.ui.agent == index;
                    let tile = col()
                        .size(ui(50.))
                        .justify_center()
                        .items_center()
                        .gap(ui(3.))
                        .rounded_full()
                        .border_1()
                        .border_color(if active { theme.primary } else { theme.border })
                        .bg(if active {
                            theme.sidebar
                        } else {
                            theme.background
                        })
                        .opacity(if enabled { 1. } else { 0.55 })
                        .child(widgets::agent_mark(agent, 16.))
                        .child(
                            text(widgets::agent_short_name(agent), 8.5, theme.foreground)
                                .truncate(),
                        );
                    div()
                        .absolute()
                        .left(ui(120. + dx * 119.))
                        .top(ui(120. + dy * 119.))
                        .child(if select {
                            click(tile, ("choose-agent", index), c, move |s, _, _| {
                                s.ui.agent = index
                            })
                        } else {
                            tile.into_any_element()
                        })
                }),
        )
}

fn agents(s: &AppShell, c: &Ctx) -> Div {
    let accent = c.theme().primary;
    let installed = s.ui.installed[..placeholder::SHELL]
        .iter()
        .filter(|which| **which)
        .count();
    let stage_notice = matches!(s.ui.stage, Stage::Ready(_));
    let versions = placeholder::detections();
    let pending = s.ui.installed[..placeholder::SHELL]
        .iter()
        .zip(s.ui.synced)
        .position(|(installed, synced)| *installed && !synced);
    col().w_full().max_w(ui(914.)).child(
        row()
            .w_full()
            .gap(ui(24.))
            .flex_wrap()
            .justify_center()
            .child(
                col()
                    .items_center()
                    .gap(ui(9.))
                    .child(dial(s, c, false))
                    .child(sub(tr("guide.shell"), c)),
            )
            .child(
                cards(c)
                    .flex_1()
                    .min_w(ui(295.))
                    .child(text(
                        format!(
                            "{} {installed}",
                            message("Detected in preview:", "示例检测到", "範例偵測到")
                        ),
                        12.,
                        accent,
                    ))
                    .child(heading(
                        message(
                            "Bring your Agent status lights to life",
                            "点亮你的 AI 实时状态灯",
                            "點亮你的 AI 即時狀態燈",
                        ),
                        22.,
                        c,
                    ))
                    .child(sub(tr("ui.preview_only_no_system_changes"), c))
                    .when(stage_notice, |body| body.child(sub(tr("guide.ready"), c)))
                    .child(
                        div()
                            .id("guide-tool-list")
                            .test_support()
                            .w_full()
                            .max_h(ui(241.))
                            .gap(ui(7.))
                            .flex()
                            .flex_col()
                            .overflow_y_scroll()
                            .children(
                                s.data
                                    .agents
                                    .iter()
                                    .take(placeholder::SHELL)
                                    .enumerate()
                                    .filter(|(i, _)| s.ui.installed[*i])
                                    .map(|(i, a)| {
                                        let active = s.ui.agent == i;
                                        let checked = s.ui.synced[i];
                                        row()
                                            .w_full()
                                            .h(ui(42.))
                                            .flex_shrink_0()
                                            .px(ui(9.))
                                            .gap(ui(8.))
                                            .border_1()
                                            .rounded(ui(8.))
                                            .border_color(if active {
                                                accent.opacity(0.55)
                                            } else {
                                                c.theme().border
                                            })
                                            .bg(c.theme().background)
                                            .child(widgets::agent_mark(a, 16.))
                                            .child(click(
                                                heading(&a.name, 13., c),
                                                ("install", i),
                                                c,
                                                move |s, _, _| {
                                                    s.ui.agent = i;
                                                    s.ui.stage = Stage::Choose;
                                                },
                                            ))
                                            .child(
                                                sub(
                                                    match versions[i] {
                                                        placeholder::Detection::Installed {
                                                            version,
                                                            ..
                                                        } => version,
                                                        _ => tr("ui.preview"),
                                                    },
                                                    c,
                                                )
                                                .truncate()
                                                .min_w_0(),
                                            )
                                            .child(spacer())
                                            .child(choice(
                                                ("guide-status", i),
                                                if checked {
                                                    message(
                                                        "Status light connected",
                                                        "状态灯已连接",
                                                        "狀態燈已連接",
                                                    )
                                                } else {
                                                    tr("guide.unlinked")
                                                },
                                                checked,
                                                false,
                                                c,
                                                move |s, _, _| s.ui.stage = Stage::Status(i),
                                            ))
                                    }),
                            ),
                    )
                    .when_some(pending, |panel, i| {
                        panel.child(
                            row()
                                .p(ui(8.))
                                .gap(ui(8.))
                                .flex_wrap()
                                .rounded(ui(8.))
                                .border_1()
                                .border_color(accent.opacity(0.25))
                                .bg(c.theme().background)
                                .child(sub(
                                    message(
                                        "A detected Agent needs a status light review",
                                        "有已检测 Agent 的状态灯待检查",
                                        "有已偵測 Agent 的狀態燈待檢查",
                                    ),
                                    c,
                                ))
                                .child(choice(
                                    "guide-config-preview",
                                    message(
                                        "Preview configuration changes",
                                        "查看模拟配置修改",
                                        "查看模擬設定修改",
                                    ),
                                    false,
                                    false,
                                    c,
                                    move |s, _, _| s.ui.stage = Stage::Status(i),
                                )),
                        )
                    })
                    .when(installed < placeholder::SHELL, |panel| {
                        panel.child(
                            row()
                                .id("guide-install-list")
                                .test_support()
                                .gap(ui(5.))
                                .flex_wrap()
                                .child(sub(
                                    message(
                                        "Install more Agents",
                                        "安装更多 Agent",
                                        "安裝更多 Agent",
                                    ),
                                    c,
                                ))
                                .children(
                                    s.data
                                        .agents
                                        .iter()
                                        .take(placeholder::SHELL)
                                        .enumerate()
                                        .filter(|(i, _)| !s.ui.installed[*i])
                                        .map(|(i, a)| {
                                            choice(
                                                ("install", i),
                                                format!("+ {}", widgets::agent_short_name(a)),
                                                false,
                                                false,
                                                c,
                                                move |s, w, c| {
                                                    s.request_install(i);
                                                    s.focus.focus(w, c);
                                                },
                                            )
                                        }),
                                ),
                        )
                    })
                    .child(
                        row()
                            .gap(ui(6.))
                            .flex_wrap()
                            .child(choice(
                                "guide-back-theme",
                                tr("ui.back"),
                                false,
                                false,
                                c,
                                |s, _, _| s.ui.guide_theme = true,
                            ))
                            .child(choice(
                                "guide-rescan",
                                tr("ui.rescan_connections"),
                                false,
                                false,
                                c,
                                |s, _, c| {
                                    s.notice(tr("ui.sample_detection_refreshed"), c);
                                },
                            ))
                            .child(choice(
                                "guide-shell",
                                tr("guide.shell"),
                                false,
                                false,
                                c,
                                |s, w, c| {
                                    s.ui.agent = placeholder::SHELL;
                                    s.confirm(w, c);
                                },
                            ))
                            .child(spacer())
                            .child(choice(
                                "panel-confirm",
                                message(
                                    "Choose workspace  →",
                                    "下一步：选择工作区 →",
                                    "下一步：選擇工作區 →",
                                ),
                                true,
                                true,
                                c,
                                AppShell::confirm,
                            )),
                    ),
            ),
    )
}

fn workspace(s: &AppShell, c: &Ctx) -> Div {
    let agent = &s.data.agents[s.ui.agent].name;
    let path =
        s.ui.field
            .as_ref()
            .map(|field| field.text(c))
            .unwrap_or_default();
    let path = path.trim();
    let risky = matches!(path, "" | "~" | "~/Desktop" | "/Users" | "/home")
        || path.ends_with("/Desktop")
        || path.ends_with("\\Desktop")
        || (path.starts_with("/Users/") && path.matches('/').count() == 2);
    let border = c.theme().border;
    let accent = c.theme().primary;
    let fill = c.theme().background;
    col().w_full().max_w(ui(865.)).child(
        row()
            .w_full()
            .justify_center()
            .flex_wrap()
            .gap(ui(32.))
            .child(
                cards(c)
                    .flex_1()
                    .min_w(ui(290.))
                    .child(text(
                        message(
                            "STEP 03  ·  AGENT WORKSPACE",
                            "STEP 03  ·  Agent 工作区",
                            "STEP 03  ·  Agent 工作區",
                        ),
                        12.,
                        accent,
                    ))
                    .child(heading(
                        message(
                            "Choose your Agent workspace",
                            "选择你的 Agent 工作区",
                            "選擇你的 Agent 工作區",
                        ),
                        23.,
                        c,
                    ))
                    .child(sub(
                        message(
                            "Preview only. No directory is opened or created.",
                            "仅预览，不读取或创建实际目录。",
                            "僅預覽，不讀取或建立實際目錄。",
                        ),
                        c,
                    ))
                    .child(
                        row()
                            .w_full()
                            .gap(ui(6.))
                            .child(
                                row()
                                    .flex_1()
                                    .min_w_0()
                                    .h(ui(40.))
                                    .px(ui(9.))
                                    .rounded(ui(8.))
                                    .border_1()
                                    .border_color(accent)
                                    .bg(fill)
                                    .when_some(s.ui.field.as_ref(), |el, f| {
                                        el.child(f.render().text_size(ui(13.)))
                                    }),
                            )
                            .child(choice(
                                "guide-browse",
                                message("Browse sample folders…", "浏览示例目录…", "瀏覽範例目錄…"),
                                s.ui.expanded == Some(1),
                                false,
                                c,
                                |s, _, _| {
                                    s.ui.expanded = (s.ui.expanded != Some(1)).then_some(1);
                                },
                            )),
                    )
                    .child(
                        div()
                            .h(ui(41.))
                            .flex()
                            .justify_center()
                            .items_center()
                            .rounded(ui(8.))
                            .border_1()
                            .border_color(border)
                            .child(sub(tr("guide.folder"), c))
                            .drag_over::<gpui_kit::ExternalPaths>(move |el, _, _, _| {
                                el.border_color(accent)
                            })
                            .on_drop(c.listener(|s, paths: &gpui_kit::ExternalPaths, w, c| {
                                if let Some(path) = paths.paths().first() {
                                    s.guide_path(path.display().to_string(), w, c);
                                }
                            })),
                    )
                    .when(risky, |body| body.child(sub(tr("guide.risky"), c)))
                    .when(s.ui.expanded == Some(1), |body| {
                        body.child(row().gap(ui(6.)).flex_wrap().children(
                            super::workbench::GUIDE_PATHS.map(|location| {
                                choice(
                                    format!("guide-browse-path-{location}"),
                                    location,
                                    path == location,
                                    false,
                                    c,
                                    move |s, w, c| {
                                        s.ui.expanded = None;
                                        s.guide_path(location.to_string(), w, c);
                                    },
                                )
                            }),
                        ))
                    })
                    .when(!s.data.projects.is_empty(), |body| {
                        body.child(sub(tr("ui.recent_projects"), c)).child(
                            row().gap(ui(6.)).flex_wrap().children(
                                s.data.projects.iter().take(5).enumerate().map(|(i, p)| {
                                    let value = p.path.clone();
                                    choice(
                                        ("guide-path", i),
                                        &p.name,
                                        p.path == path,
                                        false,
                                        c,
                                        move |s, w, c| {
                                            s.guide_path(value.clone(), w, c);
                                        },
                                    )
                                }),
                            ),
                        )
                    })
                    .child(
                        row()
                            .gap(ui(7.))
                            .flex_wrap()
                            .child(choice(
                                "guide-back",
                                tr("ui.back"),
                                false,
                                false,
                                c,
                                |s, w, c| {
                                    s.ui.option = 0;
                                    s.focus.focus(w, c);
                                },
                            ))
                            .child(spacer())
                            .child(choice(
                                "panel-confirm",
                                format!(
                                    "{}  {agent}  →",
                                    message("Open demo with", "进入示例 ·", "進入範例 ·")
                                ),
                                true,
                                true,
                                c,
                                AppShell::confirm,
                            )),
                    ),
            )
            .child(
                col()
                    .items_center()
                    .gap(ui(10.))
                    .child(heading(tr("ui.launch_with"), 14., c))
                    .child(dial(s, c, true)),
            ),
    )
}
