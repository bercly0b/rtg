use serde::Serialize;

use crate::usecases::{
    global_search::GlobalSearchSource,
    list_chats::{ListChatsSource, ListChatsSourceError},
};

use super::{chat::ChatJson, AgentError, ChatDirectory, ChatListChoice, ChatListsSource};

pub const DEFAULT_CHATS_LIMIT: u32 = 50;
pub const MAX_CHATS_LIMIT: u32 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatsQuery {
    pub list: ChatListChoice,
    pub unread: bool,
    pub query: Option<String>,
    pub limit: u32,
}

/// The answer of `rtg agent chats`.
#[derive(Debug, Serialize)]
pub struct ChatsAnswer {
    chats: Vec<ChatJson>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    more: bool,
}

pub fn chats<S>(source: &S, query: &ChatsQuery) -> Result<ChatsAnswer, AgentError>
where
    S: ListChatsSource + GlobalSearchSource + ChatListsSource + ChatDirectory,
{
    let username = query
        .query
        .as_deref()
        .and_then(|text| text.strip_prefix('@'))
        .filter(|username| !username.is_empty());
    if let Some(username) = username {
        let found = source
            .look_up_username(username)
            .map_err(|_| AgentError::internal("Telegram did not answer the username lookup."))?;
        return Ok(ChatsAnswer {
            chats: found.map(ChatJson::from_found).into_iter().collect(),
            more: false,
        });
    }

    let list = query.list.resolve(&source.chat_lists())?;
    let limit = query.limit as usize;
    let needle = query.query.as_deref().map(str::to_lowercase);
    // A filter looks through as much of the list as the largest limit reads,
    // so that it finds a chat that is not near the top.
    let read = if query.unread || needle.is_some() {
        MAX_CHATS_LIMIT as usize
    } else {
        limit
    };

    let (summaries, _) = source
        .list_chats(list, read + 1, false)
        .map_err(|error| match error {
            ListChatsSourceError::Unauthorized => AgentError::not_logged_in(),
            _ => AgentError::internal("Telegram did not return the chat list."),
        })?;
    let list_is_longer = summaries.len() > read;

    let mut chats: Vec<ChatJson> = summaries
        .into_iter()
        .take(read)
        .map(|summary| {
            let username = source.chat(summary.chat_id).and_then(|chat| chat.username);
            ChatJson::from_summary(summary, username)
        })
        .filter(|chat| !query.unread || chat.has_unread())
        .filter(|chat| needle.as_deref().is_none_or(|needle| chat.matches(needle)))
        .collect();
    let more = list_is_longer || chats.len() > limit;
    chats.truncate(limit);

    Ok(ChatsAnswer { chats, more })
}
