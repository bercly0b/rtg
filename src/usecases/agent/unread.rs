use serde::Serialize;

use crate::{
    domain::chat::ChatSummary,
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

    let unread_count = chat.unread_count as usize;
    let messages = history::list(
        source,
        chat_id,
        unread_count.min(per_chat),
        HistoryPart::Latest,
    )?;
    let more_unread = Some(unread_count.saturating_sub(messages.len())).filter(|&n| n > 0);
    let next = messages
        .first()
        .filter(|_| more_unread.is_some())
        .map(|oldest| format!("rtg agent history {chat_id} --before {}", oldest.id));
    let messages = messages
        .into_iter()
        .map(|message| {
            let context = MessageContext {
                chat_id,
                topic_id: None,
                full_text: false,
            };
            MessageJson::new(source, message, context)
        })
        .collect();

    Ok(Some(UnreadChatJson {
        chat: ChatJson::from_summary(chat, username),
        messages: Some(messages),
        more_unread,
        next,
    }))
}
