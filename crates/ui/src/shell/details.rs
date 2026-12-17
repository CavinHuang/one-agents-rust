//! Window-local UI states. Preview actions never touch system settings or launch a process.
use super::{widgets::ui, workbench::*, *};
use gpui_kit::{Div, rgba};
use std::time::Duration;

fn phases() -> [&'static str; 12] {
    [
        tr("status.ready"),
        tr("extra.think"),
        tr("extra.tool"),
        tr("extra.child"),
        tr("extra.input"),
        tr("extra.authfail"),
        tr("extra.limit"),
        tr("extra.bg"),
        tr("extra.approve"),
        tr("extra.done"),
        tr("extra.error"),
        tr("extra.init"),
    ]
}
pub(super) fn phase(item: &Session) -> String {
    if item.activity.phase == 0 {
        widgets::status_text(item.status)
    } else {
        phases()[item.activity.phase].into()
    }
}
impl AppShell {
    pub(super) fn auto_handoff(&mut self, w: &mut Window, c: &mut Ctx) {
        if let Some(agent) = self.default_target(false) {
            let (p, i) = self.data.focused;
            self.data.projects[p].sessions[i].activity.snooze_until = 101;
            self.continue_session(
                placeholder::Continuation::Handoff,
                agent,
                String::new(),
                true,
                w,
                c,
            );
            self.notice(tr("extra.fallback"), c)
        }
    }
    pub(super) fn drop_path(&mut self, path: String, folder: bool, w: &mut Window, c: &mut Ctx) {
        if path.is_empty() || self.ui.permissions[1] != 1 {
            self.show(Panel::DropBlocked, w, c);
            self.ui.drop_source = path;
        } else if folder {
            self.open_directory(path, w, c)
        } else {
            self.insert_draft(&path, w, c)
        }
    }
}
pub(super) fn status(s: &AppShell, item: &Session, c: &Ctx) -> Option<Div> {
    if item.agent.name == "Shell" && s.ui.background.is_none() {
        return None;
    }
    let count = item.prompts.len();
    Some(
        row()
            .w_full()
            .flex_shrink_0()
            .gap(ui(8.))
            .px(ui(10.))
            .h(ui(28.))
            .bg(rgba(0x15162188))
            .when(item.agent.name != "Shell", |el| {
                el.child(click(
                    row()
                        .gap(ui(7.))
                        .flex_1()
                        .min_w_0()
                        .child(txt(format!("●  {}", phase(item)), 11., 0x86dcc7))
                        .child(
                            muted(format!(
                                "{} {}%   ·   {} 94%   ·   {} t/s   ·   ${:.3}  ⌃",
                                tr("extra.context"),
                                item.activity.context,
                                tr("dashboard.cache"),
                                if item.status == SessionStatus::Running {
                                    42
                                } else {
                                    0
                                },
                                count as f64 * 0.032
                            ))
                            .truncate(),
                        ),
                    "telemetry",
                    c,
                    |s, w, c| s.show(Panel::Telemetry, w, c),
                ))
            })
            .when_some(s.ui.background, |el, i| {
                el.child(click(
                    muted(format!(
                        "{} {}%",
                        s.data.agents[i].name,
                        s.ui.install_progress * 10
                    )),
                    "background-install",
                    c,
                    |s, w, c| s.show(Panel::Guide, w, c),
                ))
            }),
    )
}
pub(super) fn warning(item: &Session, c: &Ctx) -> Option<Div> {
    let n = item.activity.context;
    if n < 75 || n < item.activity.snooze_until {
        return None;
    }
    Some(
        row()
            .gap(ui(7.))
            .p(ui(7.))
            .flex_wrap()
            .bg(rgba(0xf8bb7317))
            .child(txt(
                format!(
                    "{} {}%  ·  {}",
                    tr("extra.context"),
                    n,
                    if n >= 90 {
                        tr("extra.critical")
                    } else {
                        tr("extra.suggest")
                    }
                ),
                12.,
                0xffca84,
            ))
            .child(spacer())
            .child(button(
                "snooze",
                tr("extra.later"),
                false,
                c,
                move |s, _, _| {
                    let (p, i) = s.data.focused;
                    s.data.projects[p].sessions[i].activity.snooze_until =
                        if n < 90 { 90 } else { 98 };
                },
            ))
            .child(button(
                "context-handoff",
                tr("session.handoff"),
                true,
                c,
                |s, w, c| s.show(Panel::Handoff, w, c),
            )),
    )
}
pub(super) fn metrics(s: &AppShell, body: Div, c: &Ctx) -> Div {
    let Some(item) = s.data.focused_session() else {
        return body;
    };
    let n = item.prompts.len();
    let a = &item.activity;
    body.child(muted(format!(
        "{}   ·   {}   ·   {}",
        item.agent.name,
        item.running_for,
        tr("ui.sample")
    )))
    .child(
        frame()
            .gap(ui(8.))
            .p(ui(12.))
            .child(bold(
                format!(
                    "{}  {}%    ·    {} / 200K",
                    tr("extra.context"),
                    a.context,
                    a.context * 2000
                ),
                13.,
            ))
            .child(
                div().h(ui(5.)).bg(rgba(0xffffff19)).child(
                    div()
                        .h_full()
                        .w(gpui_kit::relative(a.context as f32 / 100.))
                        .bg(rgba(0xb7a1ffff)),
                ),
            )
            .child(muted(format!(
                "{} 94%   ·   {}  {}   ·   {}  {}",
                tr("dashboard.cache"),
                tr("ui.input"),
                n * 1200,
                tr("ui.output"),
                n * 260
            )))
            .child(muted(format!(
                "{}  ${:.3}   ·   {}  ${:.3}   ·   {}  {}%",
                tr("ui.cost"),
                n as f64 * 0.032,
                tr("extra.turn"),
                if n == 0 { 0. } else { 0.032 },
                tr("ui.account_quota"),
                s.data.quota.remaining_percent.unwrap_or_default()
            ))),
    )
    .child(muted(tr("extra.phase")))
    .child(
        row()
            .flex_wrap()
            .gap(ui(5.))
            .children(phases().into_iter().enumerate().map(|(i, label)| {
                button(("phase", i), label, a.phase == i, c, move |s, w, c| {
                    let (p, j) = s.data.focused;
                    let item = &mut s.data.projects[p].sessions[j];
                    item.activity.phase = i;
                    item.status = match i {
                        1..=3 | 7 | 11 => SessionStatus::Running,
                        4 | 8 => SessionStatus::Waiting,
                        5 | 6 | 10 => SessionStatus::Stopped,
                        _ => SessionStatus::Ready,
                    };
                    s.dismiss(w, c)
                })
            })),
    )
    .child(
        row()
            .gap(ui(5.))
            .child(muted(tr("extra.context")))
            .children([0, 75, 90, 98].into_iter().map(|n| {
                button(("context", n), format!("{n}%"), false, c, move |s, w, c| {
                    let (p, i) = s.data.focused;
                    let a = &mut s.data.projects[p].sessions[i].activity;
                    a.context = n;
                    a.snooze_until = 0;
                    s.dismiss(w, c);
                    if n >= 98 {
                        s.auto_handoff(w, c)
                    }
                })
            })),
    )
    .child(button(
        "metric-dashboard",
        tr("nav.dashboard"),
        true,
        c,
        |s, _, c| s.navigate(Route::Dashboard, c),
    ))
}
pub(super) fn history(s: &AppShell, body: Div, c: &Ctx) -> Div {
    let current = s.data.focused_session().map(|s| s.id);
    let mut list = col()
        .id("history-groups")
        .overflow_y_scroll()
        .max_h(px(345.))
        .gap(ui(8.));
    for (heading, items) in [
        (
            tr("ui.active_sessions"),
            s.data.sessions().collect::<Vec<_>>(),
        ),
        (
            tr("extra.archived"),
            s.ui.closed.iter().rev().map(|(_, s)| s).collect(),
        ),
    ] {
        list = list.child(muted(format!("{}  {heading}", items.len())));
        for item in items {
            let id = item.id;
            list = list.child(
                row()
                    .gap(ui(5.))
                    .flex_shrink_0()
                    .child(click(
                        col()
                            .flex_1()
                            .min_w_0()
                            .p(ui(6.))
                            .child(
                                bold(item.title.as_ref().unwrap_or(&item.agent.name), 13.)
                                    .truncate(),
                            )
                            .child(muted(format!(
                                "{} · {}  ·  {}h",
                                item.agent.name,
                                item.prompts.len(),
                                item.updated_hours_ago
                            ))),
                        ("history-open", id),
                        c,
                        move |s, w, c| {
                            s.jump_to_session(id, None, w, c);
                            s.show(Panel::Prompts, w, c)
                        },
                    ))
                    .child(button(
                        ("history-id", id),
                        format!("#{} ⧉", id + 1),
                        Some(id) == current,
                        c,
                        move |s, _, c| {
                            copy((id + 1).to_string(), c);
                            s.notice(tr("ui.copied"), c)
                        },
                    )),
            );
        }
    }
    body.child(list)
}
pub(super) fn pricing(body: Div, c: &Ctx) -> Div {
    body.child(muted(tr("extra.sources")))
        .child(bold(tr("extra.rates"), 13.))
        .children(
            [
                (tr("ui.input"), "3.00"),
                (tr("ui.output"), "15.00"),
                (tr("extra.read"), "0.30"),
                (tr("extra.write"), "3.75"),
            ]
            .map(|(k, v)| {
                row()
                    .child(muted(k))
                    .child(spacer())
                    .child(bold(format!("${v}"), 13.))
            }),
        )
        .child(button(
            "pricing-done",
            tr("ui.done"),
            true,
            c,
            AppShell::dismiss,
        ))
}
#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Update {
    #[default]
    Idle,
    Checking,
    Download(u8),
    Installing,
    Restart,
    Failed,
    Current,
}
impl AppShell {
    pub(super) fn check_version(&mut self, available: bool, c: &mut Ctx) {
        self.ui.update = Update::Checking;
        let invalid = !self.prefs.proxy.valid(&self.ui.proxy_fields[0]);
        self.ui.update_task = Some(c.spawn(async move |view, c| {
            for n in 0..=7 {
                c.background_executor()
                    .timer(Duration::from_millis(350))
                    .await;
                let state = if invalid {
                    Update::Failed
                } else if !available {
                    Update::Current
                } else {
                    match n {
                        0..=5 => Update::Download(n * 20),
                        6 => Update::Installing,
                        _ => Update::Restart,
                    }
                };
                if view
                    .update(c, |s, c| {
                        s.ui.update = state;
                        c.notify()
                    })
                    .is_err()
                    || invalid
                    || !available
                {
                    break;
                }
            }
        }));
        c.notify()
    }
}
pub(super) fn updates(s: &AppShell, body: Div, c: &Ctx) -> Div {
    use Update::*;
    let state = s.ui.update;
    let status = match state {
        Idle => tr("ui.sample"),
        Checking => tr("extra.check"),
        Download(_) => tr("extra.download"),
        Installing => tr("extra.install"),
        Restart => tr("extra.restart"),
        Current => tr("extra.current"),
        Failed => tr("guide.failed"),
    };
    body.child(bold(
        format!("OneRust  v{}", env!("CARGO_PKG_VERSION")),
        16.,
    ))
    .child(muted(status))
    .when_some(
        if let Download(n) = state {
            Some(n)
        } else {
            None
        },
        |el, n| {
            el.child(bold(format!("{n}%"), 12.)).child(
                div().h(ui(5.)).bg(rgba(0xffffff22)).child(
                    div()
                        .h_full()
                        .w(gpui_kit::relative(n as f32 / 100.))
                        .bg(rgba(0xb899ffff)),
                ),
            )
        },
    )
    .when(matches!(state, Idle | Current | Failed), |el| {
        el.child(button(
            "check-update",
            if state == Failed {
                tr("guide.retry")
            } else {
                tr("ui.check_for_updates")
            },
            true,
            c,
            |s, _, c| s.check_version(true, c),
        ))
        .child(button(
            "current-version",
            tr("extra.current"),
            false,
            c,
            |s, _, c| s.check_version(false, c),
        ))
    })
    .when(matches!(state, Checking | Download(_)), |el| {
        el.child(button(
            "stop-update",
            tr("ui.cancel"),
            false,
            c,
            |s, _, _| {
                s.ui.update_task = None;
                s.ui.update = Idle
            },
        ))
    })
    .when(state == Restart, |el| {
        el.child(button(
            "restart-preview",
            tr("extra.restart"),
            true,
            c,
            |s, w, c| {
                s.ui.update = Current;
                s.dismiss(w, c);
                s.notice(tr("extra.current"), c)
            },
        ))
    })
    .when(state == Failed, |el| {
        el.child(button(
            "update-proxy",
            tr("guide.proxy"),
            false,
            c,
            |s, w, c| {
                s.toggle_settings(w, c);
                s.ui.return_to_update = true;
                if let Some(view) = s.settings() {
                    view.update(c, |v, c| v.show(settings::Tab::Proxy, c))
                }
            },
        ))
    })
}
pub(super) fn blocked(s: &AppShell, body: Div, c: &Ctx) -> Div {
    body.child(muted(s.ui.drop_source.clone()).truncate())
        .child(muted(tr("extra.drophelp")))
        .child(button(
            "drop-settings",
            tr("ui.file_access"),
            true,
            c,
            |s, w, c| {
                s.toggle_settings(w, c);
                if let Some(view) = s.settings() {
                    view.update(c, |v, c| v.show(settings::Tab::System, c))
                }
            },
        ))
        .child(button(
            "drop-cancel",
            tr("ui.cancel"),
            false,
            c,
            AppShell::dismiss,
        ))
}
pub(super) fn samples(_s: &AppShell, body: Div, c: &Ctx) -> Div {
    body.child(muted(tr("ui.preview_only_no_system_changes")))
        .child(button(
            "zero-tools",
            tr("extra.zero"),
            false,
            c,
            |s, w, c| {
                s.show(Panel::Guide, w, c);
                s.ui.option = 2;
            },
        ))
        .child(muted(tr("extra.blocked")))
        .child(
            row().gap(ui(5.)).flex_wrap().children(
                [
                    (if cfg!(windows) { "Explorer" } else { "Finder" }),
                    "Mail",
                    "WeChat",
                    "Feishu",
                    "Photos",
                    "Notes",
                    "DingTalk",
                    "Messages",
                ]
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    button(("source", i), name, false, c, move |s, w, c| {
                        s.show(Panel::DropBlocked, w, c);
                        s.ui.drop_source = name.into()
                    })
                }),
            ),
        )
        .child(button(
            "sample-update",
            tr("ui.check_for_updates"),
            false,
            c,
            |s, w, c| s.show(Panel::Update, w, c),
        ))
}
