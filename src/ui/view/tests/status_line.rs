use std::time::{Duration, Instant};

use unicode_width::UnicodeWidthStr;

use crate::domain::download_speed::MIN_TRACKED_FILE_SIZE;
use crate::domain::events::ConnectivityStatus;
use crate::domain::shell_state::ShellState;
use crate::domain::update_check::{AvailableUpdate, InstallChannel, SelfUpdateProgress};

use super::{super::status_line, line_to_string};

const STATUS_WIDTH: usize = 80;

#[test]
fn status_line_renders_connected_label() {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Connected);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("Connected"));
    assert!(text.contains("\u{25CF}"));
}

#[test]
fn status_line_renders_disconnected_label() {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Disconnected);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("Disconnected"));
}

#[test]
fn status_line_renders_updating_label() {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Updating);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("Updating"));
}

#[test]
fn status_line_renders_connecting_label() {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Connecting);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("Connecting"));
}

#[test]
fn connecting_label_cycles_through_dot_count_pattern() {
    assert_eq!(status_line::connecting_label_for_phase(0), "Connecting.");
    assert_eq!(status_line::connecting_label_for_phase(1), "Connecting..");
    assert_eq!(status_line::connecting_label_for_phase(2), "Connecting...");
    assert_eq!(status_line::connecting_label_for_phase(3), "Connecting..");
    // Cycle wraps so the next frame returns to a single dot.
    assert_eq!(status_line::connecting_label_for_phase(4), "Connecting.");
    assert_eq!(status_line::connecting_label_for_phase(7), "Connecting..");
}

#[test]
fn status_line_contains_help_hint() {
    let state = ShellState::default();

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("? for help"));
}

#[test]
fn status_line_shows_notification_when_set() {
    let mut state = ShellState::default();
    state.set_notification("Copied to clipboard");

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("Copied to clipboard"));
}

#[test]
fn status_line_without_notification_has_no_extra_text() {
    let state = ShellState::default();

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(!text.contains("Copied"));
    assert!(!text.contains("deleted"));
}

#[test]
fn status_line_hides_expired_notification() {
    let mut state = ShellState::default();
    let expired = std::time::Instant::now() - std::time::Duration::from_secs(5);
    state.set_notification_at("Old message", expired);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(!text.contains("Old message"));
}

#[test]
fn status_line_truncates_long_notification() {
    let mut state = ShellState::default();
    state.set_notification("A".repeat(200));

    let line = status_line::status_line(&state, 40);
    let text = line_to_string(&line);

    assert!(text.contains("? for help"));
    assert!(text.width() <= 40);
}

fn state_downloading(bytes_per_second: u64) -> ShellState {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Connected);
    let start = Instant::now() - Duration::from_secs(2);
    let meter = state.download_speed_mut();
    meter.record_progress(1, MIN_TRACKED_FILE_SIZE, 0, start);
    meter.record_progress(
        1,
        MIN_TRACKED_FILE_SIZE,
        bytes_per_second,
        start + Duration::from_secs(1),
    );
    state
}

#[test]
fn status_line_shows_download_speed_after_connectivity_label() {
    let state = state_downloading(1_572_864);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("Connected  \u{2193} 1.5 MB/s"), "{text}");
}

#[test]
fn status_line_without_download_has_no_speed() {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Connected);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(!text.contains("/s"));
}

#[test]
fn status_line_shows_download_speed_with_notification() {
    let mut state = state_downloading(1_572_864);
    state.set_notification("A".repeat(200));

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("MB/s  AAA"), "{text}");
    assert!(text.ends_with("? for help "));
    assert_eq!(text.width(), STATUS_WIDTH);
}

#[test]
fn download_speed_below_one_kilobyte_is_shown_in_bytes() {
    assert_eq!(status_line::format_download_speed(0), "\u{2193} 0 B/s");
    assert_eq!(
        status_line::format_download_speed(1_023),
        "\u{2193} 1023 B/s"
    );
}

