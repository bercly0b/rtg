use serde::Serialize;

use crate::{
    domain::{chat::ChatSummary, message::Message},
    usecases::{
        list_chats::ListChatsSource,
        list_forum_topics::{ForumTopicsSource, DEFAULT_FORUM_TOPIC_PAGE_SIZE},
        load_messages::{HistoryPart, MessagesSource},
    },
};

use super::{
    chat::ChatJson,
    chats::list_chats,
    history,
    message::{MessageContext, MessageJson},
    AgentError, ChatDirectory, ChatListChoice, ChatListsSource, MAX_CHATS_LIMIT,
};

pub const DEFAULT_UNREAD_CHATS: u32 = 20;
pub const MAX_UNREAD_CHATS: u32 = 100;
pub const DEFAULT_UNREAD_PER_CHAT: u32 = 10;
pub const MAX_UNREAD_PER_CHAT: u32 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadQuery {
    pub list: ChatListChoice,
    pub chats: u32,
    pub per_chat: u32,
}

#[derive(Debug, Serialize)]
struct UnreadChatJson {
    chat: ChatJson,
    #[serde(skip_serializing_if = "Option::is_none")]
    messages: Option<Vec<MessageJson>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    more_unread: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct UnreadAnswer {
    chats: Vec<UnreadChatJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    more_chats: Option<usize>,
}

pub fn unread<S>(source: &S, query: &UnreadQuery) -> Result<UnreadAnswer, AgentError>
where
    S: ListChatsSource + ChatListsSource + ChatDirectory + MessagesSource + ForumTopicsSource,
{
    let list = query.list.resolve(&source.chat_lists())?;
    let unread_chats = list_chats(source, list, MAX_CHATS_LIMIT as usize)?
        .into_iter()
        .filter(|chat| chat.unread_count > 0 || chat.unread_topic_count.is_some_and(|n| n > 0));

    let mut chats = Vec::new();
    let mut left_out = 0;
    for chat in unread_chats {
        if chats.len() == query.chats as usize {
            left_out += 1;
        } else if let Some(entry) = digest_entry(source, chat, query.per_chat as usize)? {
            chats.push(entry);
        }
    }

    Ok(UnreadAnswer {
        chats,
        more_chats: Some(left_out).filter(|&n| n > 0),
    })
}

/// `None` for a forum whose topics are all read: its own unread count is not
/// to be trusted.
fn digest_entry<S>(
    source: &S,
    mut chat: ChatSummary,
    per_chat: usize,
) -> Result<Option<UnreadChatJson>, AgentError>
where
    S: ChatDirectory + MessagesSource + ForumTopicsSource,
{
    let chat_id = chat.chat_id;
    let username = source.chat(chat_id).and_then(|found| found.username);

    if chat.is_forum {
        if let Ok(topics) = source.list_forum_topics(chat_id, DEFAULT_FORUM_TOPIC_PAGE_SIZE) {
            let unread_topics = topics.iter().filter(|topic| topic.unread_count > 0).count();
            if unread_topics == 0 {
                return Ok(None);
            }
            chat.unread_topic_count = u32::try_from(unread_topics).ok();
        }
        return Ok(Some(UnreadChatJson {
            chat: ChatJson::from_summary(chat, username),
            messages: None,
            more_unread: None,
            next: Some(format!("rtg agent history {chat_id}")),
        }));
    }

    let messages = newest_unread(source, chat_id, chat.unread_count, per_chat)?;
    let more_unread =
        Some((chat.unread_count as usize).saturating_sub(messages.len())).filter(|&n| n > 0);
    let next = messages
        .first()
        .filter(|_| more_unread.is_some())
        .map(|oldest| format!("rtg agent history {chat_id} --before {}", oldest.id));
    let messages = messages
        .into_iter()
        .map(|message| unread_message_json(source, chat_id, message))
        .collect();

    Ok(Some(UnreadChatJson {
        chat: ChatJson::from_summary(chat, username),
        messages: Some(messages),
        more_unread,
        next,
    }))
}

/// The incoming ones among the newest `unread_count` messages of a chat, at
/// most `limit` of them looked at, oldest first. Telegram counts only
/// incoming messages as unread, and they are the newest of the chat unless
/// the user has answered from elsewhere without reading.
pub(super) fn newest_unread(
    source: &impl MessagesSource,
    chat_id: i64,
    unread_count: u32,
    limit: usize,
) -> Result<Vec<Message>, AgentError> {
    let looked_at = (unread_count as usize).min(limit);
    let mut messages = history::list(source, chat_id, looked_at, HistoryPart::Latest)?;
    messages.retain(|message| !message.is_outgoing);
    Ok(messages)
}

pub(super) fn unread_message_json(
    directory: &impl ChatDirectory,
    chat_id: i64,
    message: Message,
) -> MessageJson {
    let context = MessageContext {
        chat_id,
        topic_id: None,
        full_text: false,
    };
    MessageJson::new(directory, message, context)
}
