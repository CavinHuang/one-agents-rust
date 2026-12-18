use crate::error::CoreError;
use crate::model::SessionState;

impl SessionState {
    /// Checks whether transitioning from `self` to `next` is valid under the v0.2 state machine.
    pub fn can_transition_to(self, next: SessionState) -> bool {
        if self == next {
            return true;
        }
        use SessionState::*;
        match (self, next) {
            (Starting, Running | Failed | Cancelled | Orphaned) => true,
            (Running, WaitingReply | WaitingApproval | Completed | Failed | Cancelled | Orphaned) => true,
            (WaitingApproval, Running | Failed | Cancelled | Orphaned) => true,
            (WaitingReply, Running | Completed | Cancelled | Archived | Orphaned) => true,
            (Completed, Running | Archived) => true,
            (Failed, Running | Archived) => true,
            (Cancelled, Running | Archived) => true,
            (Orphaned, Running | Archived) => true,
            _ => false,
        }
    }

    pub fn validate_transition(self, next: SessionState) -> Result<(), CoreError> {
        if self.can_transition_to(next) {
            Ok(())
        } else {
            Err(CoreError::InvalidStateTransition {
                from: self.as_str().to_string(),
                to: next.as_str().to_string(),
            })
        }
    }

    /// Priority rank for multi-session overview sorting (smaller = higher priority).
    pub fn overview_priority(self) -> u8 {
        match self {
            Self::WaitingApproval => 0,
            Self::WaitingReply => 1,
            Self::Running => 2,
            Self::Starting => 3,
            Self::Failed => 4,
            Self::Orphaned => 5,
            Self::Cancelled => 6,
            Self::Completed => 7,
            Self::Archived => 8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_valid_and_invalid_transitions() {
        assert!(SessionState::Starting.can_transition_to(SessionState::Running));
        assert!(SessionState::Running.can_transition_to(SessionState::WaitingApproval));
        assert!(SessionState::WaitingApproval.can_transition_to(SessionState::Running));
        assert!(SessionState::Orphaned.can_transition_to(SessionState::Running));

        assert!(!SessionState::Starting.can_transition_to(SessionState::Completed));
        assert!(!SessionState::Archived.can_transition_to(SessionState::Running));
        assert!(SessionState::Archived.validate_transition(SessionState::Running).is_err());
    }

    #[test]
    fn overview_priority_places_human_attention_first() {
        assert!(SessionState::WaitingApproval.overview_priority() < SessionState::WaitingReply.overview_priority());
        assert!(SessionState::WaitingReply.overview_priority() < SessionState::Running.overview_priority());
        assert!(SessionState::Running.overview_priority() < SessionState::Completed.overview_priority());
    }
}
