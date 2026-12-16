//! The strips at the window's right edge, one for each agent that has a
//! session waiting for the user. They say so from the corner of the eye, in
//! the agent's color, and name the agent when the pointer rests on them.
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyElement, Bounds, ElementId, Hsla, PaintQuad, Pixels, Styled, TestSupportExt as _, Window,
    canvas, div, fill, point, prelude::*, px, size,
};
use rust_i18n::t;

use super::{AppShell, prefs::EdgeStrips};
use crate::placeholder::{Agent, Session, SessionStatus, Snapshot};

/// How far below the top of the window the first strip starts.
const TOP: f32 = 50.;
/// What the window shows of a strip.
const WIDTH: f32 = 9.;
const HEIGHT: f32 = 34.;
/// Space between two strips.
const GAP: f32 = 8.;
/// A strip is two rounded shapes, one over the other: a faint, taller one and
/// the solid one inside it. Each is given by how far it starts from the
/// strip's left edge, how wide and tall it is, the radius of its corners and
/// how much of the agent's color it takes. Both reach past the window's edge,
/// which cuts them off.
struct Layer {
    left: f32,
    width: f32,
    height: f32,
    radius: f32,
    strength: f32,
}
const HALO: Layer = Layer {
    left: 0.,
    width: 13.,
    height: HEIGHT,
    radius: 4.5,
    strength: 0.21,
};
const CORE: Layer = Layer {
    left: 5.15,
    width: 9.,
    height: 30.,
    radius: 2.,
    strength: 1.,
};

/// Whether a session has a strip when the strips are `mode`: a session that
/// waits for the user always may, and every session may when they are for all.
fn counted(session: &Session, mode: EdgeStrips) -> bool {
    match mode {
        EdgeStrips::None => false,
        EdgeStrips::All => true,
        EdgeStrips::Waiting => session.status == SessionStatus::Waiting,
    }
}

/// The agents with a session that has a strip in `mode`, in the order they
/// first appear, each with the number of its sessions that do.
pub fn shown(data: &Snapshot, mode: EdgeStrips) -> Vec<(&Agent, usize)> {
    let mut strips: Vec<(&Agent, usize)> = Vec::new();
    for session in data.sessions().filter(|session| counted(session, mode)) {
        match strips
            .iter_mut()
            .find(|(agent, _)| agent.name == session.agent.name)
        {
            Some((_, count)) => *count += 1,
            None => strips.push((&session.agent, 1)),
        }
    }
    strips
}

pub(super) fn render(shell: &AppShell, cx: &gpui_kit::Context<AppShell>) -> Option<AnyElement> {
    let mode = shell.prefs().edge_strips;
    let strips = shown(shell.data(), mode);
    if strips.is_empty() {
        return None;
    }
    Some(
        div()
            .id("edge-strips")
            .test_support()
            .absolute()
            .top(px(TOP))
            .right_0()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(strips.iter().enumerate().map(|(index, (agent, count))| {
                let name = match mode {
                    EdgeStrips::Waiting => {
                        t!(
                            "edge_strip.waiting",
                            agent = agent.name.as_str(),
                            count = *count
                        )
                    }
                    EdgeStrips::All if *count == 1 => {
                        t!(
                            "edge_strip.sessions_one",
                            agent = agent.name.as_str(),
                            count = *count
                        )
                    }
                    EdgeStrips::All => {
                        t!(
                            "edge_strip.sessions_other",
                            agent = agent.name.as_str(),
                            count = *count
                        )
                    }
                    EdgeStrips::None => unreachable!("no strip is shown when they are off"),
                }
                .to_string();
                let color = agent.strip;
                let target = agent.name.clone();
                div()
                    .id(ElementId::NamedInteger("edge-strip".into(), index as u64))
                    .test_support()
                    .cursor_pointer()
                    .on_click(cx.listener(move |s, _, _, c| {
                        let sessions: Vec<_> = s
                            .data
                            .projects
                            .iter()
                            .enumerate()
                            .flat_map(|(p, item)| {
                                item.sessions
                                    .iter()
                                    .enumerate()
                                    .map(move |(i, v)| ((p, i), v))
                            })
                            .filter(|(_, v)| v.agent.name == target && counted(v, mode))
                            .map(|(at, _)| at)
                            .collect();
                        if !sessions.is_empty() {
                            let idx = sessions
                                .iter()
                                .position(|&v| v == s.data.focused)
                                .map_or(0, |i| (i + 1) % sessions.len());
                            s.select(sessions[idx], c);
                        }
                    }))
                    .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
                    .w(px(WIDTH))
                    .h(px(HEIGHT))
                    .child(canvas(
                        |bounds, _, _| bounds,
                        move |bounds, _, window, _| paint(bounds, color, window),
                    ))
            }))
            .into_any_element(),
    )
}

