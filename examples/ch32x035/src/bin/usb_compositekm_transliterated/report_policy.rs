#[derive(Clone, Copy)]
pub enum ReportPolicy {
    OnChange,
    RepeatNonzero,
}

impl ReportPolicy {
    pub fn should_send(self, changed: bool, is_nonzero: impl FnOnce() -> bool) -> bool {
        changed || matches!(self, Self::RepeatNonzero) && is_nonzero()
    }
}

#[cfg(test)]
mod tests {
    use super::ReportPolicy::*;

    #[test]
    fn keyboard_and_consumer_only_compare_with_the_previous_report() {
        for changed in [true, false] {
            assert_eq!(OnChange.should_send(changed, || panic!("unexpected read")), changed);
        }
    }

    #[test]
    fn unchanged_mouse_motion_repeats_and_idle_mouse_stays_quiet() {
        assert!(RepeatNonzero.should_send(true, || panic!("unexpected read")));
        assert!(RepeatNonzero.should_send(false, || true));
        assert!(!RepeatNonzero.should_send(false, || false));
    }
}
