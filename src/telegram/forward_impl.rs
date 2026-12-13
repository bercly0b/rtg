use crate::{
    domain::message::MessageLocation,
    usecases::{
        forward_message::{ForwardMessageError, MessageForwarder},
        send_message::SendMessageSourceError,
    },
};

use super::TelegramAdapter;

impl MessageForwarder for TelegramAdapter {
    fn can_be_forwarded(&self, message: MessageLocation) -> Result<bool, SendMessageSourceError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.can_be_forwarded(message),
            None => Err(SendMessageSourceError::Unavailable),
        }
    }

    fn forward_message(
        &self,
        message: MessageLocation,
        chat_id: i64,
        topic_id: Option<i32>,
    ) -> Result<(), ForwardMessageError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.forward_message(message, chat_id, topic_id),
            None => Err(ForwardMessageError::Source(
                SendMessageSourceError::Unavailable,
            )),
        }
    }
}
