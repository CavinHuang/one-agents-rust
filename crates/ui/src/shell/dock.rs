//! The one-line summary shown at the bottom of the sidebar.
use crate::placeholder::SessionStatus;

/// What the dock tells the user about every session at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSummary {
    AllReady,
    Running(usize),
    Waiting(usize),
}

/// Summarize session statuses, the most urgent first: a session that waits for
/// the user outranks any number of sessions that are merely running.
pub fn summarize(statuses: &[SessionStatus]) -> DockSummary {
    let count = |status| statuses.iter().filter(|&&seen| seen == status).count();
    let waiting = count(SessionStatus::Waiting);
    if waiting > 0 {
        return DockSummary::Waiting(waiting);
    }
    let running = count(SessionStatus::Running);
    if running > 0 {
        return DockSummary::Running(running);
    }
    DockSummary::AllReady
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
