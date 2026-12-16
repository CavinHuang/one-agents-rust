//! Cross-window navigation for the local preview. The registry owns no views.
//! Session IDs stay stable when a project is reordered or a session moves.
use super::widgets::ui;
use super::{workbench::*, *};
use crate::placeholder::Project;
use gpui_kit::{AnyWindowHandle, Global, WeakEntity};

#[derive(Default)]
struct Registry {
    next_id: usize,
    windows: Vec<(AnyWindowHandle, WeakEntity<AppShell>)>,
}
impl Global for Registry {}

pub(super) fn next_id(cx: &mut Ctx) -> usize {
    let r = cx.default_global::<Registry>();
    let id = r.next_id;
    r.next_id += 1;
    id
}
pub(super) fn register(w: &Window, cx: &mut Ctx) {
    let weak = cx.entity().downgrade();
    let r = cx.default_global::<Registry>();
    r.windows.retain(|(_, view)| view.upgrade().is_some());
    r.windows.push((w.window_handle(), weak));
}

#[derive(Clone)]
struct RemoteSession {
    view: WeakEntity<AppShell>,
    window: AnyWindowHandle,
    id: usize,
    label: String,
}
fn other_sessions(c: &Ctx) -> Vec<RemoteSession> {
    let mut sessions = Vec::new();
    let Some(registry) = c.try_global::<Registry>() else {
        return sessions;
    };
    for (window, weak) in &registry.windows {
        let Some(view) = weak.upgrade() else { continue };
        if view == c.entity() {
            continue;
        }
        for p in &view.read(c).data.projects {
            sessions.extend(p.sessions.iter().map(|session| RemoteSession {
                view: weak.clone(),
                window: *window,
                id: session.id,
                label: format!(
                    "{} · {}",
                    session.agent.name,
                    session.title.as_ref().unwrap_or(&p.name)
                ),
            }))
        }
    }
    sessions
}
impl AppShell {
    fn locate(&self, id: usize) -> Option<Location> {
        self.data
            .projects
            .iter()
            .enumerate()
            .find_map(|(p, project)| {
                project
                    .sessions
                    .iter()
                    .position(|s| s.id == id)
                    .map(|i| (p, i))
            })
    }
    fn visit(&mut self, target: &RemoteSession, bring_here: bool, w: &mut Window, c: &mut Ctx) {
        let result = c.update_window(target.window, |_, other, c| {
            let view = target.view.upgrade()?;
            view.update(c, |source, c| {
                let at = source.locate(target.id)?;
                if !bring_here {
                    source.select(at, c);
                    other.activate_window();
                    return Some(None);
                }
                let p = &source.data.projects[at.0];
                let project = Project {
                    path: p.path.clone(),
                    name: p.name.clone(),
                    tint: p.tint,
                    pinned: false,
                    collapsed: false,
                    sessions: vec![],
                };
                source.close_menu(c);
                source.close_palette(other, c);
                source.close_settings(other, c);
                let session = source.detach_session(at, c)?;
                Some(Some((project, session)))
            })
        });
        self.dismiss(w, c);
        match result {
            Ok(Some(Some((project, session)))) => {
                let pi = self
                    .data
                    .projects
                    .iter()
                    .position(|p| p.path == project.path)
                    .unwrap_or_else(|| {
                        self.data.projects.push(project);
                        self.data.projects.len() - 1
                    });
                let sessions = &mut self.data.projects[pi].sessions;
                let at = (pi, sessions.len());
                sessions.push(session);
                self.select(at, c)
            }
            Ok(Some(None)) => {}
            _ => self.notice(tr("ui.session_moved_or_closed"), c),
        }
    }
}

pub(super) fn list(c: &Ctx) -> Option<AnyElement> {
    let sessions = other_sessions(c);
    if sessions.is_empty() {
        return None;
    }
    Some(
        col()
            .gap(ui(6.))
            .child(muted(tr("ui.sessions_in_other_windows")))
            .child(
                col()
                    .id("other-windows")
                    .test_support()
                    .overflow_y_scroll()
                    .max_h(px(175.))
                    .gap(ui(5.))
                    .children(sessions.into_iter().map(|target| {
                        let focus = target.clone();
                        row()
                            .h(ui(36.))
                            .flex_shrink_0()
                            .gap(ui(6.))
                            .child(bold(&target.label, 12.).flex_1().truncate())
                            .child(button(
                                ("focus-window", target.id),
                                tr("ui.focus"),
                                false,
                                c,
                                move |s, w, c| s.visit(&focus, false, w, c),
                            ))
                            .child(button(
                                ("move-here", target.id),
                                tr("ui.move_here"),
                                true,
                                c,
                                move |s, w, c| s.visit(&target, true, w, c),
                            ))
                    })),
            )
            .into_any_element(),
    )
}

impl AppShell {
    // A review may outlive its parent or move to another window. Never
    // substitute the last closed session for the requested stable ID.
    fn resume_link(
        &mut self,
        id: usize,
        feedback: Option<&str>,
        w: &mut Window,
        c: &mut Ctx,
    ) -> bool {
        let at = if let Some(at) = self.locate(id) {
            at
        } else {
            let Some(pos) = self.ui.closed.iter().position(|(_, s)| s.id == id) else {
                return false;
            };
            let Some(pi) = self
                .data
                .projects
                .iter()
                .position(|p| p.path == self.ui.closed[pos].0)
            else {
                return false;
            };
            let (_, session) = self.ui.closed.remove(pos);
            let sessions = &mut self.data.projects[pi].sessions;
            sessions.push(session);
            (pi, sessions.len() - 1)
        };
        if let Some(text) = feedback {
            let draft = &mut self.data.projects[at.0].sessions[at.1].draft;
            if !draft.is_empty() && !draft.ends_with('\n') {
                draft.push('\n')
            }
            draft.push_str(text);
        }
        self.dismiss(w, c);
        self.select(at, c);
        if feedback.is_some() {
            self.notice(tr("flow.returned"), c)
        }
        true
    }
    pub(super) fn jump_to_session(
        &mut self,
        id: usize,
        feedback: Option<&str>,
        w: &mut Window,
        c: &mut Ctx,
    ) {
        if self.resume_link(id, feedback, w, c) {
            return;
        }
        let target = c.try_global::<Registry>().and_then(|registry| {
            registry.windows.iter().find_map(|(window, weak)| {
                let view = weak.upgrade()?;
                if view == c.entity() {
                    return None;
                }
                let other = view.read(c);
                (other.locate(id).is_some() || other.ui.closed.iter().any(|(_, s)| s.id == id))
                    .then_some((*window, view))
            })
        });
        if let Some((window, view)) = target
            && c.update_window(window, |_, other, c| {
                view.update(c, |s, c| {
                    s.close_menu(c);
                    s.close_palette(other, c);
                    s.close_settings(other, c);
                    let found = s.resume_link(id, feedback, other, c);
                    if found {
                        other.activate_window()
                    }
                    found
                })
            })
            .unwrap_or(false)
        {
            self.dismiss(w, c);
            return;
        }
        self.notice(tr("ui.source_session_closed"), c);
    }
}