#[test]
fn download_speed_is_shown_in_binary_kilobytes_and_megabytes() {
    assert_eq!(
        status_line::format_download_speed(1_024),
        "\u{2193} 1.0 KB/s"
    );
    assert_eq!(
        status_line::format_download_speed(512 * 1_024),
        "\u{2193} 512 KB/s"
    );
    assert_eq!(
        status_line::format_download_speed(1_048_576),
        "\u{2193} 1.0 MB/s"
    );
    assert_eq!(
        status_line::format_download_speed(8 * 1_048_576),
        "\u{2193} 8.0 MB/s"
    );
}

#[test]
fn download_speed_has_one_truncated_decimal_up_to_99() {
    assert_eq!(
        status_line::format_download_speed(7_000_000),
        "\u{2193} 6.6 MB/s"
    );
    assert_eq!(
        status_line::format_download_speed(1_048_575),
        "\u{2193} 1023 KB/s"
    );
    assert_eq!(
        status_line::format_download_speed(100 * 1_024 - 1),
        "\u{2193} 99.9 KB/s"
    );
    assert_eq!(
        status_line::format_download_speed(150 * 1_048_576 + 900_000),
        "\u{2193} 150 MB/s"
    );
}

// -- compute_input_height tests --

#[test]
fn compute_input_height_empty_text_returns_one() {
    assert_eq!(status_line::compute_input_height("", 80), 1);
}

#[test]
fn compute_input_height_short_text_returns_one() {
    assert_eq!(status_line::compute_input_height("Hello", 80), 1);
}

#[test]
fn compute_input_height_long_text_wraps() {
    let text = "a".repeat(32);
    assert_eq!(status_line::compute_input_height(&text, 20), 2);
}

#[test]
fn compute_input_height_capped_at_twenty() {
    let text = "a".repeat(5000);
    assert_eq!(status_line::compute_input_height(&text, 20), 20);
}

#[test]
fn compute_input_height_counts_explicit_newlines() {
    assert_eq!(status_line::compute_input_height("a\nb\nc", 80), 3);
}

#[test]
fn compute_input_height_counts_trailing_newline() {
    assert_eq!(status_line::compute_input_height("a\n", 80), 2);
}

#[test]
fn compute_input_height_combines_newlines_and_wrapping() {
    let text = format!("{}\nb", "a".repeat(32));
    assert_eq!(status_line::compute_input_height(&text, 20), 3);
}

#[test]
fn compute_input_height_zero_width_returns_one() {
    assert_eq!(status_line::compute_input_height("hello", 0), 1);
}

#[test]
fn compute_input_height_narrow_width_returns_one() {
    assert_eq!(status_line::compute_input_height("hello", 4), 1);
}

fn state_with_update(channel: InstallChannel) -> ShellState {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Connected);
    state.set_available_update(AvailableUpdate {
        version: "0.2.0".to_owned(),
        channel,
    });
    state
}

#[test]
fn status_line_shows_available_update_before_help_hint() {
    let state = state_with_update(InstallChannel::ReleaseInstaller);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(
        text.ends_with("v0.2.0 available: rtg update  ? for help "),
        "{text}"
    );
    assert!(text.starts_with(" \u{25CF} Connected "), "{text}");
    assert_eq!(text.width(), STATUS_WIDTH);
}

#[test]
fn update_notice_names_how_to_update_the_install_channel() {
    for (channel, hint) in [
        (InstallChannel::ReleaseInstaller, "rtg update"),
        (InstallChannel::Homebrew, "brew upgrade rtg"),
        (InstallChannel::CratesIo, "cargo install --locked rtg-tui"),
        (
            InstallChannel::Unknown,
            "https://github.com/bercly0b/rtg/releases/latest",
        ),
    ] {
        let update = AvailableUpdate {
            version: "0.2.0".to_owned(),
            channel,
        };
        assert_eq!(
            status_line::format_update_notice(&update),
            format!("v0.2.0 available: {hint}")
        );
    }
}

#[test]
fn update_check_takes_the_place_of_the_update_notice() {
    let mut state = state_with_update(InstallChannel::ReleaseInstaller);
    state.set_self_update(SelfUpdateProgress::Checking);

    let text = line_to_string(&status_line::status_line(&state, STATUS_WIDTH));

    assert!(
        text.ends_with("Checking for updates...  ? for help "),
        "{text}"
    );
    assert!(!text.contains("available"), "{text}");
}

