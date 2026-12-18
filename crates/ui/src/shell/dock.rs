//! The status dock: the one-line summary of every session shown at the bottom
//! of the sidebar. The rest of the shell reads the summary too: when a session
//! waits for the user, the dock, the horizon, the divider's handle and the
//! window's edge take that state's color.
use crate::shell::widgets::ui;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::{Context, Div, FontWeight, Hsla, Styled, TestSupportExt as _, div, prelude::*, px};
use rust_i18n::t;

use super::AppShell;
use super::widgets::{horizontal, icon, label, mono};
use crate::{
    placeholder::{SessionStatus, Snapshot},
    theme::shell_colors,
};

/// The key that leads to the session that waits for the user: Command and a
/// period. The dock names it beside its message.
pub const NEXT_WAITING_KEY: &str = super::shortcuts::key("⌘.", "Ctrl+Shift+.");

/// What the dock tells the user about every session at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSummary {
    AllReady,
    Running(usize),
    Waiting(usize),
}

impl DockSummary {
    /// The status the summary reports, when it has one.
    pub fn status(self) -> Option<SessionStatus> {
        match self {
            Self::AllReady => None,
            Self::Running(_) => Some(SessionStatus::Running),
            Self::Waiting(_) => Some(SessionStatus::Waiting),
        }
    }

    /// Whether a session waits for the user. The shell then lights up in the
    /// color of that state.
    pub fn needs_user(self) -> bool {
        matches!(self, Self::Waiting(_))
    }

    /// Fold one more session's status in: a session that waits for the user
    /// outranks any number of sessions that are merely running.
    fn with(self, status: SessionStatus) -> Self {
        match (self, status) {
            (Self::Waiting(count), SessionStatus::Waiting) => Self::Waiting(count + 1),
            (Self::Waiting(count), _) => Self::Waiting(count),
            (_, SessionStatus::Waiting) => Self::Waiting(1),
            (Self::Running(count), SessionStatus::Running) => Self::Running(count + 1),
            (Self::Running(count), _) => Self::Running(count),
            (_, SessionStatus::Running) => Self::Running(1),
            (summary, _) => summary,
        }
    }
}

/// Summarize every session of the data, the most urgent first.
pub fn summary(data: &Snapshot) -> DockSummary {
    data.sessions()
        .fold(DockSummary::AllReady, |summary, session| {
            summary.with(session.status)
        })
}

/// Summarize the given statuses, the most urgent first.
pub fn summarize(statuses: &[SessionStatus]) -> DockSummary {
    statuses
        .iter()
        .fold(DockSummary::AllReady, |summary, &status| {
            summary.with(status)
        })
}

/// The session to go to next when the user is wanted: the first one after the
/// focused session that waits for them, searching on past the end of the list
/// and back to the start. The focused session itself when it is the only one
/// that waits, and nothing when none does.
pub fn next_waiting(data: &Snapshot) -> Option<(usize, usize)> {
    let seats: Vec<(usize, usize)> = data
        .projects
        .iter()
        .enumerate()
        .flat_map(|(project, project_data)| {
            (0..project_data.sessions.len()).map(move |index| (project, index))
        })
        .collect();
    let here = seats.iter().position(|&seat| seat == data.focused);
    let waiting = |seat: (usize, usize)| {
        data.projects[seat.0].sessions[seat.1].status == SessionStatus::Waiting
    };
    // An invalid focus starts the search at the first session.
    let after = here.map_or(0, |here| here + 1);
    let count = seats.len();
    (0..count)
        .map(|step| seats[(after + step) % count])
        .find(|seat| waiting(*seat))
}

