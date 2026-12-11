//! Sample data that drives the interface until real backends are connected.
use std::rc::Rc;

use gpui_kit::{Hsla, rgb};

/// What an agent session is doing, from the user's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    /// Idle and waiting for a request.
    Ready,
    /// Working on a request.
    Running,
    /// Paused until the user confirms something.
    Waiting,
    /// Ended by the user, or failed.
    Stopped,
}

/// An agent the user can start a session with.
#[derive(Debug, Clone)]
pub struct Agent {
    pub name: String,
    /// Color of the agent's tile.
    pub tint: Hsla,
    /// The color the capsule in the title bar takes from the agent.
    pub glow: Hsla,
    /// The color of the agent's strip at the window's right edge.
    pub strip: Hsla,
}

/// One live terminal running an agent.
#[derive(Debug, Clone)]
pub struct Session {
    /// `None` until the session's first request names it.
    pub title: Option<String>,
    pub agent: Agent,
    pub status: SessionStatus,
    /// Hours since the session last changed.
    pub updated_hours_ago: u32,
}

/// A folder the user works in, with the sessions opened for it.
#[derive(Debug, Clone)]
pub struct Project {
    pub name: String,
    /// Color that highlights the project.
    pub tint: Hsla,
    pub sessions: Vec<Session>,
}

/// How much of an account's quota is used.
#[derive(Debug, Clone)]
pub struct Quota {
    /// Name of the quota window, such as `7d`.
    pub window: String,
    pub used_percent: u8,
    /// Time left until the window resets, already formatted.
    pub resets_in: String,
}

/// Load of the machine the agents run on.
#[derive(Debug, Clone)]
pub struct SystemLoad {
    pub cpu_percent: u8,
    pub memory_gb: f32,
    /// Recent CPU samples, oldest first, each between 0 and 1.
    pub cpu_history: Rc<[f32]>,
}

/// Everything the shell shows.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub projects: Vec<Project>,
    /// Index of the project and of the session inside it that have focus.
    pub focused: (usize, usize),
    pub quota: Quota,
    pub system: SystemLoad,
    pub checklist_done: u8,
    pub checklist_total: u8,
}

impl Snapshot {
    /// A hand-written snapshot that resembles a real workspace.
    pub fn sample() -> Self {
        Self {
            projects: vec![Project {
                name: "acme-api".into(),
                tint: rgb(0x87c7e4).into(),
                sessions: vec![Session {
                    title: None,
                    agent: Agent {
                        name: "Antigravity".into(),
                        tint: rgb(0x1783ff).into(),
                        glow: rgb(0x497d82).into(),
                        strip: rgb(0x58acae).into(),
                    },
                    status: SessionStatus::Ready,
                    updated_hours_ago: 23,
                }],
            }],
            focused: (0, 0),
            quota: Quota {
                window: "7d".into(),
                used_percent: 62,
                resets_in: "4d10h".into(),
            },
            system: SystemLoad {
                cpu_percent: 22,
                memory_gb: 11.2,
                cpu_history: Rc::from([
                    0.31, 0.28, 0.35, 0.22, 0.4, 0.38, 0.3, 0.25, 0.33, 0.45, 0.5, 0.42, 0.36, 0.3,
                    0.27, 0.34, 0.41, 0.39, 0.31, 0.26, 0.29, 0.35, 0.32, 0.28,
                ]),
            },
            checklist_done: 1,
            checklist_total: 4,
        }
    }

    /// The session the title bar describes and the terminal shows, if any.
    pub fn focused_session(&self) -> Option<&Session> {
        self.projects
            .get(self.focused.0)?
            .sessions
            .get(self.focused.1)
    }

    /// The project of the focused session, if any.
    pub fn focused_project(&self) -> Option<&Project> {
        self.projects.get(self.focused.0)
    }

    /// Every session, project by project.
    pub fn sessions(&self) -> impl Iterator<Item = &Session> {
        self.projects
            .iter()
            .flat_map(|project| project.sessions.iter())
    }
}
