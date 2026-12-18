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

/// Where the plain shell is among [`agents`].
pub const SHELL: usize = 9;
pub const TOOL_SLOTS: usize = SHELL + 1;

/// The agents the first version connects, plus a plain shell.
pub fn agents() -> Vec<Agent> {
    [
        ("Antigravity", 0x1783ff, 0x497d82, 0x58acae),
        ("Codex", 0xececf1, 0x4e4e56, 0xa9a9b2),
        ("Claude Code", 0xe39a7b, 0x6b4a40, 0xd9967a),
        ("Kimi Code", 0xb9b9ff, 0x47477a, 0x8f8fe6),
        ("Grok", 0xc9cdd6, 0x50535a, 0xaeb3bd),
        ("MiniMax Code", 0xe78eaa, 0x6e4056, 0xda82a8),
        ("ZCode", 0x92966e, 0x52583a, 0xa6a979),
        ("Qoder", 0x72ac91, 0x31594a, 0x88c3aa),
        ("TRAE", 0x92a4af, 0x4f5c64, 0xb1c0c9),
        ("Shell", 0x9fd6a8, 0x3d6a49, 0x6fc98a),
    ]
    .into_iter()
    .map(|(name, tint, glow, strip)| Agent {
        name: name.into(),
        tint: rgb(tint).into(),
        glow: rgb(glow).into(),
        strip: rgb(strip).into(),
    })
    .collect()
}

/// What the detection of an agent's command line found on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detection {
    /// It is installed and signed in: the version it reports, how many
    /// sessions use it, whether another account can be added, and the key of
    /// what to keep in mind about it, when there is something.
    Installed {
        version: &'static str,
        live: usize,
        accounts: bool,
        note_key: Option<&'static str>,
    },
    /// It was not found. `configured` says a configuration folder of it
    /// exists, ready to be taken over.
    Missing { configured: bool },
}

/// What the sample pretends the detection found, for each agent before the
/// plain shell.
pub fn detections() -> Vec<Detection> {
    let mut found = vec![
        Detection::Installed {
            version: "1.5.27",
            live: 1,
            accounts: false,
            note_key: Some("settings.agents_single_account"),
        },
        Detection::Installed {
            version: "0.172.0",
            live: 0,
            accounts: true,
            note_key: None,
        },
        Detection::Installed {
            version: "2.1.71",
            live: 0,
            accounts: true,
            note_key: None,
        },
        Detection::Missing { configured: true },
        Detection::Missing { configured: false },
    ];
    found.resize(SHELL, Detection::Missing { configured: false });
    found
}

/// The address the sample pretends the system proxy is at.
pub const DETECTED_PROXY: &str = "http://127.0.0.1:7890";
/// How many diagnostic reports the sample pretends there are.
pub const DIAGNOSTIC_REPORTS: usize = 2;
/// The platform shell shown by the simulated terminal.
pub const SHELL_LABEL: &str = if cfg!(windows) { "PowerShell" } else { "zsh" };
/// A sample path only; no system folders are accessed.
pub const DATA_DIR: &str = if cfg!(windows) {
    r"%APPDATA%\OneRust"
} else {
    "~/Library/Application Support/OneRust"
};
/// When the sample pretends the agents were last detected, as a clock reads it.
pub const DETECTED_AT: &str = "14:05:32";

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Continuation {
    Handoff,
    Fork,
    Review,
}

pub type ClipboardImages = Vec<std::sync::Arc<gpui_kit::Image>>;

#[derive(Debug, Clone, Default)]
pub struct Attachments {
    pub pending: ClipboardImages,
    /// Indexed by transcript row. Preserve the raw input separately from its
    /// localized display label so reuse never has to parse "[Image]" out of text.
    pub sent: std::collections::HashMap<usize, (String, ClipboardImages)>,
}

impl Attachments {
    pub fn images(&self, row: Option<usize>) -> &[std::sync::Arc<gpui_kit::Image>] {
        match row {
            Some(i) => self.sent.get(&i).map_or(&[], |(_, images)| images),
            None => &self.pending,
        }
    }
}

/// Snapshot of the context selected when a child was opened. Later terminal
/// input does not rewrite the handoff document or the reviewer's brief.
#[derive(Debug, Clone)]
pub struct SessionSource {
    pub parent: usize,
    pub title: String,
    pub kind: Continuation,
    pub focus: String,
    pub full: bool,
    pub inherited: usize,
    pub diff: Option<std::sync::Arc<str>>,
    pub ready_at: std::time::Instant,
}

