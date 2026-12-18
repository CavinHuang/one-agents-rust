//! Local handoff, fork and review flows. No CLI or filesystem access.
use super::{widgets::ui, workbench::*, *};
use crate::placeholder::{Continuation, SessionSource};
use gpui_kit::{Div, rgba};
use std::time::Duration;

pub(super) struct PendingHandoff {
    pub(super) parent: usize,
    agent: usize,
    goal: String,
    ready: bool,
    _timer: gpui_kit::Task<()>,
}

impl AppShell {
    pub(super) fn prepare_handoff(
        &mut self,
        agent: usize,
        goal: String,
        w: &mut Window,
        c: &mut Ctx,
    ) {
        let Some(session) = self.data.focused_session() else {
            return;
        };
        let parent = session.id;
        self.dismiss(w, c);
        if self.route != Route::Workspace {
            self.navigate(Route::Workspace, c);
        }
        let timer = c.spawn_in(w, async move |view, c| {
            c.background_executor().timer(Duration::from_secs(3)).await;
            let _ = view.update_in(c, |shell, w, c| {
                // During a route change, keep the result for this source
                // but never steal focus from a file editor, dashboard, matrix
                // or a form that the user intentionally opened.
                if shell.route == Route::Workspace
                    && shell.ui.panel.is_none()
                    && shell.settings.is_none()
                    && shell.palette.is_none()
                    && shell.menu.is_none()
                    && shell.ui.find.is_none()
                {
                    shell.finish_handoff(w, c)
                } else if let Some(job) = shell.ui.handoff.as_mut() {
                    job.ready = true;
                    c.notify();
                }
            });
        });
        self.ui.handoff = Some(PendingHandoff {
            parent,
            agent,
            goal,
            ready: false,
            _timer: timer,
        });
        c.notify();
    }
    pub(super) fn cancel_handoff(&mut self, c: &mut Ctx) {
        self.ui.handoff = None;
        self.notice(tr("flow.cancelled"), c);
    }
    fn finish_handoff(&mut self, w: &mut Window, c: &mut Ctx) {
        let Some(job) = self.ui.handoff.take() else {
            return;
        };
        if self
            .data
            .focused_session()
            .is_some_and(|s| s.id == job.parent)
        {
            self.continue_session(Continuation::Handoff, job.agent, job.goal, true, w, c)
        }
    }

