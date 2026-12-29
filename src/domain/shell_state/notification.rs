use std::time::{Duration, Instant};

use super::ShellState;

const NOTIFICATION_TTL: Duration = Duration::from_secs(3);

/// A status-bar message. Equality ignores `shown_at`, so states showing the
/// same message compare equal whenever it was set.
#[derive(Debug, Clone)]
pub(super) struct Notification {
    text: String,
    shown_at: Instant,
    /// Stays until another notification replaces it or it is cleared.
    lasting: bool,
}

impl PartialEq for Notification {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for Notification {}

impl ShellState {
    pub fn set_notification(&mut self, text: impl Into<String>) {
        self.notification = Some(Notification {
            text: text.into(),
            shown_at: Instant::now(),
            lasting: false,
        });
    }

    /// Shows a notification about something still going on: it does not
    /// expire by itself.
    pub fn set_lasting_notification(&mut self, text: impl Into<String>) {
        self.notification = Some(Notification {
            text: text.into(),
            shown_at: Instant::now(),
            lasting: true,
        });
    }

    pub fn clear_notification(&mut self) {
        self.notification = None;
    }

    /// Returns the notification text if it hasn't expired yet.
    pub fn active_notification(&self) -> Option<&str> {
        self.notification
            .as_ref()
            .filter(|n| n.lasting || n.shown_at.elapsed() < NOTIFICATION_TTL)
            .map(|n| n.text.as_str())
    }

    #[cfg(test)]
    pub fn set_notification_at(&mut self, text: impl Into<String>, at: Instant) {
        self.notification = Some(Notification {
            text: text.into(),
            shown_at: at,
            lasting: false,
        });
    }

    /// Makes the current notification look as if it was shown at `at`.
    #[cfg(test)]
    pub fn age_notification(&mut self, at: Instant) {
        if let Some(notification) = self.notification.as_mut() {
            notification.shown_at = at;
        }
    }
}
