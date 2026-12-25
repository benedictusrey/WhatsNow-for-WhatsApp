//! The rules of the app lock.

use std::time::{Duration, Instant};

/// Seconds to wait after `failures` consecutive wrong passwords: none for the
/// first four, then 1, 2, 4 ... capped at 30. Pure and unit-tested.
pub fn backoff_secs(failures: u32) -> u64 {
    if failures < 5 {
        0
    } else {
        (1u64 << (failures - 5).min(5)).min(30)
    }
}

/// Consecutive wrong passwords and the moment further attempts are allowed.
#[derive(Default)]
pub struct Attempts {
    failures: u32,
    until: Option<Instant>,
}

impl Attempts {
    /// Seconds still to wait before another password attempt is accepted.
    pub fn remaining_secs(&self) -> Option<u64> {
        let remaining = self.until?.checked_duration_since(Instant::now())?;
        Some(remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0))
    }

    pub fn record_failure(&mut self) {
        self.failures = self.failures.saturating_add(1);
        let wait = backoff_secs(self.failures);
        self.until = (wait > 0).then(|| Instant::now() + Duration::from_secs(wait));
    }
}

/// Whether a window label should be hidden behind the lock screen. Pure, unit-tested.
/// The lock window itself is never hidden; everything user-facing (`wa-*` + settings) is.
pub fn should_hide(label: &str) -> bool {
    label != "lock" && (label.starts_with("wa-") || label == "settings")
}

/// Pure predicate behind the lock-window IPC guard.
pub fn is_lock_label(label: &str) -> bool {
    label == "lock"
}

/// What the idle watcher should do. A running call is in use even when nobody
/// touches the mouse, and an app that sits in the tray must not put its password
/// prompt over whatever the user is watching. Pure and unit-tested.
#[derive(Debug, PartialEq, Eq)]
pub enum IdleLock {
    Wait,
    Quiet,
    Prompt,
}

pub fn idle_lock_decision(call_open: bool, on_screen: bool) -> IdleLock {
    match (call_open, on_screen) {
        (true, _) => IdleLock::Wait,
        (false, false) => IdleLock::Quiet,
        (false, true) => IdleLock::Prompt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_hide_covers_accounts_and_settings() {
        assert!(should_hide("wa-default"));
        assert!(should_hide("wa-acct-3"));
        assert!(should_hide("settings"));
    }

    #[test]
    fn should_hide_never_hides_the_lock_window() {
        assert!(!should_hide("lock"));
        assert!(!should_hide("some-future-internal-panel"));
    }

    #[test]
    fn backoff_grows_after_five_failures_and_is_capped() {
        for failures in 0..5 {
            assert_eq!(backoff_secs(failures), 0);
        }
        assert_eq!(backoff_secs(5), 1);
        assert_eq!(backoff_secs(6), 2);
        assert_eq!(backoff_secs(7), 4);
        assert_eq!(backoff_secs(8), 8);
        assert_eq!(backoff_secs(9), 16);
        assert_eq!(backoff_secs(10), 30);
        assert_eq!(backoff_secs(u32::MAX), 30);
    }

    #[test]
    fn idle_lock_waits_for_calls_and_stays_quiet_in_the_tray() {
        assert_eq!(idle_lock_decision(true, true), IdleLock::Wait);
        assert_eq!(idle_lock_decision(true, false), IdleLock::Wait);
        assert_eq!(idle_lock_decision(false, false), IdleLock::Quiet);
        assert_eq!(idle_lock_decision(false, true), IdleLock::Prompt);
    }

    #[test]
    fn is_lock_label_matches_only_lock() {
        assert!(is_lock_label("lock"));
        assert!(!is_lock_label("settings"));
        assert!(!is_lock_label("wa-default"));
    }
}