/// The dock of the full sidebar: the summary and the buttons at the very
/// bottom, `width` points wide.
pub(super) fn render(shell: &AppShell, width: f32, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let summary = summary(shell.data());
    let (lamp, text) = match summary {
        DockSummary::AllReady => (colors.lamp_ready, t!("sidebar.all_ready").to_string()),
        DockSummary::Running(count) => (
            colors.lamp_running,
            if count == 1 {
                t!("sidebar.dock_running_one", count = count)
            } else {
                t!("sidebar.dock_running_other", count = count)
            }
            .to_string(),
        ),
        DockSummary::Waiting(count) => (colors.lamp_waiting, {
            let inputs = shell
                .data()
                .projects
                .iter()
                .flat_map(|project| &project.sessions)
                .filter(|session| {
                    session.status == SessionStatus::Waiting && session.activity.phase == 4
                })
                .count();
            if inputs == count {
                format!("{count} {}", super::workbench::tr("extra.input"))
            } else if inputs > 0 {
                format!(
                    "{inputs} {} · {} {}",
                    super::workbench::tr("extra.input"),
                    count - inputs,
                    super::workbench::tr("extra.approve")
                )
            } else if count == 1 {
                t!("sidebar.dock_waiting_one", count = count).to_string()
            } else {
                t!("sidebar.dock_waiting_other", count = count).to_string()
            }
        }),
    };
    // A session that waits for the user lights the dock up in the color of
    // that state, and its line takes the place of the border.
    let lit = summary.needs_user().then_some(colors.lamp_waiting);
    // The message, led by its lamp.
    let message = match lit {
        Some(color) => waiting_pill(&text, color, cx).into_any_element(),
        None => div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .pl(ui(13.))
            .child(
                div()
                    .id("dock-lamp")
                    .test_support()
                    .size(px(7.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(lamp),
            )
            .child(div().w(px(9.)))
            .child(mono(&text, 11., colors.secondary_text, cx))
            .into_any_element(),
    };
    div()
        .id("dock")
        .test_support()
        .aria_label(text)
        .relative()
        .h(px(38.))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .bg(colors.dock)
        .children(lit.map(|color| alert(color, width)))
        .when(lit.is_none(), |dock| {
            dock.border_t_1().border_color(theme.border)
        })
        .when(lit.is_some(), |dock| dock.pt(ui(1.)))
        .pr(ui(14.))
        .when_else(
            cfg!(windows) && lit.is_none(),
            |dock| dock.child(super::prompt_search::entry(cx, lamp)),
            |dock| dock.child(message),
        )
        .when(!cfg!(windows) || lit.is_some(), |dock| {
            dock.child(div().flex_1())
        })
        .child(
            div()
                .id("dock-palette")
                .cursor_pointer()
                .on_click(cx.listener(|this, _, w, c| this.toggle_palette(w, c)))
                .child(icon(IconName::Command, 14., colors.secondary_text)),
        )
        .child(div().w(px(10.)))
        .child(
            div()
                .id("dock-rail")
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, c| this.toggle_rail(c)))
                .child(icon(IconName::PanelLeft, 14., colors.secondary_text)),
        )
        .child(div().w(px(10.)))
        .child(
            div()
                .id("dock-settings")
                .test_support()
                .aria_label(t!("dock.settings").to_string())
                .cursor_pointer()
                .child(icon(
                    IconName::SlidersHorizontal,
                    14.,
                    colors.secondary_text,
                ))
                .on_click(cx.listener(|this, _, window, cx| this.toggle_settings(window, cx))),
        )
}