    pub(super) fn targets(&self, review: bool) -> impl Iterator<Item = usize> + '_ {
        let current = self.data.focused_session();
        self.data
            .agents
            .iter()
            .take(placeholder::SHELL)
            .enumerate()
            .filter(move |(i, a)| {
                self.ui.installed[*i]
                    && current.is_some_and(|s| {
                        s.agent.name != "Shell" && (!review || s.agent.name != a.name)
                    })
            })
            .map(|(i, _)| i)
    }

    pub(super) fn default_target(&self, review: bool) -> Option<usize> {
        let src = self.data.focused_session()?;
        self.targets(review)
            .min_by_key(|&i| self.data.agents[i].name != src.agent.name)
    }

    pub(super) fn fork_session(&mut self, w: &mut Window, c: &mut Ctx) {
        let Some(agent) = self.default_target(false).filter(|&i| {
            self.data
                .focused_session()
                .is_some_and(|s| s.agent.name == self.data.agents[i].name)
        }) else {
            self.notice(tr("flow.no_target"), c);
            return;
        };
        self.continue_session(Continuation::Fork, agent, String::new(), true, w, c);
    }

    pub(super) fn continue_session(
        &mut self,
        kind: Continuation,
        agent: usize,
        focus: String,
        full: bool,
        w: &mut Window,
        c: &mut Ctx,
    ) {
        let review = kind == Continuation::Review;
        if !self.targets(review).any(|i| i == agent) {
            self.notice(tr("flow.no_target"), c);
            return;
        }
        let Some(src) = self.data.focused_session() else {
            return;
        };
        let full = !review || full;
        let first = if full {
            0
        } else {
            src.prompts.len().saturating_sub(1)
        };
        let prompts = src.prompts[first..].to_vec();
        let images = src
            .attachments
            .sent
            .iter()
            .filter_map(|(&n, images)| Some((n.checked_sub(first)?, images.clone())))
            .collect();
        let same_agent = src.agent.name == self.data.agents[agent].name;
        let account = same_agent.then(|| src.account.clone()).flatten();
        let mode = if same_agent { src.mode } else { 0 };
        let delay = Duration::from_millis(1200);
        let source = SessionSource {
            parent: src.id,
            title: name(src).to_string(),
            kind,
            focus,
            full,
            inherited: prompts.len(),
            diff: self
                .data
                .focused_project()
                .and_then(|p| files::patch(&p.path, c)),
            ready_at: c.background_executor().now() + delay,
        };
        let title = format!("{} · {}", label(kind), source.title);
        self.dismiss(w, c);
        self.launch(self.data.focused.0, agent, c);
        let (p, i) = self.data.focused;
        let dest = &mut self.data.projects[p].sessions[i];
        dest.account = account;
        dest.mode = mode;
        dest.automatic_title = Some(title.clone());
        dest.title = Some(title);
        dest.prompts = prompts;
        dest.attachments.sent = images;
        if !source.focus.is_empty() {
            dest.prompts.push(source.focus.clone());
        }
        dest.activity.fork_native = kind == Continuation::Fork
            && matches!(dest.agent.name.as_str(), "Codex" | "Claude Code");
        dest.source = Some(source);
        if review {
            self.step(3);
            // Refresh whichever window holds the child when the sample plan is ready.
            c.spawn(async move |_, c| {
                c.background_executor().timer(delay).await;
                c.update(|c| c.refresh_windows());
            })
            .detach();
        }
    }

    pub(super) fn go_to_parent(&mut self, send: bool, w: &mut Window, c: &mut Ctx) {
        let Some(child) = self.data.focused_session() else {
            return;
        };
        let Some(link) = child.source.as_ref() else {
            return;
        };
        let parent = link.parent;
        if send && (link.kind != Continuation::Review || !ready(link, c)) {
            self.notice(tr("flow.pending"), c);
            return;
        }
        let feedback = send.then(|| {
            format!(
                "{} · {}\n{}",
                tr("ui.review_feedback"),
                child.agent.name,
                plan(child, link)
            )
        });
        self.jump_to_session(parent, feedback.as_deref(), w, c);
    }
}

fn name(session: &Session) -> &str {
    session.title.as_deref().unwrap_or(&session.agent.name)
}
pub(super) fn label(kind: Continuation) -> &'static str {
    match kind {
        Continuation::Fork => tr("session.fork"),
        Continuation::Handoff => tr("session.handoff"),
        Continuation::Review => tr("ui.review"),
    }
}
fn ready(link: &SessionSource, c: &Ctx) -> bool {
    c.background_executor().now() >= link.ready_at
}
fn plan(session: &Session, link: &SessionSource) -> String {
    let task = if link.focus.is_empty() {
        session
            .prompts
            .get(..link.inherited)
            .and_then(|rows| rows.last())
            .map_or(link.title.as_str(), String::as_str)
    } else {
        &link.focus
    };
    format!("{}\n{}\n{}", tr("flow.sample"), task, tr("flow.checks"))
}

