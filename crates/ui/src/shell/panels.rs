//! Workspace overlays. The full window layer owns outside clicks.
use super::{workbench::*, *};
use crate::shell::widgets::ui;
use Panel::*;
use gpui_kit::{Div, FontWeight, rgb, rgba};

pub(super) fn render(s: &AppShell, w: &Window, c: &Ctx) -> Option<AnyElement> {
    let size = w.bounds().size;
    let (width, height) = (size.width.as_f32(), size.height.as_f32());
    let mut layer = div().absolute().inset_0();
    if let Some(p) = s.ui.panel {
        let side = s.sidebar_width(w);
        let mut body = frame()
            .rounded(ui(13.))
            .bg(rgb(0x232530))
            .shadow_lg()
            .absolute()
            .p(ui(15.))
            .gap(ui(11.))
            .overflow_hidden();
        let mut dim = false;
        body = match p {
            Guide
                if matches!(s.ui.stage, setup::Stage::Choose | setup::Stage::Ready(_))
                    && s.ui.option != 2 =>
            {
                dim = true;
                onboarding::render(s, w, c)
            }
            Companion(companion::Page::Menu) => companion::main_menu(
                s,
                body.left(px(56.))
                    .top(px(title_bar::HEIGHT + 4.))
                    .w(ui(companion::MENU_WIDTH))
                    .p(ui(10.))
                    .max_h(px(height - 66.)),
                c,
            ),
            #[cfg(windows)]
            DisplayChooser(placement) => {
                dim = true;
                screens::render(placement, w, c)
            }
            PromptSearch => {
                dim = true;
                prompt_search::render(s, width, height, c)
            }
            Project => {
                let scale = s.prefs.scale.factor();
                let pane = 368. * scale;
                project(
                    s,
                    body.w(px(pane.min(width - 16.)))
                        .left(px((side + 10.).min((width - pane - 8.).max(8.))))
                        .top(px((208. * scale).min((height - 327. * scale).max(45.))))
                        .max_h(px(height - 54.)),
                    c,
                )
            }
            Wheel(i) => {
                dim = true;
                wheel(s, i, width, height, c)
            }
            Checklist => checklist(
                s,
                body.left(px(10.))
                    .bottom(ui(78.))
                    .w(ui(286.))
                    .p(ui(10.))
                    .gap(ui(5.)),
                c,
            ),
            Prompts => prompts(
                s,
                body.top(px(50.))
                    .right(px(14.))
                    .bottom(px(10.))
                    .w(px(391.))
                    .p_0()
                    .gap_0()
                    .border_color(rgb(0x426166)),
                c,
            ),
            ImagePreview(prompt, index) => {
                dim = true;
                let images = s.data.focused_session()?.attachments.images(prompt);
                let image = images.get(index)?.clone();
                let count = images.len();
                body.relative()
                    .w(px((width - 64.).min(900.)))
                    .h(px((height - 64.).min(700.)))
                    .child(header(
                        format!("{}  ·  {}/{}", tr("ui.preview"), index + 1, count),
                        c,
                    ))
                    .child(gpui_kit::img(image.clone()).w_full().flex_1().min_h_0())
                    .child(
                        row()
                            .gap(ui(8.))
                            .when(count > 1, |el| {
                                el.child(button("prev-image", "‹", false, c, move |s, _, _| {
                                    s.ui.panel =
                                        Some(ImagePreview(prompt, (index + count - 1) % count))
                                }))
                                .child(button(
                                    "next-image",
                                    "›",
                                    false,
                                    c,
                                    move |s, _, _| {
                                        s.ui.panel = Some(ImagePreview(prompt, (index + 1) % count))
                                    },
                                ))
                            })
                            .child(spacer())
                            .when(prompt.is_none(), |el| {
                                el.child(button(
                                    "remove-preview",
                                    tr("ui.remove"),
                                    false,
                                    c,
                                    move |s, w, c| s.remove_image(index, w, c),
                                ))
                            })
                            .child(button(
                                "copy-image",
                                tr("ui.copy"),
                                false,
                                c,
                                move |s, _, c| {
                                    c.write_to_clipboard(gpui_kit::ClipboardItem::new_image(
                                        &image,
                                    ));
                                    s.notice(tr("ui.copied"), c);
                                },
                            ))
                            .child(button(
                                "done-image",
                                tr("ui.done"),
                                true,
                                c,
                                AppShell::dismiss,
                            )),
                    )
            }
            Resources => resources(s, body, height, c),
            FileMenu(i) => files::menu(s, body, i, width, height, c),
            Rename => {
                dim = true;
                let session = s.data.focused_session()?;
                let project = s.data.focused_project()?;
                body.top(px(height * 0.133))
                    .left(px((width - 408.) / 2.))
                    .w(px(408.))
                    .p_0()
                    .gap_0()
                    .child(
                        col()
                            .px(ui(16.))
                            .pt(ui(14.))
                            .pb(ui(12.))
                            .gap(ui(11.))
                            .child(
                                row()
                                    .gap(ui(9.))
                                    .child(widgets::agent_tile(
                                        &session.agent,
                                        26.,
                                        session.agent.glow,
                                    ))
                                    .child(bold(tr("ui.rename_session"), 13.))
                                    .child(spacer())
                                    .child(
                                        muted(format!("{} · {}", session.agent.name, project.name))
                                            .max_w(px(172.))
                                            .truncate()
                                            .border_1()
                                            .border_color(rgb(0x444654))
                                            .rounded(ui(5.))
                                            .px(ui(8.))
                                            .py(ui(4.)),
                                    ),
                            )
                            .child(
                                div().h(ui(36.)).child(
                                    s.ui.field
                                        .as_ref()?
                                        .render()
                                        .text_size(ui(13.))
                                        .line_height(ui(31.)),
                                ),
                            )
                            .child(
                                row()
                                    .gap(ui(8.))
                                    .justify_end()
                                    .child(button(
                                        "rename-cancel",
                                        tr("ui.cancel"),
                                        false,
                                        c,
                                        AppShell::dismiss,
                                    ))
                                    .child(button(
                                        "panel-confirm",
                                        tr("ui.save"),
                                        true,
                                        c,
                                        AppShell::confirm,
                                    )),
                            ),
                    )
                    .child(
                        txt(
                            format!(
                                "↵ {}  ·  Esc {}  ·  {}",
                                tr("ui.save"),
                                tr("ui.cancel"),
                                tr("ui.leave_blank_to_reset_the_title")
                            ),
                            10.5,
                            0xbabcc6,
                        )
                        .px(ui(16.))
                        .py(ui(7.))
                        .border_t_1()
                        .border_color(rgb(0x424453)),
                    )
            }
            _ => {
                dim = true;
                let body = body
                    .when(uses_themed_dialog(p), |body| {
                        body.border_color(shell_colors(c).menu_border)
                            .bg(c.theme().background)
                    })
                    .relative()
                    .w(px(476.))
                    .max_h(px(height - 30.))
                    .p(ui(22.))
                    .gap(ui(14.));
                dialog(s, p, body, w, c)
            }
        };
        let outside = |s: &mut AppShell, _: &MouseDownEvent, w: &mut Window, c: &mut Ctx| {
            c.stop_propagation();
            if s.ui.panel == Some(Companion(companion::Page::Menu)) {
                s.dismiss(w, c)
            } else {
                s.cancel_panel(w, c)
            }
        };
        let is_main_menu = p == Companion(companion::Page::Menu);
        layer = layer
            .flex()
            .items_center()
            .justify_center()
            .when(dim, |el| el.bg(widgets::modal_veil(c)))
            .when(is_main_menu, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .on_mouse_down(MouseButton::Left, c.listener(outside))
                        .on_mouse_down(MouseButton::Right, c.listener(outside)),
                )
            })
            .when(!is_main_menu, |el| {
                el.on_mouse_down(MouseButton::Left, c.listener(outside))
                    .on_mouse_down(MouseButton::Right, c.listener(outside))
            })
            .child(
                body.id("workbench-panel")
                    .when(
                        matches!(p, Companion(companion::Page::Menu))
                            || (dim
                                && !matches!(
                                    p,
                                    Wheel(_) | ImagePreview(..) | Rename | PromptSearch
                                )),
                        |el| el.overflow_y_scroll(),
                    )
                    .test_support()
                    .when(is_main_menu, |el| el.occlude())
                    .when(!is_main_menu, |el| {
                        el.on_mouse_down(MouseButton::Left, |_, _, c| c.stop_propagation())
                            .on_mouse_down(MouseButton::Right, |_, _, c| c.stop_propagation())
                    }),
            );
        if p == Companion(companion::Page::Menu)
            && s.ui.quick_keys_open
            && let Some(keys) = companion::quick_keys(s, w, c)
        {
            layer = layer.child(keys);
        }
    }
    if let Some(message) = &s.ui.message {
        layer = layer.child(click(
            frame()
                .absolute()
                .bottom(px(28.))
                .right(px(30.))
                .bg(rgb(0x39384a))
                .px(ui(16.))
                .py(ui(10.))
                .child(bold(format!("{message}    ×"), 12.)),
            "notice",
            c,
            |s, _, _| s.ui.message = None,
        ));
    } else if s.ui.panel.is_none() {
        return None;
    }
    Some(layer.into_any_element())
}
fn header(title: impl Into<String>, c: &Ctx) -> Div {
    row().child(bold(title, 14.)).child(spacer()).child(click(
        muted("✕").p(ui(4.)),
        "panel-close",
        c,
        AppShell::cancel_panel,
    ))
}
fn input(s: &AppShell) -> Div {
    row()
        .h(ui(40.))
        .w_full()
        .px(ui(10.))
        .border_1()
        .border_color(rgb(0x9277bb))
        .rounded(ui(9.))
        .bg(rgb(0x292a38))
        .when_some(s.ui.field.as_ref(), |el, f| {
            el.child(f.render().text_size(ui(13.)))
        })
}
fn primary(title: impl Into<String>, c: &Ctx) -> AnyElement {
    click(
        row()
            .justify_center()
            .h(ui(36.))
            .w_full()
            .rounded(ui(8.))
            .bg(rgb(0xc9a7f8))
            .child(txt(title, 13., 0x222131).font_weight(FontWeight::BOLD)),
        "panel-confirm",
        c,
        AppShell::confirm,
    )
}
fn agents(s: &AppShell, c: &Ctx) -> Div {
    let review = s.ui.panel == Some(Review);
    let flow = matches!(s.ui.panel, Some(Review | Handoff));
    row().gap(ui(5.)).flex_wrap().children(
        s.data
            .agents
            .iter()
            .enumerate()
            .filter(|(i, _)| !flow || s.targets(review).any(|target| target == *i))
            .map(|(i, a)| {
                let active = s.ui.agent == i;
                let enabled = s.ui.installed[i];
                let card = col()
                    .flex_1()
                    .min_w(ui(48.))
                    .items_center()
                    .justify_center()
                    .gap(ui(4.))
                    .h(ui(50.))
                    .rounded(ui(8.))
                    .border_1()
                    .border_color(rgba(0xffffff19))
                    .when(active, |el| {
                        el.border_color(rgb(0xb891e5)).bg(rgba(0xc9a7f82e))
                    })
                    .child(widgets::agent_mark(a, 16.))
                    .child(txt(widgets::agent_short_name(a), 10., 0xdddded));
                if !enabled && s.ui.panel == Some(Guide) {
                    return interactive(
                        card.opacity(0.55),
                        ("guide-install", i),
                        c,
                        Some(tr("ui.install").into()),
                        move |s, w, c| {
                            s.ui.option = 0;
                            s.ui.stage = setup::Stage::Confirm(i);
                            s.focus.focus(w, c);
                        },
                    );
                }
                if !enabled {
                    return card.opacity(0.35).into_any_element();
                }
                click(card, ("choose-agent", i), c, move |s, _, _| s.ui.agent = i)
            }),
    )
}
fn project(s: &AppShell, body: Div, c: &Ctx) -> Div {
    let open = s.ui.option == 3;
    let title = if open {
        tr("ui.open_project")
    } else {
        tr("ui.new_project")
    };
    let short = widgets::agent_short_name(&s.data.agents[s.ui.agent]);
    let colors = shell_colors(c);
    let theme = c.theme();
    let caption = |value: &str| widgets::label(value, 11., FontWeight::NORMAL, colors.menu_icon);
    let control = |value: &str, active| {
        row()
            .h(ui(24.))
            .gap(ui(4.))
            .px(ui(7.))
            .rounded(ui(6.))
            .bg(if active {
                theme.primary.opacity(0.13)
            } else {
                colors.kbd_fill
            })
            .child(widgets::label(value, 11., FontWeight::MEDIUM, colors.menu_text).truncate())
    };
    body.bg(colors.menu_fill)
        .border_color(colors.menu_border)
        .gap(ui(10.))
        .child(
            row()
                .gap(ui(8.))
                .child(widgets::label(
                    title,
                    13.,
                    FontWeight::SEMIBOLD,
                    colors.menu_text,
                ))
                .child(spacer())
                .child(click(
                    widgets::label(
                        if open {
                            tr("ui.new_project")
                        } else {
                            tr("ui.open_folder")
                        },
                        11.5,
                        FontWeight::MEDIUM,
                        theme.primary,
                    )
                    .truncate(),
                    "open-existing",
                    c,
                    move |s, w, c| {
                        if cfg!(windows) && !open {
                            s.choose_project_directory(w, c);
                            return;
                        }
                        s.ui.option = if open { 0 } else { 3 };
                        s.ui.expanded = None;
                        s.ui.project_path_ready = false;
                        if let Some(field) = &s.ui.field {
                            field.input.update(c, |i, c| {
                                i.set_placeholder(
                                    if open {
                                        tr("ui.project_name_e_g_my_app")
                                    } else {
                                        tr("terminal.directory")
                                    },
                                    w,
                                    c,
                                );
                                i.focus(w, c);
                                i.select_all(w, c)
                            });
                        }
                    },
                )),
        )
        .when(!s.ui.project_path_ready, |el| {
            el.child(
                row()
                    .h(ui(40.))
                    .w_full()
                    .px(ui(10.))
                    .gap(ui(7.))
                    .bg(theme.background)
                    .rounded(ui(9.))
                    .border_1()
                    .border_color(theme.primary.opacity(0.55))
                    .child(widgets::label("▱", 13., FontWeight::MEDIUM, theme.primary))
                    .when_some(s.ui.field.as_ref(), |el, f| {
                        el.child(f.render().text_size(ui(13.)))
                    }),
            )
        })
        .when(s.ui.project_path_ready, |el| {
            let path = s.ui.field.as_ref().map(|f| f.text(c)).unwrap_or_default();
            el.child(
                row()
                    .id("project-folder-ready")
                    .aria_label(path.trim().to_owned())
                    .test_support()
                    .h(ui(52.))
                    .w_full()
                    .gap(ui(7.))
                    .px(ui(10.))
                    .bg(colors.kbd_fill)
                    .rounded(ui(9.))
                    .border_1()
                    .border_color(colors.menu_rule)
                    .child(widgets::label("▱", 15., FontWeight::MEDIUM, theme.primary))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                widgets::label(
                                    path.trim_end_matches(['/', '\\'])
                                        .rsplit(['/', '\\'])
                                        .next()
                                        .unwrap_or(""),
                                    13.,
                                    FontWeight::SEMIBOLD,
                                    colors.menu_text,
                                )
                                .truncate(),
                            )
                            .child(caption(path.trim()).truncate()),
                    )
                    .child(click(
                        control(
                            if Locale::current() == Locale::ZhCn {
                                "更换…"
                            } else {
                                "Change…"
                            },
                            false,
                        ),
                        "project-change-folder",
                        c,
                        |s, w, c| {
                            if cfg!(windows) {
                                s.choose_project_directory(w, c);
                                return;
                            }
                            s.ui.project_path_ready = false;
                            if let Some(field) = &s.ui.field {
                                field.input.update(c, |i, c| {
                                    i.focus(w, c);
                                    i.select_all(w, c);
                                });
                            }
                        },
                    )),
            )
        })
        .when(!open, |v| {
            v.child(
                row()
                    .gap(ui(6.))
                    .child(caption(tr("ui.location")))
                    .child(click(
                        control(
                            &format!("{}  ﹀", locations()[s.ui.option]),
                            s.ui.expanded.is_some(),
                        ),
                        "locations",
                        c,
                        |s, _, _| {
                            s.ui.expanded = if s.ui.expanded.is_none() {
                                Some(0)
                            } else {
                                None
                            }
                        },
                    )),
            )
        })
        .when(open && !s.ui.project_path_ready, |v| {
            v.child(caption(tr("ui.enter_a_folder_path_or_select")))
                .child(row().flex_wrap().gap(ui(5.)).children(
                    s.data.projects.iter().enumerate().take(3).map(|(i, p)| {
                        click(
                            control(&p.name, false),
                            ("recent-project", i),
                            c,
                            move |s, w, c| {
                                let path = s.data.projects[i].path.clone();
                                if let Some(field) = &s.ui.field {
                                    field
                                        .input
                                        .update(c, |input, c| input.set_value(path, w, c));
                                }
                                s.confirm(w, c);
                            },
                        )
                    }),
                ))
        })
        .when(!open && s.ui.expanded.is_some(), |v| {
            v.child(
                row()
                    .gap(ui(4.))
                    .flex_wrap()
                    .children(locations().iter().enumerate().map(|(i, &path)| {
                        click(
                            control(path, s.ui.option == i),
                            ("location", i),
                            c,
                            move |s, _, _| {
                                s.ui.option = i;
                                s.ui.expanded = None
                            },
                        )
                    })),
            )
        })
        .child(caption(tr("ui.launch_with")))
        .child(
            col()
                .id("project-tools")
                .test_support()
                .gap(ui(5.))
                .children(s.data.agents.chunks(5).enumerate().map(|(line, tools)| {
                    row()
                        .w_full()
                        .gap(ui(5.))
                        .children(tools.iter().enumerate().map(|(slot, a)| {
                            let i = line * 5 + slot;
                            let active = s.ui.agent == i;
                            let enabled = s.ui.installed[i];
                            let card = col()
                                .min_w_0()
                                .flex_1()
                                .h(ui(44.))
                                .items_center()
                                .justify_center()
                                .gap(ui(2.))
                                .rounded(ui(8.))
                                .border_1()
                                .border_color(if active {
                                    theme.primary
                                } else {
                                    colors.menu_rule
                                })
                                .bg(if active {
                                    theme.primary.opacity(0.13)
                                } else {
                                    colors.kbd_fill
                                })
                                .opacity(if enabled { 1. } else { 0.42 })
                                .child(widgets::agent_mark(a, 16.))
                                .child(
                                    widgets::label(
                                        widgets::agent_short_name(a),
                                        10.,
                                        FontWeight::NORMAL,
                                        colors.menu_text,
                                    )
                                    .truncate(),
                                );
                            if enabled {
                                interactive(
                                    card,
                                    ("choose-agent", i),
                                    c,
                                    Some(a.name.clone()),
                                    move |s, _, _| s.ui.agent = i,
                                )
                            } else {
                                card.id(("project-agent-unavailable", i))
                                    .test_support()
                                    .aria_label(a.name.clone())
                                    .into_any_element()
                            }
                        }))
                })),
        )
        .child(click(
            row()
                .w_full()
                .h(ui(36.))
                .justify_center()
                .rounded(ui(8.))
                .bg(theme.primary)
                .child(
                    widgets::label(
                        &match (Locale::current(), open && !s.ui.project_path_ready) {
                            (Locale::ZhCn, true) => "选定文件夹  ↵".into(),
                            (Locale::ZhCn, false) => {
                                format!(
                                    "{}并用 {short} 开始  ↵",
                                    if open { "打开" } else { "创建" }
                                )
                            }
                            (_, true) => "Select folder  ↵".into(),
                            (_, false) => format!("{title} · {short}  ↵"),
                        },
                        13.,
                        FontWeight::SEMIBOLD,
                        theme.primary_foreground,
                    )
                    .truncate(),
                ),
            "panel-confirm",
            c,
            AppShell::confirm,
        ))
}
fn wheel(s: &AppShell, i: usize, width: f32, height: f32, c: &Ctx) -> Div {
    let (x, y) = s.ui.anchor;
    let radius = 125. * s.prefs.scale.factor();
    let p = &s.data.projects[i];
    row()
        .absolute()
        .left(px(x.clamp(radius + 5., width - radius - 5.) - radius))
        .top(px(y.clamp(radius + 5., height - radius - 5.) - radius))
        .size(ui(250.))
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(rgb(0x3a3a4c))
        .bg(rgba(0x181923dd))
        .shadow_lg()
        .child(
            row()
                .size(ui(180.))
                .justify_center()
                .rounded_full()
                .bg(rgb(0x23232f))
                .child(click(
                    col()
                        .items_center()
                        .justify_center()
                        .size(ui(96.))
                        .rounded_full()
                        .bg(rgb(0x151520))
                        .gap(ui(5.))
                        .child(bold(&p.name, 12.).max_w(px(84.)).truncate())
                        .child(muted("⊗")),
                    "wheel-close",
                    c,
                    AppShell::dismiss,
                )),
        )
        .children(s.data.agents.iter().enumerate().map(|(j, a)| {
            let angle = j as f32 * std::f32::consts::TAU / s.data.agents.len().max(1) as f32;
            let installed = s.ui.installed[j];
            click(
                row()
                    .absolute()
                    .left(ui(102. + angle.sin() * 90.))
                    .top(ui(102. - angle.cos() * 90.))
                    .justify_center()
                    .size(ui(44.))
                    .rounded_full()
                    .bg(rgb(0x191923))
                    .border_1()
                    .border_color(a.glow.opacity(0.55))
                    .child(widgets::agent_mark(a, 18.))
                    .child(
                        div()
                            .absolute()
                            .right(px(4.))
                            .bottom(px(4.))
                            .size(ui(6.))
                            .rounded_full()
                            .bg(rgb(if installed { 0x5de7a8 } else { 0x777788 })),
                    ),
                ("wheel-agent", j),
                c,
                move |s, w, c| {
                    if s.ui.accounts.iter().any(|p| p.tool == j) {
                        s.show(PickAccount(i, j), w, c)
                    } else if installed {
                        s.launch(i, j, c)
                    } else {
                        s.show(Guide, w, c);
                        s.request_install(j);
                        s.guide_path(s.data.projects[i].path.clone(), w, c);
                        s.focus.focus(w, c)
                    }
                },
            )
        }))
}
fn checklist(s: &AppShell, body: Div, c: &Ctx) -> Div {
    body.child(
        row()
            .h(ui(28.))
            .child(txt("✧", 15., 0xc9a7f8).mr(ui(6.)))
            .child(bold(tr("ui.explore_onerust"), 12.))
            .child(spacer())
            .child(click(
                muted(tr("ui.dismiss")),
                "hide-checklist",
                c,
                |s, w, c| {
                    s.ui.hidden = true;
                    s.dismiss(w, c)
                },
            )),
    )
    .children(
        [
            (tr("ui.send_a_task"), tr("ui.type_in_the_terminal")),
            (
                tr("ui.preview_project_files"),
                tr("ui.browse_files_and_changes"),
            ),
            (
                tr("ui.run_a_second_session"),
                tr("ui.choose_a_tool_on_the_wheel"),
            ),
            (tr("ui.ask_for_a_review"), tr("ui.choose_another_agent")),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (title, sub))| {
            let done = s.ui.steps[i];
            click(
                row()
                    .gap(ui(9.))
                    .px(ui(10.))
                    .h(ui(52.))
                    .rounded(ui(8.))
                    .bg(if done {
                        rgba(0x4ce99a15)
                    } else {
                        rgba(0xffffff03)
                    })
                    .child(
                        row()
                            .justify_center()
                            .size(ui(15.))
                            .flex_shrink_0()
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(if done { 0x58ed9b } else { 0x424657 }))
                            .when(done, |el| {
                                el.bg(rgb(0x58ed9b)).child(txt("✓", 11., 0x162d23))
                            }),
                    )
                    .child(col().gap(ui(4.)).child(bold(title, 12.)).child(muted(sub))),
                ("step", i),
                c,
                move |s, w, c| {
                    s.dismiss(w, c);
                    let p = s.data.focused.0;
                    if s.data.focused_session().is_none() {
                        s.show(Project, w, c);
                        return;
                    }
                    match i {
                        0 => {
                            s.navigate(Route::Workspace, c);
                            let session = &mut s.data.projects[p].sessions[s.data.focused.1];
                            if session.agent.name != "Shell" {
                                session.show_starters = true;
                                s.ui.terminal_scroll.scroll_to_bottom();
                            }
                            if let Some(f) = &s.ui.terminal {
                                f.input.update(c, |i, c| i.focus(w, c))
                            }
                        }
                        1 => s.files(p, c),
                        2 => {
                            s.ui.anchor = (s.sidebar_width(w) - 56., 220.);
                            s.show(Wheel(p), w, c)
                        }
                        _ => s.show(Review, w, c),
                    }
                },
            )
        }),
    )
}
fn resources(s: &AppShell, body: Div, height: f32, c: &Ctx) -> Div {
    let load = &s.data.system;
    let card = || {
        frame()
            .flex_1()
            .h(ui(73.))
            .rounded(ui(8.))
            .bg(rgb(0x2c2d38))
            .p(ui(9.))
            .justify_between()
    };
    let cpu = card()
        .child(
            row()
                .child(muted("CPU"))
                .child(spacer())
                .child(bold(format!("{:.1}%", load.cpu_percent as f32), 14.)),
        )
        .child(
            row()
                .h(ui(26.))
                .items_end()
                .children(load.cpu_history.iter().map(|v| {
                    div()
                        .flex_1()
                        .h(px(4. + v * 27.))
                        .bg(rgba(0xcaa8ff44))
                        .border_t_2()
                        .border_color(rgb(0xcaa8ff))
                })),
        );
    let memory = card()
        .child(
            row()
                .child(muted(tr("ui.memory")))
                .child(spacer())
                .child(muted("16 GB")),
        )
        .child(bold(format!("{:.1} GB", load.memory_gb), 14.))
        .child(
            div().h(ui(5.)).rounded_full().bg(rgb(0x42434d)).child(
                div()
                    .h_full()
                    .rounded_full()
                    .w(gpui_kit::relative((load.memory_gb / 16.).clamp(0., 1.)))
                    .bg(rgb(0xf5fa93)),
            ),
        );
    let sessions = s
        .data
        .projects
        .iter()
        .enumerate()
        .flat_map(|(pi, p)| {
            p.sessions
                .iter()
                .enumerate()
                .map(move |(si, item)| (pi, si, p, item))
        })
        .filter(|(_, _, _, item)| item.status != SessionStatus::Stopped);
    let mut entries = sessions.collect::<Vec<_>>();
    entries.sort_by_key(|(pi, si, _, _)| (*pi, *si) != s.data.focused);
    body.right(px(14.))
        .top(px(46.))
        .w(px(332.))
        .p_0()
        .gap_0()
        .rounded(ui(11.))
        .bg(rgba(0x212530fa))
        .child(
            row()
                .h(ui(40.))
                .px(ui(13.))
                .border_b_1()
                .border_color(rgb(0x3b3e4b))
                .child(bold(tr("ui.resources_agents"), 12.))
                .child(spacer())
                .child(muted("↑17.7K/s  ↓42.5K/s")),
        )
        .child(
            row()
                .gap(ui(8.))
                .mx(ui(13.))
                .mt(ui(10.))
                .child(cpu)
                .child(memory),
        )
        .child(
            muted(tr("ui.active_sessions_click_to_focus"))
                .mx(ui(15.))
                .my(ui(10.)),
        )
        .child(
            col()
                .id("process-list")
                .overflow_y_scroll()
                .max_h(px(height - 275.))
                .mx(ui(13.))
                .mb(ui(8.))
                .when(entries.is_empty(), |v| {
                    v.child(muted(tr("ui.no_active_sessions")))
                })
                .children(entries.iter().map(|&(pi, si, p, item)| {
                    let mem = if item.agent.name == "Shell" {
                        "672 KB"
                    } else {
                        "34 MB"
                    };
                    click(
                        row()
                            .h(ui(33.))
                            .flex_shrink_0()
                            .rounded(ui(6.))
                            .px(ui(8.))
                            .gap(ui(8.))
                            .child(widgets::agent_mark(&item.agent, 13.))
                            .child(
                                txt(format!("{} · {}", item.agent.name, p.name), 12., 0xf0f1f4)
                                    .flex_1()
                                    .min_w_0()
                                    .truncate(),
                            )
                            .child(muted(format!(
                                "{}%  ·  {mem}",
                                if item.status == SessionStatus::Running {
                                    "5.3"
                                } else {
                                    "0.0"
                                }
                            ))),
                        ("process", item.id),
                        c,
                        move |s, _, c| s.select((pi, si), c),
                    )
                })),
        )
        .child(
            muted(tr("ui.preview_sessions_in_this_window"))
                .border_t_1()
                .border_color(rgb(0x3b3e4b))
                .px(ui(13.))
                .py(ui(8.)),
        )
}
fn prompts(s: &AppShell, body: Div, c: &Ctx) -> Div {
    let Some(current) = s.data.focused_session() else {
        return body.child(header("Prompts", c));
    };
    let n = current.prompts.len();
    let colors = shell_colors(c);
    body.bg(colors.palette_fill)
        .border_color(colors.menu_border)
        .child(
            col()
                .p(ui(14.))
                .gap(ui(7.))
                .bg(colors.kbd_fill)
                .border_b_1()
                .border_color(colors.menu_rule)
                .child(
                    row()
                        .gap(ui(10.))
                        .child(widgets::icon(
                            gpui_kit::assets::IconName::RotateCcwClock,
                            13.,
                            colors.menu_icon,
                        ))
                        .child(click(
                            surface_title(c, format!("{}  ⌄", tr("menu.history")), 13.),
                            "history-list",
                            c,
                            |s, w, c| s.show(HistoryList, w, c),
                        ))
                        .child(
                            surface_caption(c, n.to_string())
                                .rounded_full()
                                .px(ui(7.))
                                .py(ui(2.))
                                .bg(colors.kbd_fill),
                        )
                        .child(spacer())
                        .child(click(
                            surface_caption(c, "↻"),
                            "refresh-prompts",
                            c,
                            |s, _, c| {
                                s.ui.expanded = None;
                                s.notice(tr("ui.sample_detection_refreshed"), c)
                            },
                        ))
                        .child(click(
                            surface_caption(c, "✕"),
                            "close-prompts",
                            c,
                            AppShell::dismiss,
                        )),
                )
                .child(
                    row()
                        .child(surface_caption(
                            c,
                            format!("●  {}  ·  {}", current.agent.name, tr("ui.current_session")),
                        ))
                        .child(spacer())
                        .child(surface_button(
                            "session-id",
                            format!("ID  #{}  ⧉", current.id + 1),
                            false,
                            c,
                            |s, _, c| {
                                if let Some(item) = s.data.focused_session() {
                                    copy((item.id + 1).to_string(), c);
                                    s.notice(tr("ui.copied"), c)
                                }
                            },
                        )),
                ),
        )
        .child(
            col()
                .id("prompt-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(ui(20.))
                .gap(ui(9.))
                .when(n == 0, |v| {
                    v.child(surface_caption(c, tr("ui.no_prompts_in_this_session_yet")).mt(ui(14.)))
                })
                .children(current.prompts.iter().enumerate().rev().map(|(i, v)| {
                    let text = v.clone();
                    let expanded = s.ui.expanded == Some(i);
                    surface_frame(c)
                        .bg(colors.kbd_fill)
                        .group("prompt-row")
                        .p(ui(10.))
                        .gap(ui(6.))
                        .child(click(
                            surface_ink(v, 13., c.theme().foreground)
                                .when(!expanded, |el| el.truncate()),
                            ("prompt", i),
                            c,
                            move |s, _, _| s.ui.expanded = (!expanded).then_some(i),
                        ))
                        .child(
                            row()
                                .when(!expanded, |v| {
                                    v.opacity(0.).group_hover("prompt-row", |el| el.opacity(1.))
                                })
                                .gap(ui(6.))
                                .child(surface_caption(c, format!("#{}", i + 1)))
                                .child(spacer())
                                .child(surface_button(
                                    ("reuse", i),
                                    tr("ui.reuse"),
                                    false,
                                    c,
                                    move |s, w, c| {
                                        if s.data.focused_session().is_some_and(|item| {
                                            !item.draft.is_empty()
                                                || !item.attachments.pending.is_empty()
                                        }) {
                                            s.show(Panel::ReplacePrompt(i), w, c)
                                        } else {
                                            s.reuse_prompt(i, false, w, c)
                                        }
                                    },
                                ))
                                .child(surface_button(
                                    ("copy", i),
                                    tr("ui.copy"),
                                    false,
                                    c,
                                    move |s, _, c| {
                                        copy(text.clone(), c);
                                        s.notice(tr("ui.copied"), c)
                                    },
                                )),
                        )
                })),
        )
        .child(
            row()
                .h(ui(28.))
                .px(ui(14.))
                .border_t_1()
                .border_color(colors.menu_rule)
                .child(surface_caption(
                    c,
                    format!(
                        "{} {n}  ·  {}",
                        tr("ui.total"),
                        tr("ui.expand_hover_to_reuse_or_copy")
                    ),
                ))
                .child(spacer())
                .child(surface_caption(c, shortcuts::HISTORY_KEY)),
        )
}
fn uses_themed_dialog(p: Panel) -> bool {
    matches!(
        p,
        Pricing
            | Companion(
                companion::Page::WeChat
                    | companion::Page::Ip
                    | companion::Page::Logs
                    | companion::Page::Notifications
            )
    )
}
fn dialog(s: &AppShell, p: Panel, body: Div, w: &Window, c: &Ctx) -> Div {
    let title = match p {
        Companion(page) => page.title(),
        ReplacePrompt(_) => tr("companion.replace"),
        DiscardEdit(_) => tr("ui.discard_unsaved_changes"),
        Link => tr("ui.external_link"),
        Paste => tr("ui.paste_multiple_lines"),
        Mode => tr("terminal.mode"),
        ClearHistory => tr("history.confirm"),
        Shortcuts => tr("ui.keyboard_shortcuts"),

        Review => tr("ui.independent_review"),
        Handoff => tr("ui.continue_in_a_new_session"),
        Timeline => tr("flow.timeline"),
        Document => continuation::document_title(s),
        Guide => tr("ui.welcome_to_onerust"),

        Recent => tr("ui.recent_projects_and_sessions"),
        PickAccount(..) => tr("ui.choose_account"),
        Connection(_) => tr("ui.setup_and_backups"),
        Diagnostics => tr("ui.diagnostics"),
        Update => tr("ui.check_for_updates"),
        HistoryList => tr("menu.history"),
        Pricing => tr("extra.coverage"),
        FileInfo => tr("ui.preview"),
        DropBlocked => tr("extra.blocked"),
        Samples => tr("extra.samples"),
        _ => unreachable!(),
    };
    let heading = if uses_themed_dialog(p) {
        row()
            .child(surface_title(c, title, 14.))
            .child(spacer())
            .child(click(
                surface_caption(c, "\u{00d7}").p(ui(4.)),
                "panel-close",
                c,
                AppShell::cancel_panel,
            ))
    } else {
        header(title, c)
    };
    let body = body.child(heading);
    match p {
        ReplacePrompt(index) => body.child(
            row()
                .gap(ui(8.))
                .justify_end()
                .child(button(
                    "reuse-cancel",
                    tr("ui.cancel"),
                    false,
                    c,
                    AppShell::cancel_panel,
                ))
                .child(button(
                    "reuse-replace",
                    tr("companion.overwrite"),
                    false,
                    c,
                    move |s, w, c| s.reuse_prompt(index, false, w, c),
                ))
                .child(button(
                    "reuse-append",
                    tr("companion.append"),
                    true,
                    c,
                    move |s, w, c| s.reuse_prompt(index, true, w, c),
                )),
        ),
        Companion(page) => companion::render(page, s, body, c),
        HistoryList => details::history(s, body, c),
        Pricing => details::pricing(body, c),
        FileInfo => files::info(s, body, c),
        DropBlocked => details::blocked(s, body, c),
        Samples => details::samples(s, body, c),
        ClearHistory => body.child(muted(tr("history.clear_hint"))).child(
            row()
                .gap(ui(9.))
                .justify_end()
                .child(button(
                    "cancel-clear",
                    tr("ui.cancel"),
                    false,
                    c,
                    AppShell::dismiss,
                ))
                .child(button(
                    "panel-confirm",
                    tr("history.clear"),
                    true,
                    c,
                    AppShell::confirm,
                )),
        ),
        Mode => body.children(MODES.into_iter().enumerate().map(|(i, label)| {
            button(
                ("agent-mode", i),
                label,
                s.data
                    .focused_session()
                    .is_some_and(|session| session.mode == i),
                c,
                move |s, w, c| {
                    let (p, j) = s.data.focused;
                    s.ui.selection.clear();
                    s.data.projects[p].sessions[j].mode = i;
                    if let Some(find) = &mut s.ui.find {
                        find.invalidate()
                    }
                    s.dismiss(w, c)
                },
            )
        })),
        DiscardEdit(exit) => body
            .child(muted(tr("ui.readme_md_has_unsaved_changes_discarding")))
            .child(
                row()
                    .gap(ui(9.))
                    .child(button(
                        "stay-edit",
                        tr("ui.keep_editing"),
                        false,
                        c,
                        AppShell::dismiss,
                    ))
                    .child(spacer())
                    .child(button(
                        "discard-edit",
                        tr("ui.discard"),
                        false,
                        c,
                        move |s, w, c| files::finish(s, false, exit, w, c),
                    ))
                    .child(button(
                        "save-leave",
                        tr("ui.save"),
                        true,
                        c,
                        move |s, w, c| files::finish(s, true, exit, w, c),
                    )),
            ),
        Link => body
            .child(
                col()
                    .id("link-list")
                    .max_h(px(262.))
                    .overflow_y_scroll()
                    .gap(ui(6.))
                    .children(s.ui.links.iter().enumerate().map(|(i, url)| {
                        let multiple = s.ui.links.len() > 1;
                        let item = frame()
                            .flex_shrink_0()
                            .p(ui(12.))
                            .gap(ui(4.))
                            .when(multiple, |el| {
                                el.child(muted(format!(
                                    "{}  {}",
                                    if s.ui.option == i { "●" } else { "○" },
                                    i + 1
                                )))
                            })
                            .when(multiple && s.ui.option == i, |el| {
                                el.border_color(rgb(0xb891e5)).bg(rgba(0xc9a7f81a))
                            })
                            .child(txt(url, 13., 0x9acdfa).whitespace_normal());
                        if multiple {
                            click(item, ("link-choice", i), c, move |s, _, _| s.ui.option = i)
                        } else {
                            item.into_any_element()
                        }
                    })),
            )
            .child(muted(tr("ui.preview_only_copy_the_address_without")))
            .child(
                row()
                    .gap(ui(8.))
                    .child(spacer())
                    .child(button(
                        "link-cancel",
                        tr("ui.cancel"),
                        false,
                        c,
                        AppShell::dismiss,
                    ))
                    .child(button(
                        "link-copy",
                        tr("ui.copy_link"),
                        true,
                        c,
                        |s, w, c| {
                            if let Some(url) = s.ui.links.get(s.ui.option) {
                                copy(url.clone(), c)
                            }
                            s.dismiss(w, c)
                        },
                    )),
            ),
        Paste => body
            .child(muted(tr("ui.insert_as_draft_only")))
            .child(
                frame()
                    .id("paste-preview")
                    .test_support()
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .p(ui(12.))
                    .child(txt(&s.ui.paste, 13., 0xcacbda)),
            )
            .child(primary(tr("ui.paste"), c)),
        Shortcuts => body.children(
            [
                (palette::PALETTE_KEY, tr("ui.commands")),
                (shortcuts::WINDOW_KEY, tr("ui.new_window")),
                (shortcuts::SHELL_KEY, tr("ui.new_shell")),
                (shortcuts::FILES_KEY, tr("ui.project_files")),
                (shortcuts::HISTORY_KEY, tr("menu.history")),
                (shortcuts::DASHBOARD_KEY, tr("ui.dashboard")),
                (shortcuts::OVERVIEW_KEY, tr("matrix.command")),
                (
                    shortcuts::key("⌘ ↑ / ↓", "Ctrl+↑ / ↓"),
                    tr("ui.switch_session"),
                ),
                (shortcuts::PREVIOUS_KEY, tr("menu.previous_session")),
                (
                    shortcuts::key("⌘ W / ⇧⌘ T", "Ctrl+W / Ctrl+Shift+T"),
                    tr("ui.close_restore"),
                ),
                (shortcuts::FIND_KEY, tr("menu.find")),
                (
                    shortcuts::key("⌘ + / − / 0", "Ctrl++ / − / 0"),
                    tr("ui.terminal_zoom"),
                ),
                (shortcuts::SETTINGS_KEY, tr("ui.settings")),
            ]
            .into_iter()
            .chain([
                (shortcuts::SIDEBAR_KEY, tr("ui.toggle_sidebar")),
                (shortcuts::key("⌘Q", "Ctrl+Q"), tr("ui.quit_onerust")),
            ])
            .chain(cfg!(windows).then_some(("Ctrl+Shift+R", tr("ui.rename_session"))))
            .chain(
                cfg!(windows).then_some((shortcuts::PROMPT_SEARCH_KEY, tr("prompt_search.title"))),
            )
            .chain(
                cfg!(windows).then_some((shortcuts::UNREAD_KEY, tr("prompt_search.mark_unread"))),
            )
            .map(|(key, text)| {
                row()
                    .child(muted(text))
                    .child(spacer())
                    .child(bold(key, 12.))
            }),
        ),
        Review | Handoff => flow_form(s, body, p == Review, c),
        Document => continuation::document(s, body, c),
        Guide
            if matches!(
                s.ui.stage,
                setup::Stage::Status(_)
                    | setup::Stage::Switch(_, _)
                    | setup::Stage::Confirm(_)
                    | setup::Stage::Installing(_)
                    | setup::Stage::ConfirmLeave(_)
                    | setup::Stage::Failed(_)
            ) =>
        {
            setup::progress(s, body, c)
        }
        Guide if s.ui.option == 2 => body
            .child(bold(tr("extra.zero"), 15.))
            .child(muted(tr("guide.confirm_note")))
            .children(
                s.data
                    .agents
                    .iter()
                    .take(placeholder::SHELL)
                    .enumerate()
                    .map(|(i, a)| {
                        button(
                            ("first-tool", i),
                            format!("{} · {}", a.name, tr("ui.simulate_install")),
                            false,
                            c,
                            move |s, _, _| s.request_install(i),
                        )
                    }),
            )
            .child(button(
                "only-shell",
                tr("guide.shell"),
                true,
                c,
                |s, w, c| {
                    s.ui.option = 0;
                    s.ui.agent = placeholder::SHELL;
                    s.confirm(w, c)
                },
            )),
        Guide => onboarding::render(s, w, c),
        Timeline => continuation::timeline(s, body, c),
        Recent => body
            .children(super::windows::list(c))
            .children(s.data.projects.iter().enumerate().take(5).map(|(i, p)| {
                button(("recent", i), &p.path, false, c, move |s, _, c| {
                    if s.data.projects[i].sessions.is_empty() {
                        s.files(i, c)
                    } else {
                        s.select((i, 0), c)
                    }
                })
            }))
            .when(!s.ui.closed.is_empty(), |el| {
                el.child(button(
                    "restore",
                    tr("ui.restore_last_session"),
                    true,
                    c,
                    |s, _, c| s.restore(c),
                ))
                .child(button(
                    "clear",
                    tr("ui.clear_closed_sessions"),
                    false,
                    c,
                    |s, w, c| s.show(ClearHistory, w, c),
                ))
            }),
        PickAccount(pi, agent) => body
            .child(bold(&s.data.agents[agent].name, 14.))
            .child(button(
                "default-account",
                tr("ui.default_account"),
                false,
                c,
                move |s, _, c| s.launch(pi, agent, c),
            ))
            .children(
                s.ui.accounts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.tool == agent)
                    .map(|(i, profile)| {
                        button(
                            ("account", i),
                            profile.display(),
                            false,
                            c,
                            move |s, _, c| {
                                s.launch(pi, agent, c);
                                let index = s.data.focused.1;
                                s.data.projects[pi].sessions[index].account =
                                    Some(s.ui.accounts[i].display().to_owned());
                            },
                        )
                    }),
            )
            .child(button(
                "add-account",
                tr("ui.add_account"),
                false,
                c,
                move |s, w, c| s.open_account(agent, w, c),
            )),
        Connection(i) => body
            .child(bold(&s.data.agents[i].name, 14.))
            .child(
                row().gap(ui(6.)).children(
                    [tr("ui.status"), tr("ui.configuration"), tr("ui.backups")]
                        .into_iter()
                        .enumerate()
                        .map(|(j, t)| {
                            button(("connection", j), t, s.ui.option == j, c, move |s, _, _| {
                                s.ui.option = j
                            })
                        }),
                ),
            )
            .child(
                frame()
                    .p(ui(14.))
                    .gap(ui(8.))
                    .child(muted(match s.ui.option {
                        1 => format!(
                            "{}/profiles/{}",
                            placeholder::DATA_DIR,
                            s.data.agents[i].name
                        ),
                        2 if s.ui.backups[i] > 0 => format!(
                            "{}  ·  {}",
                            tr("ui.configuration_snapshots"),
                            s.ui.backups[i]
                        ),
                        2 => tr("ui.no_backups_local_configuration_unchanged").into(),
                        _ if !s.ui.synced[i] => tr("guide.unlinked").into(),
                        _ => tr("ui.status_sync_enabled_local_preview").into(),
                    })),
            )
            .when(s.ui.option == 0, |el| {
                el.child(button(
                    "setup-repair",
                    tr("ui.back_up_and_simulate_repair"),
                    true,
                    c,
                    move |s, _, _| {
                        s.ui.backups[i] += 1;
                        s.ui.synced[i] = true;
                        s.ui.option = 2
                    },
                ))
            })
            .child(button(
                "setup-done",
                tr("ui.done"),
                true,
                c,
                AppShell::dismiss,
            )),
        Diagnostics => body
            .child(button(
                "samples",
                tr("extra.samples"),
                false,
                c,
                |s, w, c| s.show(Samples, w, c),
            ))
            .child(muted(placeholder::DATA_DIR))
            .children(
                ["OneRust-01.log", "OneRust-02.log"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, name)| {
                        button(
                            ("log", i),
                            name,
                            s.ui.expanded == Some(i),
                            c,
                            move |s, _, _| s.ui.expanded = Some(i),
                        )
                    }),
            )
            .when(s.ui.expanded.is_some(), |el| {
                el.child(
                    frame()
                        .p(ui(10.))
                        .gap(ui(8.))
                        .child(muted(if s.ui.expanded == Some(0) {
                            tr("terminal.diagnostics_ok")
                        } else {
                            tr("terminal.diagnostics_error")
                        }))
                        .child(muted(format!(
                            "OneRust v{} · {}",
                            env!("CARGO_PKG_VERSION"),
                            std::env::consts::ARCH
                        ))),
                )
            }),
        Update => details::updates(s, body, c),
        _ => unreachable!(),
    }
}

