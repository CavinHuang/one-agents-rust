//! UI-only installation lifecycle. No downloads, subprocesses or credential access.
use super::{widgets::ui, workbench::*, *};
use gpui_kit::Div;
use std::time::Duration;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    #[default]
    Choose,
    Status(usize),
    Confirm(usize),
    Switch(usize, usize),
    Installing(usize),
    ConfirmLeave(usize),
    Failed(usize),
    Ready(usize),
}

impl AppShell {
    pub(super) fn guide_path(&mut self, path: String, w: &mut Window, c: &mut Ctx) {
        if let Some(f) = &self.ui.field {
            f.input.update(c, |input, c| {
                input.set_value(path, w, c);
                input.focus(w, c)
            });
        }
    }
    pub(super) fn request_install(&mut self, i: usize) {
        self.ui.guide_theme = false;
        if let Stage::Installing(old) = self.ui.stage {
            if old == i {
                return;
            }
            self.ui.install_task = None;
            self.ui.stage = Stage::Switch(old, i);
        } else {
            self.ui.stage = Stage::Confirm(i)
        }
    }
    pub(super) fn start_install(&mut self, i: usize, c: &mut Ctx) {
        self.ui.option = 0;
        if self.ui.stage != Stage::ConfirmLeave(i) {
            self.ui.install_progress = 0;
        }
        self.ui.stage = Stage::Installing(i);
        let start = self.ui.install_progress;
        let invalid = !self.prefs.proxy.valid(&self.ui.proxy_fields[0]);
        self.ui.install_task = Some(c.spawn(async move |this, c| {
            for step in start + 1..=10 {
                c.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                if this
                    .update(c, |s, c| {
                        if s.ui.stage != Stage::Installing(i) && s.ui.background != Some(i) {
                            return false;
                        }
                        s.ui.install_progress = step;
                        c.notify();
                        true
                    })
                    .ok()
                    != Some(true)
                {
                    return;
                }
            }
            let _ = this.update(c, |s, c| {
                if s.ui.background == Some(i) {
                    s.ui.background = None;
                    if !invalid {
                        s.ui.installed[i] = true;
                    }
                    s.notice(
                        format!(
                            "{} · {}",
                            s.data.agents[i].name,
                            if invalid {
                                tr("guide.failed")
                            } else {
                                tr("guide.ready")
                            }
                        ),
                        c,
                    );
                    return;
                }
                if s.ui.panel != Some(Panel::Guide) || s.ui.stage != Stage::Installing(i) {
                    return;
                }
                if invalid {
                    s.ui.stage = Stage::Failed(i)
                } else {
                    s.ui.installed[i] = true;
                    s.ui.agent = i;
                    s.ui.stage = Stage::Ready(i)
                }
                c.notify();
            });
        }));
        c.notify();
    }
    pub(super) fn cancel_panel(&mut self, w: &mut Window, c: &mut Ctx) {
        if self.ui.panel == Some(Panel::Companion(companion::Page::Menu)) && self.ui.quick_keys_open
        {
            self.ui.quick_keys_open = false;
            if let Some(focus) = &self.ui.quick_keys_focus {
                focus.focus(w, c);
            }
            c.notify();
            return;
        }
        if self.ui.panel == Some(Panel::PromptSearch) {
            self.close_prompt_search(w, c);
            return;
        }
        if let Some(Panel::ReplacePrompt(index)) = self.ui.panel {
            self.show(Panel::Prompts, w, c);
            self.ui.expanded = Some(index);
            return;
        }
        if matches!(
            self.ui.panel,
            Some(Panel::Companion(_) | Panel::Diagnostics)
        ) && let Some(tab) = self.ui.plugin_return.take()
        {
            self.dismiss(w, c);
            self.toggle_settings(w, c);
            if let Some(settings) = self.settings() {
                settings.update(c, |s, c| s.show(tab, c));
            }
            return;
        }
        if self.ui.panel == Some(Panel::Guide) {
            match self.ui.stage {
                Stage::Status(_) | Stage::Confirm(_) | Stage::Failed(_) => {
                    self.ui.stage = Stage::Choose;
                    c.notify();
                    return;
                }
                Stage::Installing(i) => {
                    self.ui.install_task = None;
                    self.ui.stage = Stage::ConfirmLeave(i);
                    c.notify();
                    return;
                }
                Stage::ConfirmLeave(i) | Stage::Switch(i, _) => {
                    self.ui.stage = Stage::ConfirmLeave(i);
                    self.start_install(i, c);
                    return;
                }
                _ => {}
            }
        }
        self.dismiss(w, c);
    }
}
pub(super) fn progress(s: &AppShell, body: Div, c: &Ctx) -> Div {
    let i = match s.ui.stage {
        Stage::Status(i)
        | Stage::Switch(i, _)
        | Stage::Confirm(i)
        | Stage::Installing(i)
        | Stage::ConfirmLeave(i)
        | Stage::Failed(i) => i,
        _ => return body,
    };
    let a = &s.data.agents[i];
    let row_title = row()
        .gap(ui(10.))
        .child(widgets::agent_mark(a, 18.))
        .child(bold(&a.name, 14.));
    let body = body.child(row_title);
    match s.ui.stage {
        Stage::Status(_) => body
            .child(muted(if s.ui.synced[i] {
                tr("ui.status_sync_enabled_local_preview")
            } else {
                tr("guide.unlinked")
            }))
            .child(
                frame()
                    .gap(ui(5.))
                    .p(ui(12.))
                    .child(muted(tr("ui.configuration")))
                    .child(
                        bold(
                            format!("{}/profiles/{}", placeholder::DATA_DIR, a.name),
                            12.,
                        )
                        .whitespace_normal(),
                    )
                    .child(muted(format!(
                        "{} · {}",
                        tr("ui.configuration_snapshots"),
                        s.ui.backups[i]
                    ))),
            )
            .child(muted(tr("ui.preview_only_no_system_changes")))
            .child(
                row()
                    .gap(ui(6.))
                    .flex_wrap()
                    .child(button(
                        "status-back",
                        tr("ui.back"),
                        false,
                        c,
                        AppShell::cancel_panel,
                    ))
                    .child(spacer())
                    .child(button(
                        "status-toggle",
                        if s.ui.synced[i] {
                            tr("guide.disconnect")
                        } else {
                            tr("guide.enable")
                        },
                        true,
                        c,
                        move |s, _, _| {
                            if !s.ui.synced[i] {
                                s.ui.backups[i] += 1;
                            }
                            s.ui.synced[i] = !s.ui.synced[i];
                        },
                    )),
            ),
        Stage::Confirm(_) => body.child(muted(tr("guide.confirm_note"))).child(
            row()
                .gap(ui(8.))
                .child(spacer())
                .child(button(
                    "install-back",
                    tr("ui.back"),
                    false,
                    c,
                    AppShell::cancel_panel,
                ))
                .child(button(
                    "install-confirm",
                    tr("ui.simulate_install"),
                    true,
                    c,
                    move |s, _, c| s.start_install(i, c),
                )),
        ),
        Stage::Switch(_, target) => body
            .child(muted(format!(
                "{} → {}",
                tr("guide.skip_warning"),
                s.data.agents[target].name
            )))
            .child(button(
                "switch-install",
                tr("extra.switch"),
                true,
                c,
                move |s, _, c| s.start_install(target, c),
            ))
            .child(button(
                "resume-install",
                tr("guide.continue"),
                false,
                c,
                AppShell::cancel_panel,
            )),
        Stage::Installing(_) => body
            .child(
                frame()
                    .p(ui(10.))
                    .bg(gpui_kit::rgb(0x181a22))
                    .child(muted(format!(
                        "$  {}  ·  {}\n{}\n{}  {}%",
                        tr("ui.sample"),
                        a.name,
                        tr("ui.preview_only_no_system_changes"),
                        tr("extra.install"),
                        s.ui.install_progress * 10
                    ))),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(ui(6.))
                    .child(button(
                        "install-background",
                        tr("extra.bg"),
                        false,
                        c,
                        move |s, w, c| {
                            s.ui.background = Some(i);
                            s.dismiss(w, c)
                        },
                    ))
                    .children(
                        s.data
                            .agents
                            .iter()
                            .take(placeholder::SHELL)
                            .enumerate()
                            .filter(|(j, _)| *j != i && !s.ui.installed[*j])
                            .map(|(j, a)| {
                                button(
                                    ("switch-target", j),
                                    format!("→ {}", a.name),
                                    false,
                                    c,
                                    move |s, _, _| s.request_install(j),
                                )
                            }),
                    ),
            )
            .child(muted(format!(
                "{}  {}%",
                tr("guide.waiting"),
                s.ui.install_progress * 10
            )))
            .child(
                div().h(ui(4.)).rounded_full().bg(c.theme().border).child(
                    div()
                        .h_full()
                        .w(gpui_kit::relative(s.ui.install_progress as f32 / 10.))
                        .rounded_full()
                        .bg(c.theme().accent),
                ),
            )
            .child(button(
                "cancel-install",
                tr("guide.cancel_install"),
                false,
                c,
                AppShell::cancel_panel,
            )),
        Stage::ConfirmLeave(_) => body.child(muted(tr("guide.skip_warning"))).child(
            row()
                .gap(ui(8.))
                .child(button(
                    "stop-install",
                    tr("guide.stop"),
                    false,
                    c,
                    AppShell::dismiss,
                ))
                .child(button(
                    "continue-install",
                    tr("guide.continue"),
                    true,
                    c,
                    move |s, _, c| s.start_install(i, c),
                )),
        ),
        Stage::Failed(_) => body.child(txt(tr("guide.failed"), 13., 0xffb697)).child(
            row()
                .gap(ui(8.))
                .child(button(
                    "install-back",
                    tr("ui.back"),
                    false,
                    c,
                    |s, _, _| s.ui.stage = Stage::Choose,
                ))
                .child(button(
                    "install-proxy",
                    tr("guide.proxy"),
                    false,
                    c,
                    move |s, w, c| {
                        let path =
                            s.ui.field
                                .as_ref()
                                .map(|field| field.text(c))
                                .unwrap_or_default();
                        s.dismiss(w, c);
                        s.toggle_settings(w, c);
                        s.ui.retry_after_settings = Some((i, path));
                        if let Some(settings) = s.settings() {
                            settings.update(c, |v, c| v.show(settings::Tab::Proxy, c));
                        }
                    },
                ))
                .child(button(
                    "install-retry",
                    tr("guide.retry"),
                    true,
                    c,
                    move |s, _, c| s.start_install(i, c),
                )),
        ),
        _ => body,
    }
}