/// The dock's message while a session waits for the user: a capsule in the
/// color of that state, ending in the key that leads to what the session needs.
fn waiting_pill(text: &str, color: Hsla, cx: &Context<AppShell>) -> impl IntoElement {
    let colors = shell_colors(cx);
    div()
        .id("dock-pill")
        .min_w_0()
        .flex_shrink(1.)
        .cursor_pointer()
        .on_click(cx.listener(|s, _, _, c| s.next_waiting(c)))
        .test_support()
        .flex()
        .items_center()
        .h(px(26.))
        .ml(px(8.))
        .rounded_full()
        .border_1()
        .border_color(color.opacity(PILL_BORDER))
        .bg(horizontal(
            color.opacity(PILL_FILL[0]),
            color.opacity(PILL_FILL[1]),
        ))
        .pl(ui(12.))
        .pr(ui(8.))
        .child(
            div()
                .id("dock-lamp")
                .test_support()
                .size(px(6.))
                .flex_shrink_0()
                .rounded_full()
                .bg(color),
        )
        .child(div().w(px(9.5)))
        .child(
            label(text, 12., FontWeight::NORMAL, colors.dock_waiting_text)
                .min_w_0()
                .truncate(),
        )
        .child(div().w(px(6.5)))
        .child(
            div()
                .id("dock-key")
                .test_support()
                .w(px(23.))
                .h(px(20.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(ui(2.))
                .border_1()
                .border_color(color.opacity(CAP_BORDER))
                .bg(horizontal(colors.dock_cap_left, colors.dock_cap_right))
                .child(mono(NEXT_WAITING_KEY, 11., color, cx)),
        )
}

/// The capsule's border, its fill from the left end to the right, and the
/// frame of the key cap inside it: how much of the state's color each takes.
const PILL_BORDER: f32 = 0.5;
const PILL_FILL: [f32; 2] = [0.21, 0.10];
const CAP_BORDER: f32 = 0.37;

/// The alert a dock shows while a session waits for the user, covering it
/// from edge to edge: the tint, the line along the top and the one hanging
/// under it.
pub(super) fn alert(color: Hsla, width: f32) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .child(
            div()
                .absolute()
                .inset_0()
                .child(wash(color, ALERT_TINT, width)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(1.))
                .child(wash(color, ALERT_LINE, width)),
        )
        .child(
            div()
                .absolute()
                .top(px(1.))
                .left_0()
                .right_0()
                .h(px(0.5))
                .child(wash(color, ALERT_UNDERLINE, width)),
        )
}

/// One of the three washes of the alert: how strong the state's color is at
/// the left edge and at the end of a fade, and how long that fade is in a
/// dock of the given width. Beyond the fade the color stays as faint as it
/// ended.
#[derive(Clone, Copy)]
struct Wash {
    strength: [f32; 2],
    fade: fn(f32) -> f32,
}

/// The line along the top fades over all but the last 64 points of the dock
/// and stays faint after that. The tint over the background and the fainter
/// line under the top one go on fading to nothing, the first over 0.85 of
/// the dock's width and the second over 0.82 of it.
const ALERT_LINE: Wash = Wash {
    strength: [0.94, 0.35],
    fade: |width| width - 64.,
};
const ALERT_UNDERLINE: Wash = Wash {
    strength: [0.93, 0.],
    fade: |width| width * 0.82,
};
const ALERT_TINT: Wash = Wash {
    strength: [0.157, 0.],
    fade: |width| width * 0.85,
};

/// A wash of color across a dock `width` wide. A fill fades between two
/// colors only, so the fade and what follows it are two pieces side by side.
fn wash(color: Hsla, wash: Wash, width: f32) -> Div {
    // However narrow the dock, the fade takes at least half of it.
    let fade = (wash.fade)(width).clamp(width / 2., width);
    let [from, to] = wash.strength;
    div()
        .flex()
        .w_full()
        .h_full()
        .child(
            div()
                .flex_shrink_0()
                .w(px(fade))
                .h_full()
                .bg(horizontal(color.opacity(from), color.opacity(to))),
        )
        .when(to > 0. && fade < width, |wash| {
            wash.child(div().flex_1().min_w_0().h_full().bg(color.opacity(to)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placeholder::{Agent, Project, Session};
    use gpui_kit::rgb;

    #[test]
    fn no_sessions_counts_as_ready() {
        assert_eq!(summarize(&[]), DockSummary::AllReady);
    }

    #[test]
    fn a_stopped_session_does_not_raise_an_alarm() {
        assert_eq!(
            summarize(&[SessionStatus::Ready, SessionStatus::Stopped]),
            DockSummary::AllReady
        );
    }

    #[test]
    fn running_sessions_are_counted() {
        assert_eq!(
            summarize(&[
                SessionStatus::Running,
                SessionStatus::Ready,
                SessionStatus::Running
            ]),
            DockSummary::Running(2)
        );
    }

    #[test]
    fn a_waiting_session_outranks_running_ones() {
        assert_eq!(
            summarize(&[SessionStatus::Running, SessionStatus::Waiting]),
            DockSummary::Waiting(1)
        );
        assert_eq!(
            summarize(&[SessionStatus::Waiting, SessionStatus::Running]),
            DockSummary::Waiting(1)
        );
    }

    #[test]
    fn waiting_sessions_are_counted_whatever_else_runs() {
        assert_eq!(
            summarize(&[
                SessionStatus::Ready,
                SessionStatus::Waiting,
                SessionStatus::Stopped,
                SessionStatus::Waiting,
                SessionStatus::Running,
                SessionStatus::Waiting
            ]),
            DockSummary::Waiting(3)
        );
    }

    #[test]
    fn only_the_states_that_need_watching_have_a_color() {
        assert_eq!(DockSummary::AllReady.status(), None);
        assert_eq!(
            DockSummary::Running(3).status(),
            Some(SessionStatus::Running)
        );
        assert_eq!(
            DockSummary::Waiting(1).status(),
            Some(SessionStatus::Waiting)
        );
        assert!(!DockSummary::Running(3).needs_user());
        assert!(!DockSummary::AllReady.needs_user());
        assert!(DockSummary::Waiting(2).needs_user());
    }

    #[test]
    fn the_next_waiting_session_is_the_first_one_after_the_focus() {
        let mut data = snapshot(vec![
            ("A", SessionStatus::Waiting),
            ("B", SessionStatus::Ready),
            ("C", SessionStatus::Waiting),
            ("D", SessionStatus::Ready),
        ]);
        data.focused = (0, 1);
        // The third session sits in the second project.
        assert_eq!(next_waiting(&data), Some((1, 0)));
        data.focused = (1, 0);
        assert_eq!(next_waiting(&data), Some((0, 0)));
        // A focus that names no session starts from the first one.
        data.focused = (7, 7);
        assert_eq!(next_waiting(&data), Some((0, 0)));
    }

    #[test]
    fn a_session_that_waits_alone_stays_where_it_is() {
        let mut data = snapshot(vec![
            ("A", SessionStatus::Ready),
            ("B", SessionStatus::Waiting),
            ("C", SessionStatus::Running),
            ("D", SessionStatus::Stopped),
        ]);
        data.focused = (0, 1);
        assert_eq!(next_waiting(&data), Some((0, 1)));
        data.focused = (0, 0);
        assert_eq!(next_waiting(&data), Some((0, 1)));
    }

    #[test]
    fn nothing_is_next_when_nothing_waits() {
        let mut data = snapshot(vec![
            ("A", SessionStatus::Ready),
            ("B", SessionStatus::Running),
            ("C", SessionStatus::Stopped),
            ("D", SessionStatus::Ready),
        ]);
        data.focused = (0, 0);
        assert_eq!(next_waiting(&data), None);
        data.projects.clear();
        assert_eq!(next_waiting(&data), None);
    }

    /// Two projects with two sessions each, four statuses around the corners.
    fn snapshot(statuses: Vec<(&str, SessionStatus)>) -> Snapshot {
        let project = |name: &str, sessions: &[(&str, SessionStatus)]| Project {
            path: String::new(),
            pinned: false,
            collapsed: false,
            name: name.into(),
            tint: rgb(0xffffff).into(),
            sessions: sessions
                .iter()
                .map(|(agent, status)| Session {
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
                        name: (*agent).into(),
                        tint: rgb(0xffffff).into(),
                        glow: rgb(0xffffff).into(),
                        strip: rgb(0xffffff).into(),
                    },
                    status: *status,
                    updated_hours_ago: 0,
                    running_for: "0h".into(),
                })
                .collect(),
        };
        Snapshot {
            projects: vec![
                project("one", &statuses[..2]),
                project("two", &statuses[2..]),
            ],
            focused: (0, 0),
            ..Snapshot::sample()
        }
    }
}
