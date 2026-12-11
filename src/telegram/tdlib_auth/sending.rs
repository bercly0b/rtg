use crate::domain::attachment::{MediaMetadata, OutgoingAttachment};
use crate::domain::message::MessageLocation;
use crate::usecases::edit_message::EditMessageSourceError;
use crate::usecases::forward_message::ForwardMessageError;
use crate::usecases::send_attachment::SendAttachmentError;
use crate::usecases::send_message::SendMessageSourceError;

use super::error_mapping::{map_edit_message_error, map_send_message_error};
use super::TdLibAuthBackend;

const MEBIBYTE: u64 = 1024 * 1024;

/// The largest file Telegram lets an account upload: 2000 MB, or 4000 MB
/// with Telegram Premium. TDLib has no option that reports it.
pub(super) fn max_upload_bytes(is_premium: bool) -> u64 {
    if is_premium {
        4000 * MEBIBYTE
    } else {
        2000 * MEBIBYTE
    }
}

impl TdLibAuthBackend {
    /// Sends a text message to a chat or forum topic.
    pub fn send_message(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: &str,
        reply_to_message_id: Option<i64>,
    ) -> Result<(), SendMessageSourceError> {
        self.client
            .send_message(chat_id, topic_id, text, reply_to_message_id)
            .map_err(map_send_message_error)?;

        tracing::debug!(
            chat_id,
            topic_id = ?topic_id,
            text_len = text.len(),
            "Message sent via TDLib"
        );
        Ok(())
    }

    pub fn edit_message(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
    ) -> Result<(), EditMessageSourceError> {
        self.client
            .edit_message_text(chat_id, message_id, text)
            .map_err(map_edit_message_error)?;

        tracing::debug!(
            chat_id,
            message_id,
            text_len = text.len(),
            "Message edited via TDLib"
        );
        Ok(())
    }

    pub fn can_be_forwarded(
        &self,
        message: MessageLocation,
    ) -> Result<bool, SendMessageSourceError> {
        self.client
            .get_message_properties(message.chat_id, message.message_id)
            .map(|properties| properties.can_be_forwarded)
            .map_err(map_send_message_error)
    }

    pub fn forward_message(
        &self,
        message: MessageLocation,
        chat_id: i64,
        topic_id: Option<i32>,
    ) -> Result<(), ForwardMessageError> {
        self.client
            .forward_message(chat_id, topic_id, message.chat_id, message.message_id)
            .map_err(|error| ForwardMessageError::Source(map_send_message_error(error)))?
            .ok_or(ForwardMessageError::NotForwardable)?;

        tracing::debug!(chat_id, topic_id = ?topic_id, "Message forwarded via TDLib");
        Ok(())
    }

    /// Sends a voice note to a chat or forum topic.
    pub fn send_voice_note(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        file_path: &str,
        duration: i32,
        waveform: &str,
    ) -> Result<(), SendMessageSourceError> {
        self.client
            .send_voice_note(chat_id, topic_id, file_path, duration, waveform)
            .map_err(map_send_message_error)?;

        tracing::debug!(
            chat_id,
            topic_id = ?topic_id,
            file_path,
            duration,
            "Voice note sent via TDLib"
        );
        Ok(())
    }

    pub fn send_attachment(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        attachment: &OutgoingAttachment,
        metadata: &MediaMetadata,
    ) -> Result<(), SendAttachmentError> {
        // An unknown Premium status counts as none: the lower limit is the
        // one every account has.
        let is_premium = self.client.is_premium().unwrap_or(false);
        if attachment.size_bytes > max_upload_bytes(is_premium) {
            return Err(SendAttachmentError::TooLarge);
        }

        self.client
            .send_attachment(chat_id, topic_id, attachment, metadata)
            .map_err(|error| SendAttachmentError::Source(map_send_message_error(error)))?;

        tracing::debug!(
            chat_id,
            topic_id = ?topic_id,
            path = attachment.path,
            kind = ?attachment.kind,
            "Attachment sent via TDLib"
        );
        Ok(())
    }
}
