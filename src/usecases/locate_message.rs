use crate::domain::{global_search_state::FoundMessage, message::MessageLocation};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocateMessageError {
    /// The message does not exist: it was deleted, or never was in the chat.
    NotFound,
    /// Telegram does not let the user see the message or its chat.
    Unavailable,
}

/// Looks up a message known only by its location, before a message jump to
/// it.
pub trait MessageLocator {
    /// Describes the message at `location` and its chat the way global search
    /// describes a found message.
    fn locate_message(&self, location: MessageLocation)
        -> Result<FoundMessage, LocateMessageError>;
}
