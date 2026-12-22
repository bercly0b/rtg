//! A chat in the JSON an agent reads.

use serde::Serialize;

use crate::domain::{
    chat::{ChatSummary, ChatType, WarningMark},
    global_search_state::FoundChat,
    local_time::LocalTime,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum ChatTypeJson {
    Private,
    Secret,
    Group,
    Channel,
}

impl From<ChatType> for ChatTypeJson {
    fn from(chat_type: ChatType) -> Self {
        match chat_type {
            ChatType::Private => Self::Private,
            ChatType::Secret => Self::Secret,
            ChatType::Group => Self::Group,
            ChatType::Channel => Self::Channel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum WarningJson {
    Scam,
    Fake,
    Stranger,
}

impl From<WarningMark> for WarningJson {
    fn from(mark: WarningMark) -> Self {
        match mark {
            WarningMark::Scam => Self::Scam,
            WarningMark::Fake => Self::Fake,
            WarningMark::Stranger => Self::Stranger,
        }
    }
}

#[derive(Debug, Serialize)]
struct LastMessageJson {
    id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sender_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

/// A chat of a chat list, or one found by its username.
#[derive(Debug, Serialize)]
pub struct ChatJson {
    id: i64,
    title: String,
    r#type: ChatTypeJson,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unread_count: Option<u32>,
    #[serde(skip_serializing_if = "is_false")]
    is_archived: bool,
    #[serde(skip_serializing_if = "is_false")]
    is_pinned: bool,
    #[serde(skip_serializing_if = "is_false")]
    is_forum: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    unread_topic_count: Option<u32>,
    #[serde(skip_serializing_if = "is_false")]
    is_bot: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<WarningJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_message: Option<LastMessageJson>,
}

/// A chat inside the answer about something else: enough to tell which chat.
#[derive(Debug, Serialize)]
pub struct ChatRefJson {
    id: i64,
    title: String,
    r#type: ChatTypeJson,
}

impl From<FoundChat> for ChatRefJson {
    fn from(chat: FoundChat) -> Self {
        Self {
            id: chat.chat_id,
            title: chat.title,
            r#type: chat.chat_type.into(),
        }
    }
}

fn is_false(value: &bool) -> bool {
    !value
}

impl ChatJson {
    /// `username` comes without the leading `@`.
    pub fn from_summary(chat: ChatSummary, username: Option<String>) -> Self {
        let last_message = chat.last_message_id.map(|id| LastMessageJson {
            id,
            date: chat
                .last_message_unix_ms
                .and_then(LocalTime::from_unix_millis)
                .map(LocalTime::rfc3339_utc),
            sender_name: chat.last_message_sender,
            text: chat.last_message_preview,
        });

        Self {
            id: chat.chat_id,
            title: chat.title,
            r#type: chat.chat_type.into(),
            username,
            unread_count: Some(chat.unread_count),
            is_archived: chat.is_archived,
            is_pinned: chat.is_pinned,
            is_forum: chat.is_forum,
            unread_topic_count: chat.unread_topic_count,
            is_bot: chat.is_bot,
            warning: chat.warning_mark.map(Into::into),
            last_message,
        }
    }

    /// A chat known only by what a lookup tells: it may be in no chat list.
    pub fn from_found(chat: FoundChat) -> Self {
        Self {
            id: chat.chat_id,
            title: chat.title,
            r#type: chat.chat_type.into(),
            username: chat.username,
            unread_count: None,
            is_archived: false,
            is_pinned: false,
            is_forum: chat.is_forum,
            unread_topic_count: None,
            is_bot: false,
            warning: None,
            last_message: None,
        }
    }

    pub fn has_unread(&self) -> bool {
        self.unread_count.is_some_and(|count| count > 0)
            || self.unread_topic_count.is_some_and(|count| count > 0)
    }

    /// Whether the title or the username contains `needle`, which the caller
    /// has already lowercased.
    pub fn matches(&self, needle: &str) -> bool {
        let contains = |text: &str| text.to_lowercase().contains(needle);
        contains(&self.title) || self.username.as_deref().is_some_and(contains)
    }
}