pub(super) fn banner(s: &AppShell, session: &Session, c: &Ctx) -> Option<Div> {
    if let Some(job) = s.ui.handoff.as_ref().filter(|job| job.parent == session.id) {
        let target = &s.data.agents[job.agent];
        return Some(
            row()
                .gap(ui(8.))
                .p(ui(9.))
                .flex_shrink_0()
                .flex_wrap()
                .bg(rgba(0xc9a7f81a))
                .border_b_1()
                .border_color(rgba(0xc9a7f835))
                .child(widgets::agent_mark(target, 16.))
                .child(bold(
                    if job.ready {
                        tr("ui.ready")
                    } else {
                        tr("flow.preparing")
                    },
                    12.,
                ))
                .child(
                    muted(format!("→  {}", target.name))
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .child(button(
                    "cancel-handoff",
                    tr("ui.cancel"),
                    false,
                    c,
                    |s, _, c| s.cancel_handoff(c),
                ))
                .child(button(
                    "skip-handoff",
                    if job.ready {
                        tr("flow.finish_handoff")
                    } else {
                        tr("flow.skip")
                    },
                    true,
                    c,
                    AppShell::finish_handoff,
                )),
        );
    }
    let mut children = s
        .data
        .sessions()
        .filter(|item| {
            item.source
                .as_ref()
                .is_some_and(|link| link.parent == session.id)
        })
        .peekable();
    if session.source.is_none()
        && children.peek().is_none()
        && !s.ui.closed.iter().any(|(_, item)| {
            item.source
                .as_ref()
                .is_some_and(|link| link.parent == session.id)
        })
    {
        return None;
    }
    let mut banner = col()
        .flex_shrink_0()
        .w_full()
        .p(ui(8.))
        .gap(ui(5.))
        .bg(rgba(0xc9a7f813))
        .border_b_1()
        .border_color(rgba(0xc9a7f835));
    let mut actions = row().gap(ui(6.)).flex_wrap();
    if let Some(link) = &session.source {
        let review = link.kind == Continuation::Review;
        let archived = s.ui.closed.iter().any(|(_, item)| item.id == link.parent);
        let title = s
            .data
            .sessions()
            .find(|i| i.id == link.parent)
            .map_or(link.title.as_str(), name);
        let status = if review {
            tr("ui.plan_first")
        } else {
            tr("flow.from")
        };
        actions = actions
            .child(txt(
                if link.kind == Continuation::Fork {
                    if session.activity.fork_native {
                        tr("extra.native")
                    } else {
                        tr("extra.soft")
                    }
                } else {
                    label(link.kind)
                },
                12.,
                0xcdb2fa,
            ))
            .child(
                muted(format!("{status} · {title}"))
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            .child(button(
                "source-session",
                if archived {
                    tr("flow.restore_parent")
                } else {
                    tr("ui.source_session")
                },
                false,
                c,
                |s, w, c| s.go_to_parent(false, w, c),
            ))
            .child(button(
                "view-brief",
                format!(
                    "{}{}",
                    document_title(s),
                    if review && ready(link, c) { " ✓" } else { "" }
                ),
                false,
                c,
                |s, w, c| s.show(Panel::Document, w, c),
            ));
        if review {
            actions = actions.child(button(
                "send-back",
                tr("ui.return_feedback"),
                ready(link, c),
                c,
                |s, w, c| s.go_to_parent(true, w, c),
            ))
        }
    } else {
        actions = actions
            .child(bold(tr("flow.branches"), 12.))
            .child(spacer());
    }
    banner = banner.child(actions.child(button(
        "lineage",
        tr("flow.timeline"),
        false,
        c,
        |s, w, c| s.show(Panel::Timeline, w, c),
    )));
    if let Some(child) = children.last() {
        let id = child.id;
        let handed = child
            .source
            .as_ref()
            .is_some_and(|l| l.kind == Continuation::Handoff);
        banner = banner.child(
            row()
                .gap(ui(6.))
                .child(
                    muted(format!("↳  {}  ·  {}", child.agent.name, name(child)))
                        .flex_1()
                        .truncate(),
                )
                .child(button(
                    "go-child",
                    tr("flow.go_child"),
                    true,
                    c,
                    move |s, w, c| s.jump_to_session(id, None, w, c),
                ))
                .when(handed, |el| {
                    el.child(button(
                        "close-old",
                        tr("flow.close_old"),
                        false,
                        c,
                        move |s, w, c| {
                            let old = s.data.focused;
                            s.close_session(old, c);
                            s.jump_to_session(id, None, w, c)
                        },
                    ))
                }),
        );
    }
    Some(banner)
}

pub(super) fn document_title(s: &AppShell) -> &'static str {
    if s.data
        .focused_session()
        .and_then(|s| s.source.as_ref())
        .is_some_and(|l| l.kind == Continuation::Review)
    {
        tr("flow.report")
    } else {
        tr("flow.doc")
    }
}

pub(super) fn document(s: &AppShell, body: Div, c: &Ctx) -> Div {
    let Some(session) = s.data.focused_session() else {
        return body;
    };
    let Some(link) = session.source.as_ref() else {
        return body;
    };
    let review = link.kind == Continuation::Review;
    let pending = review && !ready(link, c);
    let project = s.data.focused_project().unwrap();
    let mut sections = vec![
        (
            tr("flow.from"),
            format!(
                "{}  →  {}\n{}",
                link.title, session.agent.name, project.path
            ),
        ),
        (
            tr("ui.prompt_history"),
            session
                .prompts
                .iter()
                .take(link.inherited)
                .enumerate()
                .map(|(i, t)| format!("{}. {t}", i + 1))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
    ];
    if !link.focus.is_empty() {
        sections.push((
            if review {
                tr("flow.focus")
            } else {
                tr("ui.goal_for_the_next_stage")
            },
            link.focus.clone(),
        ));
    }
    if review {
        sections.push((
            if link.full {
                tr("ui.entire_session")
            } else {
                tr("ui.recent_changes")
            },
            if pending {
                tr("flow.pending").into()
            } else {
                plan(session, link)
            },
        ));
    }
    sections.retain(|(_, value)| !value.is_empty());
    let mut copied = sections
        .iter()
        .map(|(k, v)| format!("{k}\n{v}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let changes = link.diff.as_ref().map(|diff| {
        copied.push_str("\n\n");
        copied.push_str(diff);
        frame()
            .flex_shrink_0()
            .p(ui(8.))
            .child(txt("README.md · Diff", 11.5, 0xcab0fc).mb(ui(5.)))
            .children(diff.lines().map(|line| files::patch_line(line, c)))
    });
    body.child(
        col()
            .id("brief-content")
            .test_support()
            .overflow_y_scroll()
            .max_h(px(305.))
            .gap(ui(10.))
            .children(sections.into_iter().map(|(key, value)| {
                frame()
                    .p(ui(11.))
                    .flex_shrink_0()
                    .gap(ui(5.))
                    .child(txt(key, 11.5, 0xcab0fc))
                    .child(txt(value, 13., 0xe4e6ef).whitespace_normal())
            }))
            .children(changes),
    )
    .child(
        row()
            .gap(ui(6.))
            .child(button(
                "copy-brief",
                tr("ui.copy"),
                false,
                c,
                move |s, _, c| {
                    copy(copied.clone(), c);
                    s.notice(tr("ui.copied"), c)
                },
            ))
            .child(spacer())
            .when(review && !pending, |el| {
                el.child(button(
                    "return-plan",
                    tr("ui.return_feedback"),
                    true,
                    c,
                    |s, w, c| s.go_to_parent(true, w, c),
                ))
            })
            .child(button(
                "brief-done",
                tr("ui.done"),
                !review,
                c,
                AppShell::dismiss,
            )),
    )
}

pub(super) fn timeline(s: &AppShell, body: Div, c: &Ctx) -> Div {
    let Some(current) = s.data.focused_session() else {
        return body;
    };
    let mut rows = s
        .data
        .sessions()
        .map(|item| (item, false))
        .chain(s.ui.closed.iter().map(|(_, item)| (item, true)))
        .collect::<Vec<_>>();
    rows.sort_by_key(|(item, _)| item.id);
    // A child's ID is always newer than its parent's. Also group siblings
    // whose parent has been cleared from the restore history.
    let mut roots = std::collections::HashMap::new();
    for (item, _) in &rows {
        let root = item.source.as_ref().map_or(item.id, |link| {
            *roots.get(&link.parent).unwrap_or(&link.parent)
        });
        roots.insert(item.id, root);
    }
    let root = roots[&current.id];
    body.child(
        col()
            .id("session-tree")
            .test_support()
            .max_h(px(340.))
            .overflow_y_scroll()
            .gap(ui(6.))
            .children(
                rows.into_iter()
                    .filter(|(item, _)| roots[&item.id] == root)
                    .map(|(item, archived)| {
                        let id = item.id;
                        let source = item.source.as_ref().map_or_else(
                            || format!("#{}  ·  {}", id + 1, item.agent.name),
                            |link| {
                                format!(
                                    "#{} → #{}   {}  ·  {}",
                                    link.parent + 1,
                                    id + 1,
                                    label(link.kind),
                                    item.agent.name
                                )
                            },
                        );
                        let action = if archived {
                            tr("ui.restore_session")
                        } else if current.id == id {
                            tr("ui.current_session")
                        } else {
                            tr("ui.focus")
                        };
                        frame().flex_shrink_0().p(ui(9.)).child(
                            row()
                                .gap(ui(9.))
                                .child(
                                    col()
                                        .min_w_0()
                                        .flex_1()
                                        .child(muted(source))
                                        .child(bold(name(item), 13.).truncate()),
                                )
                                .child(button(
                                    ("lineage-node", id),
                                    action,
                                    id == current.id,
                                    c,
                                    move |s, w, c| s.jump_to_session(id, None, w, c),
                                )),
                        )
                    }),
            ),
    )
}
