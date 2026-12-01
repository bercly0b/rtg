use std::time::{Duration, Instant};

use super::*;

#[test]
fn notification_none_by_default() {
    let state = ShellState::default();
    assert!(state.active_notification().is_none());
}

#[test]
fn set_notification_makes_it_active() {
    let mut state = ShellState::default();
    state.set_notification("Copied to clipboard");
    assert_eq!(state.active_notification(), Some("Copied to clipboard"));
}

#[test]
fn notification_expires_after_ttl() {
    let mut state = ShellState::default();
    let expired = Instant::now() - Duration::from_secs(5);
    state.set_notification_at("Old message", expired);
    assert!(state.active_notification().is_none());
}

#[test]
fn fresh_notification_replaces_previous() {
    let mut state = ShellState::default();
    state.set_notification("First");
    state.set_notification("Second");
    assert_eq!(state.active_notification(), Some("Second"));
}

#[test]
fn states_with_same_notification_set_at_different_times_are_equal() {
    let mut earlier = ShellState::default();
    earlier.set_notification_at("Saved", Instant::now() - Duration::from_secs(1));
    let mut later = ShellState::default();
    later.set_notification("Saved");

    assert_eq!(earlier, later);
}

#[test]
fn states_with_different_notifications_are_not_equal() {
    let mut first = ShellState::default();
    first.set_notification("Saved");
    let mut second = ShellState::default();
    second.set_notification("Save failed");

    assert_ne!(first, second);
    assert_ne!(first, ShellState::default());
}
