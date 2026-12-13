//! Forwarding: sending an existing message into a chat so that it keeps its
//! original sender.

use crate::domain::message::MessageLocation;

use super::send_message::SendMessageSourceError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardMessageError {
    /// Telegram does not let the message be forwarded.
    NotForwardable,
    Source(SendMessageSourceError),
}

pub trait MessageForwarder {
    /// Whether Telegram lets `message` be forwarded.
    fn can_be_forwarded(&self, message: MessageLocation) -> Result<bool, SendMessageSourceError>;

    /// Forwards `message` into the chat, or into a specific forum topic of
    /// it when `topic_id` is `Some`.
    fn forward_message(
        &self,
        message: MessageLocation,
        chat_id: i64,
        topic_id: Option<i32>,
    ) -> Result<(), ForwardMessageError>;
}
