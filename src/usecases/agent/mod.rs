//! Agent commands (`rtg agent ...`): their logic and the JSON they answer
//! with. See `docs/features/agent-commands.md`.

mod address;
mod chat;
mod chats;
mod error;
mod folders;
mod history;
mod lock;
mod mark_read;
mod message;
mod ports;
mod search;
mod send;
mod skill;
mod unread;
mod whoami;

use std::time::Duration;

use serde::Serialize;

use crate::infra::config::AgentAccess;

pub use address::ChatAddress;
pub use chats::{chats, ChatsQuery, DEFAULT_CHATS_LIMIT, MAX_CHATS_LIMIT};
pub use error::AgentError;
pub use folders::{folders, ChatListChoice};
pub use history::{history, HistoryFrom, HistoryQuery, DEFAULT_HISTORY_LIMIT, MAX_HISTORY_LIMIT};
pub use lock::{
    acquire_agent_command_lock, acquire_instance_lock_after_agent_commands, AgentLockError,
};
pub use mark_read::mark_read;
pub use ports::{
    Account, AccountSource, AccountUnavailable, AgentSession, AuthorizationUnknown, ChatDirectory,
    ChatLists, ChatListsSource, ChatSearchUnavailable, Delivery, DeliveryError, MessageDelivery,
    MessageHit, MessageHits, MessageSearch, MessageSearchUnavailable, OutgoingText, SyncError,
};
pub use search::{search, SearchQuery, DEFAULT_SEARCH_LIMIT, MAX_SEARCH_LIMIT};
pub use send::{send, SendQuery};
pub use skill::{install_skill, GUIDE};
pub use unread::{
    unread, UnreadQuery, DEFAULT_UNREAD_CHATS, DEFAULT_UNREAD_PER_CHAT, MAX_UNREAD_CHATS,
    MAX_UNREAD_PER_CHAT,
};
pub use whoami::whoami;

/// How long an agent command waits for another agent command to finish.
pub const AGENT_LOCK_WAIT: Duration = Duration::from_secs(10);

/// How long `rtg run` and `rtg logout` wait for an agent command to finish.
pub const TUI_LOCK_WAIT: Duration = Duration::from_secs(5);

const SYNC_WAIT: Duration = Duration::from_secs(10);

/// Refuses a reading command when agent access is off.
pub fn ensure_reading_allowed(access: AgentAccess) -> Result<(), AgentError> {
    match access {
        AgentAccess::Off => Err(AgentError::agent_access_off()),
        AgentAccess::Read | AgentAccess::All => Ok(()),
    }
}

/// Refuses a write command unless agent access allows everything.
pub fn ensure_writing_allowed(access: AgentAccess) -> Result<(), AgentError> {
    match access {
        AgentAccess::Off => Err(AgentError::agent_access_off()),
        AgentAccess::Read => Err(AgentError::write_not_allowed()),
        AgentAccess::All => Ok(()),
    }
}

/// What a write command leaves in the log. The text of a message is no part
/// of it.
fn write_log_line(command: &str, chat_id: i64, message_id: Option<i64>) -> String {
    let message = message_id.map_or_else(String::new, |id| format!(" message_id={id}"));
    format!("agent write command: {command} chat_id={chat_id}{message}")
}

/// Runs `command` on a session that is signed in and has caught up with the
/// server, and returns its answer as the line for stdout.
pub fn answer<S: AgentSession, T: Serialize>(
    session: &mut S,
    command: impl FnOnce(&S) -> Result<T, AgentError>,
) -> Result<String, AgentError> {
    let authorized = session
        .is_authorized()
        .map_err(|_| AgentError::internal("Telegram did not tell whether RTG is signed in."))?;
    if !authorized {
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
