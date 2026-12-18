//! Terminal preview and the session matrix share the same transcript.
use super::{workbench::*, *};
use crate::placeholder::Project;
use gpui_kit::{Div, FontWeight, fill, point, rgb, rgba, size};
use widgets::label;

pub(super) fn render(s: &mut AppShell, w: &mut Window, c: &mut Ctx) -> AnyElement {
    let width = w.bounds().size.width.as_f32() - s.sidebar_width(w);
    let height = w.bounds().size.height.as_f32() - title_bar::HEIGHT;
    let content = match s.route {
        Route::Dashboard => dashboard::render(s, width, w, c),
        Route::Files => files::render(s, w, c),
        Route::MissionControl => matrix(s, width, height, c),
        Route::Workspace if s.data.focused_session().is_none() => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .drag_over::<gpui_kit::ExternalPaths>(|v, _, _, _| {
                v.bg(gpui_kit::rgba(0x9a88ee28))
                    .border_2()
                    .border_color(gpui_kit::rgb(0xc6abff))
            })
            .on_drop(c.listener(|s, paths: &gpui_kit::ExternalPaths, w, c| {
                if let Some(path) = paths.paths().first() {
                    s.drop_path(path.display().to_string(), true, w, c)
                }
            }))
            .child(ready(s, c))
            .into_any_element(),
        Route::Workspace => render_session(s, w, c, None),
        Route::ProjectMatrix => project_matrix::render(s, width, height, w, c),
    };
    row()
        .id("main-pane")
        .test_support()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .justify_center()
        .child(content)
        .into_any_element()
}
/// The normal terminal and the focused project cell use the same preview
/// editor and per-session state. Matrix cells use a condensed transcript.
pub(super) fn render_session(
    s: &mut AppShell,
    w: &mut Window,
    c: &mut Ctx,
    cell_width: Option<f32>,
) -> AnyElement {
    let Some(session) = s.data.focused_session() else {
        return div().into_any_element();
    };
    let compact_shell = cell_width.is_some() && session.agent.name == "Shell";
    if let Some(editor) = &mut s.ui.terminal {
        editor.set_compact_shell(compact_shell, w, c);
    } else {
        let field = Composer::new(&session.draft, compact_shell, w, c, submit);
        s.ui.terminal_scroll.scroll_to_bottom();
        s.ui.terminal = Some(field);
    }
    let project = s.data.focused_project().unwrap();
    let session = s.data.focused_session().unwrap();
    let input = s.ui.terminal.as_ref().unwrap();
    let font = if cell_width.is_some() {
        s.matrix_font_size() as f32 * s.prefs.scale.factor()
    } else {
        terminal_font_size(session, &s.prefs)
    };
    let compact = cell_width.is_some();
    let mut terminal = terminal(
        (project, s.prefs.preview, compact),
        session,
        font,
        Some(input),
        Some(&s.ui.selection),
        s.ui.find.as_mut(),
        c,
    )
    .font_family(prefs::FONTS[s.prefs.font]);
    if session.status == SessionStatus::Waiting && session.activity.phase == 4 {
        terminal = terminal.child(
            row()
                .gap(px(10.))
                .child(label(
                    tr("extra.input"),
                    13.,
                    FontWeight::SEMIBOLD,
                    c.theme().foreground,
                ))
                .child(surface_button(
                    "continue-input",
                    tr("ui.send_a_task"),
                    false,
                    c,
                    |s, w, c| {
                        if let Some(field) = &s.ui.terminal {
                            field.input.update(c, |f, c| f.focus(w, c))
                        }
                    },
                )),
        );
    } else if session.status == SessionStatus::Waiting {
        terminal = terminal.child(
            row()
                .gap(px(10.))
                .child(label(
                    tr("ui.waiting_for_approval"),
                    14.,
                    FontWeight::SEMIBOLD,
                    shell_colors(c).lamp_waiting,
                ))
                .children([true, false].into_iter().map(|ok| {
                    surface_button(
                        ("decision", ok as usize),
                        if ok { tr("ui.allow") } else { tr("ui.reject") },
                        ok,
                        c,
                        move |s, _, _| {
                            let (p, i) = s.data.focused;
                            s.data.projects[p].sessions[i].activity.phase = 0;
                            s.data.projects[p].sessions[i].status = if ok {
                                SessionStatus::Running
                            } else {
                                SessionStatus::Ready
                            };
                        },
                    )
                })),
        );
    }
    let transcript = div()
        .id("terminal")
        .key_context("TerminalPreview")
        .track_scroll(&s.ui.terminal_scroll)
        .child(terminal_selection::tracker(c))
        .capture_action(
            c.listener(|s, _: &gpui_kit::component::input::SelectAll, _, c| {
                s.ui.selection.clear();
                c.notify();
                c.propagate();
            }),
        )
        .capture_action(c.listener(|s, _: &gpui_kit::component::input::Copy, w, c| {
            if cfg!(windows) {
                copy_or_interrupt(s, w, c);
                c.stop_propagation();
            } else if let Some(text) = s.ui.selection.text() {
                copy(text, c);
                c.stop_propagation()
            }
        }))
        .capture_action(
            c.listener(|s, _: &gpui_kit::component::input::Paste, w, c| {
                if cfg!(windows) {
                    paste(s, w, c);
                    c.stop_propagation();
                }
            }),
        )
        .on_action(c.listener(|s, _: &shortcuts::CopyOrInterrupt, w, c| copy_or_interrupt(s, w, c)))
        .on_action(c.listener(|s, _: &shortcuts::TerminalPaste, w, c| paste(s, w, c)))
        .drag_over::<gpui_kit::ExternalPaths>(|v, _, _, _| {
            v.bg(gpui_kit::rgba(0x9a88ee28))
                .border_2()
                .border_color(gpui_kit::rgb(0xc6abff))
        })
        .on_drop(c.listener(|s, files: &gpui_kit::ExternalPaths, w, c| {
            let text = files
                .paths()
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(" ");
            s.drop_path(text, false, w, c);
        }))
        .test_support()
        .size_full()
        .overflow_y_scroll()
        .on_click(c.listener(|s, _, w, c| {
            if let Some(f) = &s.ui.terminal {
                f.input.update(c, |i, c| i.focus(w, c))
            }
        }))
        .child(terminal);
    col()
        .size_full()
        .min_w_0()
        .children(continuation::banner(s, session, c))
        .children(details::warning(session, c))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(transcript)
                .children(s.ui.find.as_ref().map(|bar| bar.render(c))),
        )
        .children(details::background_install(s, c))
        .into_any_element()
}
fn copy_or_interrupt(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    let Some(field) = &s.ui.terminal else { return };
    let selected = field.input.read(c).selected_value();
    if let Some(text) = s.ui.selection.text() {
        s.ui.selection.clear();
        copy(text, c);
    } else if !selected.is_empty() {
        copy(selected.to_string(), c);
        field.input.update(c, |f, c| {
            let end = f.selected_range().end;
            f.set_selected_range(end..end, c);
        });
    } else {
        // An interrupt stops the simulated run, not editing.
        let (p, i) = s.data.focused;
        let session = &mut s.data.projects[p].sessions[i];
        if session.status != SessionStatus::Running {
            return;
        }
        session.activity.phase = 0;
        session.status = SessionStatus::Ready;
        field.input.update(c, |f, c| f.focus(w, c));
        s.notice(tr("ui.input_interrupted"), c);
    }
    c.notify();
}

