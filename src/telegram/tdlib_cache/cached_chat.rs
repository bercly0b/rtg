use tdlib_rs::enums::{ChatActionBar, ChatType};
use tdlib_rs::types::{Chat, ChatPosition, Message};

use crate::telegram::tdlib_mappers::{extract_message_preview, get_sender_user_id};

/// What the cache keeps of a TDLib `Chat`: only the fields its readers use.
///
/// A full `Chat` takes about 15.7 KB inline, which made the chat table the
/// largest allocation of the process (see ADR 0005).
#[derive(Debug, Clone)]
pub struct CachedChat {
    pub id: i64,
    /// As TDLib gives it: empty for the chat with a deleted account.
    pub title: String,
    pub r#type: ChatType,
    pub positions: Vec<ChatPosition>,
    pub unread_count: i32,
    pub unread_reaction_count: i32,
    pub last_read_outbox_message_id: i64,
    /// Whether the chat shows the `chatActionBarReportAddBlock` action bar.
    pub has_report_add_block_bar: bool,
    pub last_message: Option<CachedLastMessage>,
}

#[derive(Debug, Clone)]
pub struct CachedLastMessage {
    pub id: i64,
    pub date: i32,
    pub is_outgoing: bool,
    /// `None` when the message is sent on behalf of a chat.
    pub sender_user_id: Option<i64>,
    pub preview: Option<String>,
}

impl From<Chat> for CachedChat {
    fn from(chat: Chat) -> Self {
        Self {
            id: chat.id,
            title: chat.title,
            r#type: chat.r#type,
            positions: chat.positions,
            unread_count: chat.unread_count,
            unread_reaction_count: chat.unread_reaction_count,
            last_read_outbox_message_id: chat.last_read_outbox_message_id,
            has_report_add_block_bar: is_report_add_block_bar(chat.action_bar.as_ref()),
            last_message: chat.last_message.as_ref().map(CachedLastMessage::from),
        }
    }
}

impl From<&Message> for CachedLastMessage {
    fn from(message: &Message) -> Self {
        Self {
            id: message.id,
            date: message.date,
            is_outgoing: message.is_outgoing,
            sender_user_id: get_sender_user_id(&message.sender_id),
            preview: extract_message_preview(&message.content),
        }
    }
}

pub(super) fn is_report_add_block_bar(action_bar: Option<&ChatActionBar>) -> bool {
    matches!(action_bar, Some(ChatActionBar::ReportAddBlock(_)))
}