#[derive(Default, Clone, Debug)]
pub struct Activity {
    pub phase: usize,
    /// Optional UI-only model metadata; never inferred from the tool name.
    pub model: Option<String>,
    pub context: usize,
    pub snooze_until: usize,
    pub fork_native: bool,
}

/// One live terminal running an agent.
#[derive(Debug, Clone)]
pub struct Session {
    /// Stable while the preview is running, including after restore.
    pub id: usize,
    pub source: Option<SessionSource>,
    pub account: Option<String>,
    pub font_size: Option<u8>,
    pub mode: usize,
    pub hide_tip: bool,
    pub show_starters: bool,
    pub activity: Activity,
    pub prompts: Vec<String>,
    pub draft: String,
    pub attachments: Attachments,
    /// `None` until the session's first request names it.
    pub title: Option<String>,
    pub automatic_title: Option<String>,
    pub agent: Agent,
    pub status: SessionStatus,
    /// Hours since the session last changed.
    pub updated_hours_ago: u32,
    /// How long the session has been running, already formatted.
    pub running_for: String,
}

/// A folder the user works in, with the sessions opened for it.
#[derive(Debug, Clone)]
pub struct Project {
    pub path: String,
    pub pinned: bool,
    pub collapsed: bool,
    pub name: String,
    /// Color that highlights the project.
    pub tint: Hsla,
    pub sessions: Vec<Session>,
}

/// How much quota an agent has left, which decides how ready it is to be
/// given work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// Every window has more than twice the threshold left.
    Plenty,
    /// A window has at most twice the threshold left.
    Tight,
    /// A window has at most the threshold left.
    Low,
    /// Nothing is known of the quota.
    Unknown,
}

/// How much of an account's quota is left in one of its windows.
#[derive(Debug, Clone)]
pub struct Quota {
    /// Name of the quota window, such as `7d`.
    pub window: String,
    /// How much of the window's quota is left. `None` when nothing is known.
    pub remaining_percent: Option<u8>,
    /// Time left until the window resets, already formatted.
    pub resets_in: String,
    /// When the window resets, as a clock reads it.
    pub resets_at: String,
    /// How much of the window has passed. `None` when nothing is known.
    pub elapsed_percent: Option<u8>,
}

impl Quota {
    /// The share of a window below which it counts as used up.
    pub const LOW_BELOW: u8 = 20;

    /// How ready the agent is, by how much is left of the window: plenty
    /// while more than twice [`Self::LOW_BELOW`] is left, tight down to that
    /// share, and low under it. Nothing known is not plenty.
    pub fn availability(&self) -> Availability {
        match self.remaining_percent {
            None => Availability::Unknown,
            Some(left) if left <= Self::LOW_BELOW => Availability::Low,
            Some(left) if left <= Self::LOW_BELOW * 2 => Availability::Tight,
            Some(_) => Availability::Plenty,
        }
    }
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
    /// The agents a session can be started with.
    pub agents: Vec<Agent>,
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
        let agents = agents();
        Self {
            projects: vec![Project {
                name: "acme-api".into(),
                path: if cfg!(windows) {
                    r"C:\Projects\acme-api"
                } else {
                    "~/projects/acme-api"
                }
                .into(),
                pinned: false,
                collapsed: false,
                tint: rgb(0x87c7e4).into(),
                sessions: vec![Session {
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
                    agent: agents[0].clone(),
                    status: SessionStatus::Ready,
                    updated_hours_ago: 23,
                    running_for: "1d0h".into(),
                }],
            }],
            agents,
            focused: (0, 0),
            quota: Quota {
                window: "7d".into(),
                remaining_percent: Some(62),
                resets_in: "4d9h".into(),
                resets_at: "12/15 08:41".into(),
                elapsed_percent: Some(38),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn quota(left: Option<u8>) -> Quota {
        Quota {
            window: String::new(),
            remaining_percent: left,
            resets_in: String::new(),
            resets_at: String::new(),
            elapsed_percent: None,
        }
    }

    #[test]
    fn how_ready_an_agent_is_follows_what_is_left_of_its_window() {
        assert_eq!(quota(Some(100)).availability(), Availability::Plenty);
        assert_eq!(quota(Some(41)).availability(), Availability::Plenty);
        // Twice the threshold still counts as tight, and the threshold
        // itself as low.
        assert_eq!(quota(Some(40)).availability(), Availability::Tight);
        assert_eq!(quota(Some(21)).availability(), Availability::Tight);
        assert_eq!(quota(Some(20)).availability(), Availability::Low);
        assert_eq!(quota(Some(0)).availability(), Availability::Low);
        assert_eq!(quota(None).availability(), Availability::Unknown);
    }
}