fn flow_form(s: &AppShell, body: Div, review: bool, c: &Ctx) -> Div {
    let Some(src) = s.data.focused_session() else {
        return body;
    };
    let title = src.title.as_deref().unwrap_or(&src.agent.name);
    let sub = if review {
        tr("ui.plan_first")
    } else {
        tr("ui.target_agent_keep_original_session")
    };
    body.child(
        row()
            .gap(ui(7.))
            .child(widgets::agent_mark(&src.agent, 16.))
            .child(bold(title, 12.5).min_w_0().truncate())
            .child(muted(format!("·  {sub}")).flex_shrink_0()),
    )
    .child(
        col()
            .gap(ui(6.))
            .child(muted(if review {
                tr("flow.reviewer")
            } else {
                tr("flow.target")
            }))
            .child(agents(s, c)),
    )
    .when(review, |el| {
        el.child(
            col().gap(ui(6.)).child(muted(tr("flow.scope"))).child(
                row().gap(ui(6.)).children(
                    [tr("ui.recent_changes"), tr("ui.entire_session")]
                        .into_iter()
                        .enumerate()
                        .map(|(i, label)| {
                            button(("scope", i), label, s.ui.option == i, c, move |s, _, _| {
                                s.ui.option = i
                            })
                        }),
                ),
            ),
        )
    })
    .child(
        col()
            .gap(ui(6.))
            .child(muted(if review {
                tr("flow.focus")
            } else {
                tr("flow.goal")
            }))
            .child(input(s)),
    )
    .child(
        muted(if review {
            tr("flow.review_note")
        } else {
            tr("flow.note")
        })
        .whitespace_normal(),
    )
    .child(
        row()
            .justify_end()
            .gap(ui(8.))
            .child(button(
                "flow-cancel",
                tr("ui.cancel"),
                false,
                c,
                AppShell::dismiss,
            ))
            .child(button(
                "panel-confirm",
                if review {
                    tr("flow.start")
                } else {
                    tr("ui.continue_in_a_new_session")
                },
                true,
                c,
                AppShell::confirm,
            )),
    )
}
