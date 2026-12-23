use serde::Serialize;

use crate::{
    domain::{
        global_search_state::FoundMessage,
        message::{Message, MessageLocation},
    },
    usecases::{
        global_search::GlobalSearchSource,
        load_messages::{HistoryPart, MessagesSource, MessagesSourceError},
        locate_message::{LocateMessageError, MessageLocator},
    },
};

use super::{
    chat::ChatRefJson,
    message::{MessageContext, MessageJson},
    AccountSource, AgentError, ChatAddress, ChatDirectory,
};

pub const DEFAULT_HISTORY_LIMIT: u32 = 20;
pub const MAX_HISTORY_LIMIT: u32 = 200;

/// Where in the history of a chat a page lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryFrom {
    Newest,
    /// The messages right before this one.
    Before(i64),
    /// The messages right after this one.
    After(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryQuery {
    pub chat: ChatAddress,
    pub limit: u32,
    pub from: HistoryFrom,
    pub full_text: bool,
}

#[derive(Debug, Serialize)]
pub struct HistoryAnswer {
    chat: ChatRefJson,
    messages: Vec<MessageJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
}

pub fn history<S>(source: &S, query: &HistoryQuery) -> Result<HistoryAnswer, AgentError>
where
    S: MessagesSource + MessageLocator + GlobalSearchSource + AccountSource + ChatDirectory,
{
    let chat = query.chat.resolve(source)?;
    let chat_id = chat.chat_id;
    let limit = query.limit as usize;

    let (mut messages, has_older) = match query.from {
        HistoryFrom::Newest => older_page(source, chat_id, limit, HistoryPart::Latest)?,
        HistoryFrom::Before(message_id) => {
            locate(source, chat_id, message_id)?;
            older_page(source, chat_id, limit, HistoryPart::OlderThan(message_id))?
        }
        HistoryFrom::After(message_id) => {
            locate(source, chat_id, message_id)?;
            // The message the page starts after is itself older than the page.
            (newer_page(source, chat_id, limit, message_id)?, true)
        }
    };
    messages.truncate(limit);

    let next = messages.first().filter(|_| has_older).map(|oldest| {
        let full_text = if query.full_text { " --full-text" } else { "" };
        format!(
            "rtg agent history {chat_id} --limit {limit} --before {}{full_text}",
            oldest.id
        )
    });
    let messages = messages
        .into_iter()
        .map(|message| {
            let topic_id = chat
                .is_forum
                .then(|| topic_of(source, chat_id, message.id))
                .flatten();
            let context = MessageContext {
                chat_id,
                topic_id,
                full_text: query.full_text,
            };
            MessageJson::new(source, message, context)
        })
        .collect();

    Ok(HistoryAnswer {
        chat: ChatRefJson::from(chat),
        messages,
        next,
    })
}

/// A page that ends at the newest message or right before a message, oldest
/// first, and whether the chat has messages older than the page. One message
/// more than the page is asked for to learn that.
fn older_page(
    source: &impl MessagesSource,
    chat_id: i64,
    limit: usize,
    part: HistoryPart,
) -> Result<(Vec<Message>, bool), AgentError> {
    let mut messages = list(source, chat_id, limit + 1, part)?;
    let has_older = messages.len() > limit;
    if has_older {
        messages.remove(0);
    }
    Ok((messages, has_older))
}

/// The messages right after a message, oldest first, at least `limit` of them
/// unless the chat ends. The source gives fewer newer messages per call than
/// a page may hold, and one fewer than asked for, so it is asked for one more
/// than is missing until the page is full or the chat ends.
fn newer_page(
    source: &impl MessagesSource,
    chat_id: i64,
    limit: usize,
    mut after: i64,
) -> Result<Vec<Message>, AgentError> {
    let mut page = Vec::new();
    while page.len() < limit {
        let part = HistoryPart::NewerThan(after);
        let chunk = list(source, chat_id, limit - page.len() + 1, part)?;
        let Some(newest) = chunk.last() else { break };
        after = newest.id;
        page.extend(chunk);
    }
    Ok(page)
}

pub(super) fn list(
    source: &impl MessagesSource,
    chat_id: i64,
    limit: usize,
    part: HistoryPart,
) -> Result<Vec<Message>, AgentError> {
    source
        .list_messages(chat_id, None, limit, part)
        .map_err(|error| match error {
            MessagesSourceError::Unauthorized => AgentError::not_logged_in(),
            MessagesSourceError::ChatNotFound => {
                AgentError::chat_not_found(&ChatAddress::Id(chat_id))
            }
            MessagesSourceError::Unavailable => {
                AgentError::internal("Telegram did not return the messages.")
            }
        })
}

pub(super) fn locate(
    source: &impl MessageLocator,
    chat_id: i64,
    message_id: i64,
) -> Result<FoundMessage, AgentError> {
    let location = MessageLocation {
        chat_id,
        message_id,
    };
    source
        .locate_message(location)
        .map_err(|error| match error {
            LocateMessageError::NotFound => AgentError::message_not_found(message_id),
            LocateMessageError::Unavailable => {
                AgentError::internal("Telegram did not return the message.")
            }
        })
}

fn topic_of(source: &impl MessageLocator, chat_id: i64, message_id: i64) -> Option<i32> {
    let location = MessageLocation {
        chat_id,
        message_id,
    };
    source.locate_message(location).ok()?.topic_id
}
