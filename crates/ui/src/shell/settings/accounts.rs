//! The account editor lives above the agent list. Only the preview's profile
//! collection changes. No directories are created and no login is attempted.
use super::{Settings, Tab, controls};
use crate::shell::{
    widgets::{agent_mark, ui},
    workbench::{Profile, bold, col, muted, row, spacer, tr},
};
use crate::theme::settings_colors;
use gpui_kit::{
    AnyElement, Context, Div, ElementId, Entity, FontWeight, Styled, TestSupportExt as _, Window,
    component::input::{Input, InputState},
    prelude::*,
};

pub(super) struct Editor {
    tool: usize,
    editing: Option<usize>,
    fields: [Entity<InputState>; 3],
    external: bool,
    browse: bool,
    error: Option<&'static str>,
}
impl Settings {
    pub(super) fn dismiss_account_layer(&mut self) -> bool {
        if let Some(editor) = self.account.as_mut()
            && std::mem::take(&mut editor.browse)
        {
            return true;
        }
        self.account.take().is_some()
    }

    pub(in crate::shell) fn open_account(
        &mut self,
        tool: usize,
        editing: Option<usize>,
        w: &mut Window,
        c: &mut Context<Self>,
    ) {
        self.show(Tab::Agents, c);
        let first = ["agy", "codex", "claude", "kimi", "grok"][tool];
        let existing = editing.map(|i| &self.profiles[i]);
        let mut n = 2;
        while self
            .profiles
            .iter()
            .any(|p| p.alias == format!("{first}{n}"))
        {
            n += 1
        }
        let values = existing.map_or_else(
            || {
                [
                    format!("{} {n}", tr("ui.account")),
                    format!("{first}{n}"),
                    if cfg!(windows) {
                        format!(r"%USERPROFILE%\.{first}-{n}")
                    } else {
                        format!("~/.{first}-{n}")
                    },
                ]
            },
            |p| [p.label.clone(), p.alias.clone(), p.directory.clone()],
        );
        let fields = values.map(|v| c.new(|c| InputState::new(w, c).default_value(v)));
        self.account = Some(Editor {
            tool,
            editing,
            fields,
            external: existing.is_some_and(|p| p.expose),
            browse: false,
            error: None,
        });
        self.removal = None;
        c.notify();
    }

