//! Agent commands (`rtg agent ...`): their logic and the JSON they answer
//! with. See `docs/features/agent-commands.md`.

mod error;
mod lock;
mod whoami;

use std::time::Duration;

use serde::Serialize;

use crate::infra::config::AgentAccess;

pub use error::AgentError;
pub use lock::{
    acquire_agent_command_lock, acquire_instance_lock_after_agent_commands, AgentLockError,
};
pub use whoami::whoami;

/// How long an agent command waits for another agent command to finish.
pub const AGENT_LOCK_WAIT: Duration = Duration::from_secs(10);

/// How long `rtg run` and `rtg logout` wait for an agent command to finish.
pub const TUI_LOCK_WAIT: Duration = Duration::from_secs(5);

const SYNC_WAIT: Duration = Duration::from_secs(10);

/// The account RTG is signed in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub name: String,
    /// Without the leading `@`.
    pub username: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountUnavailable;

pub trait AccountSource {
    fn account(&self) -> Result<Account, AccountUnavailable>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncError {
    /// There is no network.
    Network,
    /// Telegram is reachable, but catching up took longer than the wait.
    Timeout,
}

/// The Telegram session of one agent command.
pub trait AgentSession {
    /// Whether a signed-in session is stored; never starts a sign-in.
    fn is_authorized(&mut self) -> bool;

    /// Blocks until the session has caught up with the server.
    fn wait_until_synced(&self, timeout: Duration) -> Result<(), SyncError>;
}

/// Refuses a reading command when agent access is off.
pub fn ensure_reading_allowed(access: AgentAccess) -> Result<(), AgentError> {
    match access {
        AgentAccess::Off => Err(AgentError::agent_access_off()),
        AgentAccess::Read | AgentAccess::All => Ok(()),
    }
}

/// Runs `command` on a session that is signed in and has caught up with the
/// server, and returns its answer as the line for stdout.
pub fn answer<S: AgentSession, T: Serialize>(
    session: &mut S,
    command: impl FnOnce(&S) -> Result<T, AgentError>,
) -> Result<String, AgentError> {
    if !session.is_authorized() {
        return Err(AgentError::not_logged_in());
    }
    session
        .wait_until_synced(SYNC_WAIT)
        .map_err(|error| match error {
            SyncError::Network => AgentError::network(),
            SyncError::Timeout => AgentError::sync_timeout(),
        })?;

    let answer = command(session)?;
    serde_json::to_string(&answer).map_err(AgentError::internal)
}

impl From<AgentLockError> for AgentError {
    fn from(error: AgentLockError) -> Self {
        match error {
            AgentLockError::TuiRunning => Self::tui_running(),
            AgentLockError::Busy => Self::busy(),
            AgentLockError::Io(error) => Self::internal(error),
        }
    }
}

#[cfg(test)]
mod tests;
