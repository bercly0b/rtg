use std::time::{Duration, Instant};

use super::*;
use crate::domain::update_check::InstallChannel;

fn update() -> AvailableUpdate {
    AvailableUpdate {
        version: "0.2.0".to_owned(),
        channel: InstallChannel::ReleaseInstaller,
    }
}

fn ago(seconds: u64) -> Instant {
    Instant::now() - Duration::from_secs(seconds)
}

fn not_installed() -> SelfUpdateProgress {
    SelfUpdateProgress::NotInstalled {
        message: "rtg 0.1.14 is up to date".to_owned(),
    }
}

#[test]
fn update_notice_is_shown_for_a_minute() {
    let mut state = ShellState::default();
    assert_eq!(state.update_notice(), None);

    state.set_available_update_at(update(), ago(50));
    assert_eq!(state.update_notice(), Some(&update()));

    state.set_available_update_at(update(), ago(61));
    assert_eq!(state.update_notice(), None);
}

#[test]
fn reason_nothing_was_installed_is_shown_for_ten_seconds() {
    let mut state = ShellState::default();

    state.set_self_update_at(not_installed(), ago(8));
    assert_eq!(state.self_update(), Some(&not_installed()));

    state.set_self_update_at(not_installed(), ago(11));
    assert_eq!(state.self_update(), None);
}

#[test]
fn running_and_installed_self_update_do_not_expire() {
    for progress in [
        SelfUpdateProgress::Checking,
        SelfUpdateProgress::Installing {
            version: "0.2.0".to_owned(),
        },
        SelfUpdateProgress::Installed {
            version: "0.2.0".to_owned(),
        },
    ] {
        let mut state = ShellState::default();
        state.set_self_update_at(progress.clone(), ago(3_600));

        assert_eq!(state.self_update(), Some(&progress));
    }
}

#[test]
fn update_notice_comes_back_after_a_self_update_that_installed_nothing() {
    let mut state = ShellState::default();
    state.set_available_update_at(update(), ago(30));
    state.set_self_update_at(not_installed(), ago(11));

    assert_eq!(state.self_update(), None);
    assert_eq!(state.update_notice(), Some(&update()));
}