fn paste(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    if let Some(item) = c.read_from_clipboard()
        && !paste_special(s, &item, w, c)
        && let Some(text) = item.text()
    {
        s.insert_draft(&text, w, c)
    }
}

fn paste_special(
    s: &mut AppShell,
    item: &gpui_kit::ClipboardItem,
    w: &mut Window,
    c: &mut Ctx,
) -> bool {
    let images = item
        .entries()
        .iter()
        .filter_map(|e| match e {
            gpui_kit::ClipboardEntry::Image(image) => Some(std::sync::Arc::new(image.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    if !images.is_empty() {
        let (p, i) = s.data.focused;
        s.data.projects[p].sessions[i]
            .attachments
            .pending
            .extend(images);
        s.ui.terminal_scroll.scroll_to_bottom();
        c.notify();
        return true;
    }
    if let Some(text) = item.text().filter(|t| t.contains(['\n', '\r'])) {
        s.show(Panel::Paste, w, c);
        s.ui.paste = text;
        return true;
    }
    false
}

fn image_strip(session: &Session, prompt: Option<usize>, c: &Ctx) -> impl IntoElement {
    let images = session.attachments.images(prompt);
    row()
        .id(("images", prompt.map_or(0, |i| i + 1)))
        .flex_wrap()
        .gap(px(6.))
        .py(px(5.))
        .children(images.iter().enumerate().map(|(index, image)| {
            row()
                .rounded(px(6.))
                .bg(rgba(0xffffff0e))
                .p(px(3.))
                .child(interactive(
                    div()
                        .rounded(px(4.))
                        .overflow_hidden()
                        .child(gpui_kit::img(image.clone()).w(px(72.)).h(px(48.))),
                    ("image-preview", index),
                    c,
                    Some(tr("ui.preview").into()),
                    move |s, w, c| s.show(Panel::ImagePreview(prompt, index), w, c),
                ))
                .when(prompt.is_none(), |el| {
                    el.child(interactive(
                        muted("✕").p(px(6.)),
                        ("remove-image", index),
                        c,
                        Some(tr("ui.remove").into()),
                        move |s, w, c| s.remove_image(index, w, c),
                    ))
                })
        }))
}

impl AppShell {
    pub(super) fn remove_image(&mut self, index: usize, w: &mut Window, c: &mut Ctx) {
        let (p, i) = self.data.focused;
        self.data.projects[p].sessions[i]
            .attachments
            .pending
            .remove(index);
        self.dismiss(w, c);
        self.ui.refocus = true;
    }
}

fn submit(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    let Some(f) = &s.ui.terminal else { return };
    let value = f.text(c);
    let text = value.trim();
    let (p, i) = s.data.focused;
    let session = &mut s.data.projects[p].sessions[i];
    let has_images = !session.attachments.pending.is_empty();
    if text.is_empty() && !has_images {
        return;
    }
    if !has_images && session.agent.name != "Shell" && matches!(text, "?" | "/config") {
        f.input.update(c, |i, c| i.set_value("", w, c));
        session.draft.clear();
        s.show(
            if text == "?" {
                Panel::Shortcuts
            } else {
                Panel::Mode
            },
            w,
            c,
        );
        return;
    }
    let text = if has_images {
        let images = std::mem::take(&mut session.attachments.pending);
        let label = tr("ui.image").repeat(images.len());
        session
            .attachments
            .sent
            .insert(session.prompts.len(), (text.to_owned(), images));
        format!("{label} {text}").trim_end().to_string()
    } else {
        text.to_owned()
    };
    if session.agent.name != "Shell" && session.automatic_title.is_none() {
        let title = text.chars().take(32).collect::<String>();
        session.automatic_title = Some(title.clone());
        session.title.get_or_insert(title);
    }
    s.ui.terminal_scroll.scroll_to_bottom();
    s.ui.selection.clear();
    session.show_starters = false;
    let agent = session.agent.name != "Shell";
    if agent {
        session.activity.context =
            (session.activity.context + text.chars().count().div_ceil(50).max(1)).min(100);
    }
    let fallback = agent && session.activity.context >= 98 && session.activity.snooze_until <= 100;
    if session.status == SessionStatus::Waiting && session.activity.phase == 4 {
        session.status = SessionStatus::Running;
        session.activity.phase = 1;
    }
    session.prompts.push(text);
    if let Some(bar) = s.ui.find.as_mut() {
        bar.invalidate()
    }
    session.draft.clear();
    session.updated_hours_ago = 0;
    f.input.update(c, |i, c| i.set_value("", w, c));
    s.step(0);
    if fallback {
        s.auto_handoff(w, c)
    }
}
fn ready(s: &AppShell, c: &Ctx) -> AnyElement {
    let empty = s.data.projects.is_empty();
    col()
        .id("ready-stage")
        .test_support()
        .items_center()
        .gap(px(9.))
        .child(surface_title(
            c,
            if empty {
                tr("starter.workspace")
            } else {
                tr("workspace.ready_title")
            },
            16.,
        ))
        .child(
            surface_caption(
                c,
                if empty {
                    tr("starter.empty")
                } else {
                    tr("workspace.ready_sub")
                },
            )
            .max_w(px(520.))
            .text_center()
            .whitespace_normal(),
        )
        .children(super::windows::list(c))
        .child(
            gpui_kit::component::button::Button::new("change-folder")
                .outline()
                .label(if empty {
                    tr("ui.open_folder")
                } else {
                    tr("workspace.change_folder")
                })
                .on_click(c.listener(|s, _, w, c| s.open_directory(String::new(), w, c))),
        )
        .when(s.data.focused_project().is_some(), |v| {
            v.child(surface_button(
                "start-task",
                tr("ui.start_session"),
                false,
                c,
                |s, w, c| {
                    s.ui.anchor = (w.bounds().size.width.as_f32() / 2., 300.);
                    s.show(Panel::Wheel(s.data.focused.0), w, c)
                },
            ))
        })
        .child(surface_button(
            "reopen",
            tr("ui.setup_guide"),
            false,
            c,
            |s, w, c| s.run(CommandId::Guide, w, c),
        ))
        .when(!s.ui.closed.is_empty(), |v| {
            v.child(surface_button(
                "restore",
                tr("ui.restore_session"),
                false,
                c,
                |s, _, c| s.restore(c),
            ))
        })
        .into_any_element()
}
pub(super) fn glyph(font: f32) -> impl IntoElement {
    let unit = font * 0.62;
    canvas(
        |_, _, _| {},
        move |b, _, w, _| {
            let colors = [
                0x60c6bd, 0x86cd66, 0xccba40, 0xff8832, 0xf95140, 0xb963a1, 0x6261d8, 0x3084f4,
            ];
            for y in 0..10 {
                for x in 0..12 {
                    let d = (x as f32 - 5.5).abs();
                    if d <= 1. + y as f32 * 0.5 && d >= y as f32 * 0.5 - 2. {
                        let i = ((x * 2 + 6 - y.min(6)) * 7 / 23).min(7);
                        w.paint_quad(fill(
                            Bounds::new(
                                b.origin + point(px(x as f32 * unit), px(y as f32 * unit)),
                                size(px(unit + 0.3), px(unit + 0.3)),
                            ),
                            rgb(colors[i]),
                        ));
                    }
                }
            }
        },
    )
    .w(px(12. * unit))
    .h(px(10. * unit))
}
pub(super) fn terminal_font_size(session: &Session, prefs: &Prefs) -> f32 {
    session.font_size.unwrap_or(prefs.font_size) as f32 * prefs.scale.factor()
}

pub(super) fn matrix_shell_prompt(project: &str) -> String {
    if cfg!(windows) {
        format!("PS {project}> ")
    } else {
        format!("{project} % ")
    }
}

fn terminal(
    (p, preview, compact): (&Project, settings::Preview, bool),
    s: &Session,
    f: f32,
    input: Option<&Composer>,
    selection: Option<&terminal_selection::Selection>,
    mut find: Option<&mut terminal_find::FindBar>,
    cx: &Ctx,
) -> Div {
    let agy = s.agent.name == "Antigravity";
    let shell = s.agent.name == "Shell";
    let mut header = if shell || compact {
        vec![]
    } else {
        vec![
            format!(
                "{} CLI   {}",
                s.agent.name,
                if agy { "1.5.27" } else { "· preview" }
            ),
            format!(
                "{}   ·   Local",
                s.account.as_deref().unwrap_or("developer@example.test")
            ),
            if agy {
                "Orchestrator  (Neon)".into()
            } else {
                "Interactive".into()
            },
            p.path.clone(),
        ]
    };
    if !shell && !compact && !s.hide_tip {
        header.extend([
            format!("{} mode is active", MODES[s.mode]),
            "Shift+Tab cycles modes. Use /config to choose a mode.".into(),
            "esc to hide".into(),
        ]);
    }
    if let Some(bar) = find.as_mut() {
        bar.update(
            header.iter().chain(s.prompts.iter()).map(String::as_str),
            cx,
        );
    }
    let light = !cx.theme().is_dark();
    let colors = shell_colors(cx);
    let tone = |hex| Hsla::from(rgb(hex));
    let ink = if preview.terminal_contrast && light {
        tone(0x29251f)
    } else if light {
        tone(0x514d46)
    } else if preview.terminal_contrast {
        tone(0xe2e3f2)
    } else {
        tone(0xb5b4c4)
    };
    let subdued = if light {
        tone(0x625b51)
    } else {
        tone(0x899da3)
    };
    let blue = if preview.ansi {
        colors.quota_link
    } else if light {
        tone(0x205396)
    } else {
        tone(0x2499db)
    };
    let accent = if preview.ansi {
        cx.theme().accent
    } else if light {
        tone(0x87521d)
    } else {
        tone(0xff651e)
    };
    let base = |color: Hsla| {
        div()
            .text_size(px(f))
            .text_color(color)
            .line_height(px(f * 1.28))
            .whitespace_nowrap()
    };
    let line = |text: String, hex| base(hex).child(text);
    if let Some(sel) = selection {
        sel.begin_frame();
    }
    let output = |n: usize, text: &str, hex| {
        if let Some(sel) = selection {
            if let Some(bar) = find.as_ref() {
                bar.line(n, text, base(hex), sel, cx)
            } else {
                sel.render(n, text, base(hex), vec![], cx)
            }
        } else {
            line(text.to_string(), hex)
        }
    };
    let scale = f / 18.;
    let mut body = col()
        .w_full()
        .p(px(4. * scale))
        .pt(px(if shell || compact { 4. } else { 25. * scale }))
        .font_family(cx.theme().mono_font_family.clone())
        .overflow_hidden();
    if !shell && !compact {
        body = body
            .child(
                div()
                    .flex()
                    .pl(px(20. * scale))
                    .gap(px(44. * scale))
                    .when(agy, |el| el.child(glyph(f)))
                    .when(!agy, |el| {
                        el.child(widgets::agent_tile(&s.agent, f * 4., s.agent.glow))
                    })
                    .child(
                        col().children(header[..4].iter().enumerate().map(|(i, text)| {
                            output(i, text, if i == 0 { blue } else { subdued })
                                .when(i == 0, |v| v.font_weight(FontWeight::BOLD))
                        })),
                    ),
            )
            .when(!s.hide_tip, |el| {
                el.child(
                    col()
                        .ml(px(15. * scale))
                        .mt(px(48. * scale))
                        .pl(px(14. * scale))
                        .border_l_2()
                        .border_color(rgb(0xf2c950))
                        .children(header.iter().enumerate().skip(4).map(|(i, text)| {
                            output(i, text, if i == 6 { subdued } else { ink })
                                .when(i == 4, |v| v.font_weight(FontWeight::BOLD))
                        })),
                )
            })
            .child(div().h(px(15. * scale)));
    }
    let skip = if input.is_some() {
        0
    } else {
        s.prompts.len().saturating_sub(3)
    };
    body = body.children(s.prompts.iter().enumerate().skip(skip).map(|(i, text)| {
        if input.is_none() {
            return line(format!("› {text}"), ink).truncate().into_any_element();
        }

        let links = web_links(text)
            .map(|r| text[r].to_owned())
            .collect::<Vec<_>>();
        let content = row()
            .child(line("› ".into(), blue))
            .child(
                output(header.len() + i, text, ink)
                    .flex_1()
                    .min_w_0()
                    .whitespace_normal(),
            )
            .when(!links.is_empty(), |v| {
                let icon = if links.len() == 1 {
                    "↗".to_string()
                } else {
                    format!("↗ {}", links.len())
                };
                v.child(interactive(
                    line(icon, if light { blue } else { tone(0x98dcee) }).px(px(9.)),
                    ("terminal-link", i),
                    cx,
                    Some(links.join("\n")),
                    move |s, w, c| {
                        s.show(Panel::Link, w, c);
                        s.ui.links = links.clone()
                    },
                ))
            });
        let line = content
            .id(("terminal-line", i))
            .test_support()
            .into_any_element();
        if s.attachments.sent.contains_key(&i) {
            col()
                .child(line)
                .child(image_strip(s, Some(i), cx))
                .into_any_element()
        } else {
            line
        }
    }));
    if input.is_some() && !s.attachments.pending.is_empty() {
        body = body.child(image_strip(s, None, cx));
    }
    if let Some(bar) = find {
        bar.finish()
    }
    let compact_shell = shell && compact;
    let hint = if compact_shell {
        matrix_shell_prompt(&p.name)
    } else if shell {
        format!("{} % ", p.name)
    } else {
        "> ".into()
    };
    body.child(
        row()
            .items_start()
            .when(!compact_shell, |row| {
                row.border_y_1()
                    .border_color(if light {
                        cx.theme().border
                    } else {
                        rgb(0x1a3e50).into()
                    })
                    .min_h(px(f * 2.55))
                    .py(px(f * 0.55))
            })
            .child(line(hint, if compact_shell { ink } else { blue }))
            .when_some(input, |el, i| {
                el.child(
                    div()
                        .id("terminal-entry")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|s, _, _, c| {
                                s.ui.selection.clear();
                                c.notify()
                            }),
                        )
                        .test_support()
                        .flex_1()
                        .min_w_0()
                        .child(
                            i.render()
                                .text_size(px(f))
                                .line_height(px(1.4 * f))
                                .when(compact_shell, |input| {
                                    input.aria_label(tr("matrix.shell_input"))
                                })
                                .when(compact_shell || s.draft.contains('\n'), |input| {
                                    // Give existing hard breaks reliable first-frame
                                    // space, even before GPUI measures auto-grow rows.
                                    let rows = s.draft.split('\n').count().min(5);
                                    input.h(px(f * 1.4 * rows as f32 + 4.))
                                })
                                .on_paste({
                                    let shell = cx.entity().downgrade();
                                    move |item, w, c| {
                                        shell
                                            .update(c, |s, c| paste_special(s, item, w, c))
                                            .unwrap_or(false)
                                    }
                                }),
                        ),
                )
            })
            .when(input.is_none(), |el| {
                el.child(line(
                    format!("{} mode · Shift+Tab to switch", MODES[s.mode]),
                    subdued,
                ))
            }),
    )
    .when(!shell && !compact, |el| {
        el.child(
            row()
                .mt(px(10. * scale))
                .when(input.is_some(), |el| {
                    el.child(click(
                        line("? for shortcuts".into(), subdued),
                        "terminal-help",
                        cx,
                        |s, w, c| s.show(Panel::Shortcuts, w, c),
                    ))
                })
                .when(input.is_none(), |el| {
                    el.child(line("? for shortcuts".into(), subdued))
                })
                .child(spacer())
                .child(line(MODES[s.mode].to_lowercase(), accent))
                .child(line(
                    if agy {
                        " · Orchestrator · Gemini 4 Neon · high".into()
                    } else {
                        format!(" · {}", s.agent.name)
                    },
                    subdued,
                )),
        )
    })
    .when(
        input.is_some()
            && !shell
            && s.show_starters
            && s.draft.is_empty()
            && s.attachments.pending.is_empty(),
        |el| el.child(starters(cx)),
    )
}

fn starters(c: &Ctx) -> impl IntoElement {
    let colors = shell_colors(c);
    col()
        .id("starter-list")
        .test_support()
        .mt(px(18.))
        .px(px(8.))
        .gap(px(8.))
        .child(
            row()
                .gap(px(8.))
                .child(label("✧", 16., FontWeight::SEMIBOLD, colors.palette_accent))
                .child(label(
                    tr("starter.title"),
                    12.,
                    FontWeight::SEMIBOLD,
                    c.theme().foreground,
                ))
                .child(click(
                    label("×", 12., FontWeight::NORMAL, colors.secondary_text).px(px(6.)),
                    "dismiss-starters",
                    c,
                    |s, _, _| {
                        let (p, i) = s.data.focused;
                        s.data.projects[p].sessions[i].show_starters = false;
                    },
                )),
        )
        .child(
            row().gap(px(7.)).flex_wrap().children(
                [
                    (tr("starter.explore"), tr("starter.explore_task")),
                    (tr("starter.page"), tr("starter.page_task")),
                    (tr("starter.plan"), tr("starter.plan_task")),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (label, prompt))| {
                    interactive(
                        row()
                            .px(px(12.))
                            .py(px(6.))
                            .rounded_full()
                            .border_1()
                            .border_color(colors.menu_hover_border)
                            .bg(colors.kbd_fill)
                            .child(widgets::label(
                                label,
                                12.,
                                FontWeight::NORMAL,
                                colors.menu_text,
                            )),
                        ("starter", i),
                        c,
                        Some(prompt.into()),
                        move |s, w, c| s.insert_draft(prompt, w, c),
                    )
                }),
            ),
        )
}
fn matrix(s: &AppShell, width: f32, height: f32, c: &Ctx) -> AnyElement {
    let colors = shell_colors(c);
    let count = s.data.sessions().count();
    let cols = if count <= 1 || width < 820. {
        1
    } else if width > 1400. && count > 4 {
        3
    } else {
        2
    };
    let card_w = ((width - 46. - (cols - 1) as f32 * 16.) / cols as f32)
        .min(860.)
        .min((height - 130.) * 1.8);
    let card_h = card_w * 0.556;
    let cards = s.data.projects.iter().enumerate().flat_map(|(pi, p)| {
        p.sessions.iter().enumerate().map(move |(i, item)| {
            let active = s.data.focused == (pi, i);
            let header = row()
                .h(px(36.))
                .px(px(12.))
                .gap(px(8.))
                .bg(colors.kbd_fill)
                .child(widgets::agent_mark(&item.agent, 14.))
                .child(
                    label(
                        &format!(
                            "{} · {}",
                            item.agent.name,
                            item.title.as_ref().unwrap_or(&p.name)
                        ),
                        12.5,
                        FontWeight::SEMIBOLD,
                        c.theme().foreground,
                    )
                    .truncate(),
                )
                .child(spacer())
                .child(label(&p.name, 11., FontWeight::MEDIUM, colors.project_tag).truncate());
            let footer = row()
                .h(px(30.))
                .px(px(14.))
                .gap(px(7.))
                .border_t_1()
                .border_color(colors.title_border)
                .child(widgets::lamp(item.status, 6., c))
                .child(label(
                    &details::phase(item),
                    11.,
                    FontWeight::MEDIUM,
                    widgets::lamp_color(item.status, c),
                ))
                .child(spacer())
                .child(label(
                    tr("ui.open"),
                    11.,
                    FontWeight::NORMAL,
                    colors.menu_icon,
                ));
            click(
                frame()
                    .bg(c.theme().background)
                    .border_color(colors.menu_border)
                    .w(px(card_w))
                    .h(px(card_h))
                    .overflow_hidden()
                    .when(active, |v| v.border_color(colors.menu_hover_border))
                    .child(header)
                    .child(div().flex_1().min_h_0().overflow_hidden().child(terminal(
                        (p, s.prefs.preview, false),
                        item,
                        card_w / 80.,
                        None,
                        None,
                        None,
                        c,
                    )))
                    .child(footer),
                ("matrix-session", pi * 10000 + i),
                c,
                move |s, _, c| s.select((pi, i), c),
            )
        })
    });
    col()
        .id("mission-control")
        .test_support()
        .size_full()
        .p(px(22.))
        .child(
            row()
                .gap(px(12.))
                .child(label(
                    tr("ui.mission_control"),
                    18.,
                    FontWeight::BOLD,
                    c.theme().foreground,
                ))
                .child(label(
                    &format!("{count} {}", tr("ui.active_sessions")),
                    11.,
                    FontWeight::NORMAL,
                    colors.secondary_text,
                ))
                .child(spacer())
                .child(surface_button(
                    "matrix-return",
                    tr("ui.back_to_terminal_esc"),
                    false,
                    c,
                    |s, _, c| s.navigate(Route::Workspace, c),
                )),
        )
        .child(label(
            tr("ui.session_snapshots_click_a_card_to"),
            11.,
            FontWeight::NORMAL,
            colors.secondary_text,
        ))
        .child(
            div()
                .id("matrix-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    row()
                        .min_h(px(height - 96.))
                        .flex_wrap()
                        .justify_center()
                        .gap(px(16.))
                        .children(cards)
                        .when(count == 0, |v| v.child(ready(s, c))),
                ),
        )
        .into_any_element()
}

/// Keep original byte ranges for hit testing and copying. Validation does
/// not rewrite percent escapes, Unicode hostnames or query parameters.
pub(super) fn web_links(text: &str) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
    use std::sync::LazyLock;
    static URL: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?i)https?://[^\s<>"'，。；：！？、（）【】「」《》“”‘’]+"#).unwrap()
    });
    URL.find_iter(text).filter_map(|m| {
        let mut value = m.as_str();
        // Strip only unmatched closing delimiters, preserving balanced paths.
        let mut extra = [('(', ')'), ('[', ']'), ('{', '}')].map(|(open, close)| {
            (
                close,
                value
                    .matches(close)
                    .count()
                    .saturating_sub(value.matches(open).count()),
            )
        });
        value = value.trim_end_matches(|ch| {
            if let Some((_, count)) = extra
                .iter_mut()
                .find(|(close, count)| *close == ch && *count > 0)
            {
                *count -= 1;
                true
            } else {
                matches!(ch, '.' | ',' | ';' | '!' | '?' | ':')
            }
        });
        url::Url::parse(value)
            .ok()?
            .has_host()
            .then_some(m.start()..m.start() + value.len())
    })
}
