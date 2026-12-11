//! The strips at the window's right edge, one for each agent that has a
//! session waiting for the user. They say so from the corner of the eye, in
//! the agent's color, and name the agent when the pointer rests on them.
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyElement, Bounds, ElementId, Hsla, PaintQuad, Pixels, Styled, TestSupportExt as _, Window,
    canvas, div, fill, point, prelude::*, px, size,
};
use rust_i18n::t;

use super::AppShell;
use crate::placeholder::{Agent, SessionStatus, Snapshot};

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

/// The agents with a session that waits for the user, in the order they
/// first appear, each with the number of its sessions that do.
pub fn waiting(data: &Snapshot) -> Vec<(&Agent, usize)> {
    let mut strips: Vec<(&Agent, usize)> = Vec::new();
    for session in data
        .sessions()
        .filter(|session| session.status == SessionStatus::Waiting)
    {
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

pub(super) fn render(shell: &AppShell) -> Option<AnyElement> {
    let strips = waiting(shell.data());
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
                let name = t!(
                    "edge_strip.waiting",
                    agent = agent.name.as_str(),
                    count = *count
                )
                .to_string();
                let color = agent.strip;
                div()
                    .id(ElementId::NamedInteger("edge-strip".into(), index as u64))
                    .test_support()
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
            agent: Agent {
                name: agent.into(),
                tint: rgb(0xffffff).into(),
                glow: rgb(0xffffff).into(),
                strip: rgb(0xffffff).into(),
            },
            status,
            updated_hours_ago: 0,
        }
    }

    fn snapshot(sessions: Vec<(&str, SessionStatus)>) -> Snapshot {
        Snapshot {
            projects: vec![
                Project {
                    name: "one".into(),
                    tint: rgb(0xffffff).into(),
                    sessions: sessions[..2]
                        .iter()
                        .map(|(agent, status)| session(agent, *status))
                        .collect(),
                },
                Project {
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
        assert!(waiting(&Snapshot::sample()).is_empty());
        let idle = snapshot(vec![
            ("A", SessionStatus::Running),
            ("B", SessionStatus::Stopped),
            ("A", SessionStatus::Ready),
            ("B", SessionStatus::Running),
        ]);
        assert!(waiting(&idle).is_empty());
    }

    #[test]
    fn every_agent_with_a_waiting_session_has_one_strip() {
        let data = snapshot(vec![
            ("A", SessionStatus::Waiting),
            ("B", SessionStatus::Running),
            ("B", SessionStatus::Waiting),
            ("A", SessionStatus::Waiting),
        ]);
        let strips = waiting(&data);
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
        let names: Vec<_> = waiting(&data)
            .iter()
            .map(|(agent, _)| agent.name.as_str())
            .collect();
        assert_eq!(names, ["B", "C", "A"]);
    }
}
