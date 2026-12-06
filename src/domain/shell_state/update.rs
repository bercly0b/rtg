use std::time::{Duration, Instant};

use super::{AvailableUpdate, SelfUpdateProgress, ShellState};

/// How long the update notice stays in the status bar after the update check
/// finds a release.
const UPDATE_NOTICE_TTL: Duration = Duration::from_secs(60);

/// How long the status bar says why a self-update installed nothing.
const NOT_INSTALLED_TTL: Duration = Duration::from_secs(10);

/// A value with the moment it appeared. Equality ignores the moment, so
/// states showing the same value compare equal whenever it was set.
#[derive(Debug, Clone)]
pub(super) struct Shown<T> {
    value: T,
    since: Instant,
}

impl<T: PartialEq> PartialEq for Shown<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T: Eq> Eq for Shown<T> {}

impl ShellState {
    /// The newer release to name in the status bar; `None` once the notice
    /// has been there for its time, until the next start of RTG.
    pub fn update_notice(&self) -> Option<&AvailableUpdate> {
        self.available_update
            .as_ref()
            .filter(|update| update.since.elapsed() < UPDATE_NOTICE_TTL)
            .map(|update| &update.value)
    }

    pub fn set_available_update(&mut self, update: AvailableUpdate) {
        self.available_update = Some(Shown {
            value: update,
            since: Instant::now(),
        });
    }

    #[cfg(test)]
    pub fn set_available_update_at(&mut self, update: AvailableUpdate, at: Instant) {
        self.available_update = Some(Shown {
            value: update,
            since: at,
        });
    }

    /// The self-update the user started; `None` again once the reason nothing
    /// was installed has been shown for its time.
    pub fn self_update(&self) -> Option<&SelfUpdateProgress> {
        self.self_update
            .as_ref()
            .filter(|progress| {
                !matches!(progress.value, SelfUpdateProgress::NotInstalled { .. })
                    || progress.since.elapsed() < NOT_INSTALLED_TTL
            })
            .map(|progress| &progress.value)
    }

    pub fn set_self_update(&mut self, progress: SelfUpdateProgress) {
        self.self_update = Some(Shown {
            value: progress,
            since: Instant::now(),
        });
    }

    #[cfg(test)]
    pub fn set_self_update_at(&mut self, progress: SelfUpdateProgress, at: Instant) {
        self.self_update = Some(Shown {
            value: progress,
            since: at,
        });
    }
}