fn paint(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    for layer in [HALO, CORE] {
        let origin = bounds.origin + point(px(layer.left), px((HEIGHT - layer.height) / 2.));
        let shape: PaintQuad = fill(
            Bounds::new(origin, size(px(layer.width), px(layer.height))),
            color.opacity(layer.strength),
        )
        .corner_radii(px(layer.radius));
        window.paint_quad(shape);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placeholder::{Project, Session};
    use gpui_kit::rgb;

    fn session(agent: &str, status: SessionStatus) -> Session {
        Session {
            title: None,
            automatic_title: None,
            id: 0,
            source: None,
            account: None,
            font_size: None,
            mode: 0,
            hide_tip: false,
            show_starters: false,
            activity: Default::default(),
            prompts: vec![],
            draft: String::new(),
            attachments: Default::default(),
            agent: Agent {
                name: agent.into(),
                tint: rgb(0xffffff).into(),
                glow: rgb(0xffffff).into(),
                strip: rgb(0xffffff).into(),
            },
            status,
            updated_hours_ago: 0,
            running_for: "0h".into(),
        }
    }

    fn snapshot(sessions: Vec<(&str, SessionStatus)>) -> Snapshot {
        Snapshot {
            projects: vec![
                Project {
                    path: String::new(),
                    pinned: false,
                    collapsed: false,
                    name: "one".into(),
                    tint: rgb(0xffffff).into(),
                    sessions: sessions[..2]
                        .iter()
                        .map(|(agent, status)| session(agent, *status))
                        .collect(),
                },
                Project {
                    path: String::new(),
                    pinned: false,
                    collapsed: false,
                    name: "two".into(),
                    tint: rgb(0xffffff).into(),
                    sessions: sessions[2..]
                        .iter()
                        .map(|(agent, status)| session(agent, *status))
                        .collect(),
                },
            ],
            ..Snapshot::sample()
        }
    }

    #[test]
    fn an_agent_without_a_waiting_session_has_no_strip() {
        assert!(shown(&Snapshot::sample(), EdgeStrips::Waiting).is_empty());
        let idle = snapshot(vec![
            ("A", SessionStatus::Running),
            ("B", SessionStatus::Stopped),
            ("A", SessionStatus::Ready),
            ("B", SessionStatus::Running),
        ]);
        assert!(shown(&idle, EdgeStrips::Waiting).is_empty());
    }

    #[test]
    fn every_agent_with_a_waiting_session_has_one_strip() {
        let data = snapshot(vec![
            ("A", SessionStatus::Waiting),
            ("B", SessionStatus::Running),
            ("B", SessionStatus::Waiting),
            ("A", SessionStatus::Waiting),
        ]);
        let strips = shown(&data, EdgeStrips::Waiting);
        let names: Vec<_> = strips
            .iter()
            .map(|(agent, _)| agent.name.as_str())
            .collect();
        assert_eq!(names, ["A", "B"]);
        assert_eq!(
            strips.iter().map(|(_, count)| *count).collect::<Vec<_>>(),
            [2, 1]
        );
    }

    #[test]
    fn agents_keep_the_order_of_their_first_waiting_session() {
        let data = snapshot(vec![
            ("A", SessionStatus::Ready),
            ("B", SessionStatus::Waiting),
            ("C", SessionStatus::Waiting),
            ("A", SessionStatus::Waiting),
        ]);
        let names: Vec<_> = shown(&data, EdgeStrips::Waiting)
            .iter()
            .map(|(agent, _)| agent.name.as_str())
            .collect();
        assert_eq!(names, ["B", "C", "A"]);
    }

    #[test]
    fn strips_for_every_session_count_them_all_and_strips_off_show_none() {
        let data = snapshot(vec![
            ("A", SessionStatus::Ready),
            ("B", SessionStatus::Running),
            ("A", SessionStatus::Waiting),
            ("C", SessionStatus::Stopped),
        ]);
        let every: Vec<_> = shown(&data, EdgeStrips::All)
            .iter()
            .map(|(agent, count)| (agent.name.as_str(), *count))
            .collect();
        assert_eq!(every, [("A", 2), ("B", 1), ("C", 1)]);
        assert!(shown(&data, EdgeStrips::None).is_empty());
    }
}