    fn save_account(&mut self, login: bool, c: &mut Context<Self>) {
        let Some(editor) = self.account.as_mut() else {
            return;
        };
        let [label, alias, directory] = editor
            .fields
            .each_ref()
            .map(|f| f.read(c).value().trim().to_string());
        let error = if label.is_empty() {
            Some(tr("ui.enter_an_account_name"))
        } else if directory.is_empty() {
            Some(tr("ui.enter_a_profile_directory"))
        } else if alias.eq_ignore_ascii_case("default") {
            Some(tr("ui.reserved_command"))
        } else if alias.chars().count() > 32 {
            Some(tr("ui.maximum_32_characters"))
        } else if !alias
            .chars()
            .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-'))
        {
            Some(tr("ui.invalid_command_name"))
        } else if self.profiles.iter().enumerate().any(|(i, p)| {
            Some(i) != editor.editing
                && (!alias.is_empty() && p.alias.eq_ignore_ascii_case(&alias)
                    || p.directory == directory)
        }) {
            Some(tr("ui.command_or_directory_already_in_use"))
        } else {
            None
        };
        if error.is_some() {
            editor.error = error;
            c.notify();
            return;
        }
        let profile = Profile {
            tool: editor.tool,
            alias,
            label,
            directory,
            expose: editor.external,
            signed_in: !login && editor.editing.is_some_and(|i| self.profiles[i].signed_in),
        };
        let index = editor.editing.unwrap_or(self.profiles.len());
        self.auth = login.then_some((index, false));
        if let Some(i) = editor.editing {
            self.profile_backup = Some((Some(i), self.profiles[i].clone()));
            self.profiles[i] = profile
        } else {
            self.profiles.push(profile)
        }
        self.account = None;
        self.feedback(tr("ui.saved_in_this_window"), c);
    }
}
pub(super) fn action(
    id: impl Into<ElementId>,
    text: &str,
    active: bool,
    c: &Context<Settings>,
    run: impl Fn(&mut Settings, &mut Window, &mut Context<Settings>) + 'static,
) -> AnyElement {
    let colors = settings_colors(c);
    row()
        .id(id)
        .test_support()
        .h(ui(29.))
        .px(ui(11.))
        .rounded(ui(7.))
        .border_1()
        .border_color(colors.button_border)
        .bg(if active {
            colors.accent
        } else {
            colors.button_fill
        })
        .cursor_pointer()
        .hover(|v| v.opacity(0.82))
        .child(controls::line(
            text,
            12.,
            FontWeight::MEDIUM,
            if active {
                colors.on_accent
            } else {
                colors.button_text
            },
        ))
        .on_click(c.listener(move |s, _, w, c| {
            run(s, w, c);
            c.notify()
        }))
        .into_any_element()
}
pub(super) fn render(settings: &Settings, c: &Context<Settings>) -> Option<AnyElement> {
    let editor = settings.account.as_ref()?;
    let colors = settings_colors(c);
    let muted = |value: &str| muted(value).text_color(colors.muted);
    let field = |i: usize| {
        row()
            .flex_1()
            .min_w_0()
            .h(ui(30.))
            .rounded(ui(7.))
            .border_1()
            .border_color(colors.field_border)
            .bg(colors.field_fill)
            .px(ui(11.))
            .child(
                Input::new(&editor.fields[i])
                    .appearance(false)
                    .text_size(ui(12.))
                    .p_0(),
            )
    };
    let tools = row()
        .gap(ui(6.))
        .flex_wrap()
        .children(settings.agents.iter().enumerate().map(|(i, (a, _))| {
            let selected = i == editor.tool;
            let item = row()
                .gap(ui(5.))
                .h(ui(26.))
                .px(ui(8.))
                .rounded(ui(6.))
                .border_1()
                .border_color(if selected {
                    colors.selected_border
                } else {
                    colors.card
                })
                .bg(if selected {
                    colors.selected_fill
                } else {
                    colors.field_fill
                })
                .child(agent_mark(a, 13.))
                .child(controls::line(
                    &a.name,
                    11.5,
                    FontWeight::MEDIUM,
                    colors.text,
                ));
            if i == 0 || editor.editing.is_some() {
                return item
                    .opacity(if selected { 1. } else { 0.4 })
                    .into_any_element();
            }
            item.id(("account-tool", i))
                .test_support()
                .cursor_pointer()
                .hover(|v| v.bg(colors.selected_fill))
                .on_click(c.listener(move |s, _, w, c| s.open_account(i, None, w, c)))
                .into_any_element()
        }));
    let note = if editor.tool == 1 {
        tr("ui.codex_uses_an_isolated_profile_no")
    } else {
        tr("ui.window_preview_only_no_authorization_will")
    };
    let dismiss = |s: &mut Settings, w: &mut Window, c: &mut Context<Settings>| {
        s.account = None;
        s.focus.focus(w, c);
    };
    Some(
        col()
            .id("account-form")
            .test_support()
            .w_full()
            .flex_shrink_0()
            .mb(ui(12.))
            .p(ui(14.))
            .gap(ui(10.))
            .rounded(ui(10.))
            .border_1()
            .border_color(colors.card)
            .bg(colors.fill)
            .child(
                row()
                    .child(
                        col()
                            .gap(ui(5.))
                            .child(
                                bold(
                                    if editor.editing.is_some() {
                                        tr("ui.edit_account")
                                    } else {
                                        tr("ui.add_agent_account")
                                    },
                                    13.,
                                )
                                .text_color(colors.text),
                            )
                            .child(muted(tr("ui.use_a_separate_directory_and_an"))),
                    )
                    .child(spacer())
                    .child(
                        controls::line("×", 15., FontWeight::MEDIUM, colors.label)
                            .id("close-account")
                            .test_support()
                            .cursor_pointer()
                            .on_click(c.listener(move |s, _, w, c| {
                                dismiss(s, w, c);
                                c.notify()
                            })),
                    ),
            )
            .child(tools)
            .child(
                row().gap(ui(10.)).children(
                    [tr("ui.account_name"), tr("ui.launch_command_optional")]
                        .into_iter()
                        .enumerate()
                        .map(|(i, title)| {
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap(ui(6.))
                                .child(muted(title))
                                .child(row().child(field(i)))
                        }),
                ),
            )
            .child(
                col()
                    .gap(ui(6.))
                    .child(
                        row()
                            .child(muted(tr("ui.profile_directory")))
                            .child(spacer())
                            .child(muted(
                                [
                                    "",
                                    "CODEX_HOME",
                                    "CLAUDE_CONFIG_DIR",
                                    "KIMI_HOME",
                                    "GROK_HOME",
                                ][editor.tool],
                            )),
                    )
                    .child(row().gap(ui(6.)).child(field(2)).child(action(
                        "account-browse",
                        tr("ui.browse"),
                        false,
                        c,
                        |s, _, _| {
                            let e = s.account.as_mut().unwrap();
                            e.browse = !e.browse
                        },
                    ))),
            )
            .when(editor.browse, |v| {
                v.child(
                    row().flex_wrap().gap(ui(8.)).children(
                        (if cfg!(windows) {
                            [r"D:\profiles", r"D:\workspace\profiles", r"D:\Documents"]
                        } else {
                            ["~/profiles", "~/workspace/profiles", "~/Documents"]
                        })
                        .into_iter()
                        .enumerate()
                        .map(|(i, path)| {
                            action(("account-folder", i), path, false, c, move |s, w, c| {
                                let e = s.account.as_mut().unwrap();
                                let alias = e.fields[1].read(c).value();
                                e.fields[2].update(c, |f, c| {
                                    f.set_value(
                                        format!("{path}{}{alias}", std::path::MAIN_SEPARATOR),
                                        w,
                                        c,
                                    )
                                });
                                e.browse = false
                            })
                        }),
                    ),
                )
            })
            .child(
                controls::line(
                    editor.error.unwrap_or(note),
                    11.,
                    FontWeight::NORMAL,
                    if editor.error.is_some() {
                        colors.missing.text
                    } else {
                        colors.ok.text
                    },
                )
                .line_height(ui(15.))
                .bg(if editor.error.is_some() {
                    colors.missing.fill
                } else {
                    colors.ok.fill
                })
                .px(ui(10.))
                .py(ui(7.))
                .rounded(ui(6.)),
            )
            .child(
                row()
                    .gap(ui(8.))
                    .child(controls::action(
                        controls::switch_on(
                            "profile-expose",
                            tr("ui.export_command_to_external_terminals"),
                            editor.external,
                            false,
                            c,
                        ),
                        c.listener(|s, _, _, c| {
                            let e = s.account.as_mut().unwrap();
                            e.external = !e.external;
                            c.notify()
                        }),
                    ))
                    .child(muted(tr("ui.export_command_to_external_terminals")))
                    .child(spacer())
                    .child(muted(if cfg!(windows) {
                        r"%LOCALAPPDATA%\OneRust\bin"
                    } else {
                        "~/.local/bin"
                    })),
            )
            .child(
                row()
                    .gap(ui(8.))
                    .child(spacer())
                    .child(action("cancel-account", tr("ui.cancel"), false, c, dismiss))
                    .child(action(
                        "profile-save",
                        tr("ui.save_only"),
                        false,
                        c,
                        |s, _, c| s.save_account(false, c),
                    ))
                    .child(action(
                        "profile-login",
                        tr("ui.save_and_simulate_login"),
                        true,
                        c,
                        |s, _, c| s.save_account(true, c),
                    )),
            )
            .into_any_element(),
    )
}
pub(super) fn profiles(s: &Settings, c: &Context<Settings>) -> Div {
    let colors = settings_colors(c);
    let muted = |value: &str| muted(value).text_color(colors.muted);
    col()
        .gap(ui(5.))
        .w_full()
        .when_some(s.profile_backup.as_ref(), |v, (_, p)| {
            v.child(action(
                "restore-profile",
                &format!("{} · {}", tr("extra.restore"), p.display()),
                false,
                c,
                |s, _, c| {
                    if let Some((index, p)) = s.profile_backup.take() {
                        if s.profiles.iter().enumerate().any(|(i, other)| {
                            Some(i) != index
                                && (other.directory == p.directory
                                    || (!p.alias.is_empty()
                                        && p.alias.eq_ignore_ascii_case(&other.alias)))
                        }) {
                            s.profile_backup = Some((index, p));
                            s.feedback(tr("ui.command_or_directory_already_in_use"), c);
                            return;
                        }
                        if let Some(i) = index {
                            s.profiles[i] = p
                        } else {
                            s.profiles.push(p)
                        }
                        s.account = None;
                        s.auth = None;
                        s.removal = None;
                        s.feedback(tr("ui.saved_in_this_window"), c)
                    }
                },
            ))
        })
        .when_some(s.auth, |v, (i, failed)| {
            v.child(
                row()
                    .gap(ui(6.))
                    .flex_wrap()
                    .child(muted(if failed {
                        tr("extra.authfail")
                    } else {
                        tr("extra.wait")
                    }))
                    .child(action(
                        "auth-accept",
                        if failed {
                            tr("guide.retry")
                        } else {
                            tr("extra.approve")
                        },
                        true,
                        c,
                        move |s, _, _| {
                            if failed {
                                s.auth = Some((i, false))
                            } else {
                                if let Some(p) = s.profiles.get_mut(i) {
                                    p.signed_in = true
                                }
                                s.auth = None;
                            }
                        },
                    ))
                    .when(!failed, |el| {
                        el.child(action(
                            "auth-deny",
                            tr("ui.reject"),
                            false,
                            c,
                            move |s, _, _| s.auth = Some((i, true)),
                        ))
                    })
                    .child(action(
                        "auth-cancel",
                        tr("ui.cancel"),
                        false,
                        c,
                        |s, _, _| s.auth = None,
                    )),
            )
        })
        .children(s.profiles.iter().enumerate().map(|(i, p)| {
            let confirm = s.removal == Some(i);
            row()
                .gap(ui(8.))
                .pb(ui(7.))
                .child(
                    bold(p.display(), 12.)
                        .text_color(colors.text)
                        .min_w_0()
                        .truncate(),
                )
                .child(muted(if confirm {
                    tr("ui.remove_profile")
                } else if p.signed_in {
                    tr("ui.simulated_login")
                } else {
                    tr("ui.pending")
                }))
                .child(spacer())
                .child(action(
                    ("reauth", i),
                    tr("extra.reauth"),
                    false,
                    c,
                    move |s, _, _| s.auth = Some((i, false)),
                ))
                .child(action(
                    ("edit-profile", i),
                    if confirm {
                        tr("ui.cancel")
                    } else {
                        tr("ui.edit")
                    },
                    false,
                    c,
                    move |s, w, c| {
                        if confirm {
                            s.removal = None
                        } else {
                            s.open_account(pick_tool(s, i), Some(i), w, c)
                        }
                    },
                ))
                .child(action(
                    ("remove-profile", i),
                    tr("ui.remove"),
                    false,
                    c,
                    move |s, _, _| {
                        if confirm {
                            s.profile_backup = Some((None, s.profiles.remove(i)));
                            s.auth = None;
                            s.removal = None;
                            s.account = None;
                        } else {
                            s.removal = Some(i)
                        }
                    },
                ))
        }))
}
fn pick_tool(s: &Settings, i: usize) -> usize {
    s.profiles[i].tool
}
