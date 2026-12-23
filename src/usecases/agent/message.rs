//! A message in the JSON an agent reads.

use serde::Serialize;

use crate::domain::{
    local_time::LocalTime,
    message::{Message, MessageMedia, MessageSender},
};

use super::ChatDirectory;

/// The most characters of a message text an answer carries unless the agent
/// asks for the full text.
const TEXT_LIMIT: usize = 1000;

#[derive(Debug, Serialize)]
struct SenderJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<i64>,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
}

#[derive(Debug, Serialize)]
struct AttachmentJson {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MessageJson {
    id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    sender: SenderJson,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    is_outgoing: bool,
    text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    text_truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to_message_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    forwarded_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attachment: Option<AttachmentJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    topic_id: Option<i32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    is_edited: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    is_service: bool,
}

/// What a message does not tell by itself.
pub(super) struct MessageContext {
    pub chat_id: i64,
    /// The forum topic the message lies in.
    pub topic_id: Option<i32>,
    pub full_text: bool,
}

impl MessageJson {
    pub(super) fn new(
        directory: &impl ChatDirectory,
        message: Message,
        context: MessageContext,
    ) -> Self {
        let (text, text_truncated) = if context.full_text {
            (message.text, false)
        } else {
            truncated(message.text)
        };
        let (sender_id, username) = match message.sender {
            Some(sender) => {
                let (MessageSender::User(id) | MessageSender::Chat(id)) = sender;
                (Some(id), directory.sender_username(sender))
            }
            None => (None, None),
        };

        Self {
            id: message.id,
            date: LocalTime::from_unix_millis(message.timestamp_ms).map(LocalTime::rfc3339_utc),
            sender: SenderJson {
                id: sender_id,
                name: message.sender_name,
                username,
            },
            is_outgoing: message.is_outgoing,
            text,
            text_truncated,
            reply_to_message_id: message
                .reply_to
                .and_then(|reply| reply.target)
                .filter(|target| target.chat_id == context.chat_id)
                .map(|target| target.message_id),
            forwarded_from: message.forward_info.map(|forward| forward.sender_name),
            attachment: attachment_kind(message.media).map(|kind| AttachmentJson {
                kind,
                file_name: message.file_info.and_then(|file| file.file_name),
            }),
            topic_id: context.topic_id,
            is_edited: message.is_edited,
            is_service: message.is_service,
        }
    }
}

/// Cuts the text at the limit, counted in characters; nothing else about the
/// text is changed.
fn truncated(text: String) -> (String, bool) {
    match text.char_indices().nth(TEXT_LIMIT) {
        Some((cut, _)) => (text[..cut].to_owned(), true),
        None => (text, false),
    }
}

fn attachment_kind(media: MessageMedia) -> Option<&'static str> {
    Some(match media {
        MessageMedia::None => return None,
        MessageMedia::Photo => "photo",
        MessageMedia::Voice => "voice",
        MessageMedia::Video => "video",
        MessageMedia::VideoNote => "video_note",
        MessageMedia::Sticker => "sticker",
        MessageMedia::Document => "document",
        MessageMedia::Audio => "audio",
        MessageMedia::Animation => "animation",
        MessageMedia::Contact => "contact",
        MessageMedia::Location => "location",
        MessageMedia::Poll => "poll",
        MessageMedia::Call => "call",
        MessageMedia::VideoCall => "video_call",
        MessageMedia::Other => "other",
    })
}
