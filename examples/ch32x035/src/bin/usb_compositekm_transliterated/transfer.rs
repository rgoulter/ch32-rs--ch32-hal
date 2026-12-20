//! Software state of an IN endpoint, shared by the foreground and USBFS ISR.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InState {
    Idle,
    // The next configured host has no acknowledged report history.
    Reset,
    Armed,
    Complete,
}

impl InState {
    pub fn after_in(self) -> Self {
        if self == Self::Armed { Self::Complete } else { self }
    }

    pub fn should_submit(self, eligible: impl FnOnce() -> bool) -> bool {
        match self {
            Self::Reset => true,
            Self::Idle => eligible(),
            Self::Armed | Self::Complete => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::InState::*;

    #[test]
    fn reset_before_in_ignores_stale_completion_and_requests_fresh_report() {
        let cancelled = Reset;
        assert_eq!(cancelled.after_in(), Reset);
        assert!(cancelled.should_submit(|| false));
        assert_eq!(Armed.after_in(), Complete);
        assert!(!Complete.should_submit(|| true));
    }

    #[test]
    fn reset_after_in_discards_the_unconsumed_completion() {
        let mut state = Armed.after_in();
        assert_eq!(state, Complete);
        state = Reset;
        assert!(state.should_submit(|| false));
        assert_ne!(state, Complete);
    }

    #[test]
    fn idle_in_and_duplicate_in_do_not_create_another_ack() {
        assert_eq!(Idle.after_in(), Idle);
        assert_eq!(Complete.after_in(), Complete);
        assert!(!Idle.should_submit(|| false));
        assert!(!Armed.should_submit(|| panic!("already submitted")));
    }
}