#[test]
fn running_installer_names_the_version_it_installs() {
    let mut state = state_with_update(InstallChannel::ReleaseInstaller);
    state.set_self_update(SelfUpdateProgress::Installing {
        version: "0.2.0".to_owned(),
    });

    let text = line_to_string(&status_line::status_line(&state, STATUS_WIDTH));

    assert!(
        text.ends_with("Updating to v0.2.0...  ? for help "),
        "{text}"
    );
}

#[test]
fn reason_nothing_was_installed_is_shown_until_it_expires() {
    let mut state = state_with_update(InstallChannel::ReleaseInstaller);
    let not_installed = SelfUpdateProgress::NotInstalled {
        message: "rtg 0.1.14 is up to date".to_owned(),
    };
    state.set_self_update(not_installed.clone());

    let text = line_to_string(&status_line::status_line(&state, STATUS_WIDTH));

    assert!(
        text.ends_with("rtg 0.1.14 is up to date  ? for help "),
        "{text}"
    );
    assert!(text.starts_with(" \u{25CF} Connected  "), "{text}");

    state.set_self_update_at(not_installed, Instant::now() - Duration::from_secs(11));

    let text = line_to_string(&status_line::status_line(&state, STATUS_WIDTH));

    assert!(
        text.ends_with("v0.2.0 available: rtg update  ? for help "),
        "{text}"
    );
}

#[test]
fn update_notice_is_hidden_after_a_minute() {
    let mut state = state_with_update(InstallChannel::ReleaseInstaller);
    state.set_available_update_at(
        AvailableUpdate {
            version: "0.2.0".to_owned(),
            channel: InstallChannel::ReleaseInstaller,
        },
        Instant::now() - Duration::from_secs(61),
    );

    let text = line_to_string(&status_line::status_line(&state, STATUS_WIDTH));

    assert!(!text.contains("available"), "{text}");
}

#[test]
fn installed_self_update_asks_for_a_restart() {
    let mut state = state_with_update(InstallChannel::ReleaseInstaller);
    state.set_self_update(SelfUpdateProgress::Installed {
        version: "0.2.0".to_owned(),
    });

    let text = line_to_string(&status_line::status_line(&state, STATUS_WIDTH));

    assert!(
        text.ends_with("Updated to v0.2.0, restart rtg  ? for help "),
        "{text}"
    );
    assert_eq!(text.width(), STATUS_WIDTH);
}

#[test]
fn status_line_without_update_has_no_update_notice() {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Connected);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(!text.contains("available"), "{text}");
}

#[test]
fn status_line_cuts_update_notice_to_the_room_left() {
    let state = state_with_update(InstallChannel::CratesIo);

    let line = status_line::status_line(&state, 40);
    let text = line_to_string(&line);

    assert_eq!(text, " \u{25CF} Connected  v0.2.0 ava...  ? for help ");
    assert_eq!(text.width(), 40);
}

#[test]
fn status_line_drops_update_notice_without_room_for_it() {
    let state = state_with_update(InstallChannel::CratesIo);

    let line = status_line::status_line(&state, 27);
    let text = line_to_string(&line);

    assert_eq!(text, " \u{25CF} Connected    ? for help ");
}

#[test]
fn status_line_shows_short_notification_and_update_notice_together() {
    let mut state = state_with_update(InstallChannel::ReleaseInstaller);
    state.set_notification("Saved: a.pdf");

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("Connected  Saved: a.pdf "), "{text}");
    assert!(
        text.ends_with("v0.2.0 available: rtg update  ? for help "),
        "{text}"
    );
    assert_eq!(text.width(), STATUS_WIDTH);
}

#[test]
fn long_notification_hides_update_notice_until_it_expires() {
    let mut state = state_with_update(InstallChannel::ReleaseInstaller);
    state.set_notification("A".repeat(200));

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("AAA"), "{text}");
    assert!(!text.contains("available"), "{text}");
    assert_eq!(text.width(), STATUS_WIDTH);

    let expired = Instant::now() - Duration::from_secs(5);
    state.set_notification_at("A".repeat(200), expired);

    let line = status_line::status_line(&state, STATUS_WIDTH);
    let text = line_to_string(&line);

    assert!(text.contains("v0.2.0 available: rtg update"), "{text}");
}
