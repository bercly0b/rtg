use serde::Serialize;

use crate::{
    domain::{chat::ChatSummary, chat_folder::ChatListKind},
    usecases::{
        global_search::GlobalSearchSource,
        list_chats::{ListChatsSource, ListChatsSourceError},
    },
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

    let limit = query.limit as usize;
    // A filter looks through as much as the largest limit reads, so that it
    // finds a chat that is not near the top.
    let read = if query.unread || query.query.is_some() {
        MAX_CHATS_LIMIT as usize
    } else {
        limit
    };

    let (summaries, kept): (Vec<ChatSummary>, Option<String>) = match &query.query {
        Some(text) if query.list == ChatListChoice::Main => {
            let found = source
                .find_chats(text, read + 1)
                .map_err(|_| AgentError::internal("Telegram did not answer the chat search."))?;
            (found, None)
        }
        text => {
            let list = query.list.resolve(&source.chat_lists())?;
            let listed = list_chats(source, list, read + 1)?;
            (listed, text.as_deref().map(str::to_lowercase))
        }
    };
    let there_are_more = summaries.len() > read;

    let mut chats: Vec<ChatJson> = summaries
        .into_iter()
        .take(read)
        .map(|summary| {
            let username = source.chat(summary.chat_id).and_then(|chat| chat.username);
            ChatJson::from_summary(summary, username)
        })
        .filter(|chat| !query.unread || chat.has_unread())
        .filter(|chat| kept.as_deref().is_none_or(|needle| chat.matches(needle)))
        .collect();
    let more = there_are_more || chats.len() > limit;
    chats.truncate(limit);

    Ok(ChatsAnswer { chats, more })
}

/// The first `limit` chats of a chat list, in its own order.
pub(super) fn list_chats(
    source: &impl ListChatsSource,
    list: ChatListKind,
    limit: usize,
) -> Result<Vec<ChatSummary>, AgentError> {
    source
        .list_chats(list, limit, false)
        .map(|(chats, _)| chats)
        .map_err(|error| match error {
            ListChatsSourceError::Unauthorized => AgentError::not_logged_in(),
            _ => AgentError::internal("Telegram did not return the chat list."),
        })
}
