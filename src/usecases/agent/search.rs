use serde::Serialize;

use crate::usecases::global_search::GlobalSearchSource;

use super::{
    chat::ChatRefJson,
    message::{MessageContext, MessageJson},
    AccountSource, AgentError, ChatAddress, ChatDirectory, MessageSearch,
};

pub const DEFAULT_SEARCH_LIMIT: u32 = 20;
pub const MAX_SEARCH_LIMIT: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    /// Every chat is searched when there is none.
    pub chat: Option<ChatAddress>,
    pub limit: u32,
    pub cursor: Option<String>,
    pub full_text: bool,
}

#[derive(Debug, Serialize)]
struct FoundMessageJson {
    chat: ChatRefJson,
    #[serde(flatten)]
    message: MessageJson,
}

#[derive(Debug, Serialize)]
pub struct SearchAnswer {
    messages: Vec<FoundMessageJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
}

pub fn search<S>(source: &S, query: &SearchQuery) -> Result<SearchAnswer, AgentError>
where
    S: MessageSearch + GlobalSearchSource + AccountSource + ChatDirectory,
{
    let chat_id = match &query.chat {
        Some(chat) => Some(chat.resolve(source)?.chat_id),
        None => None,
    };
    let cursor = query.cursor.as_deref().unwrap_or_default();
    // The cursor of a search in one chat is the ID of a message.
    if chat_id.is_some() && !cursor.is_empty() && cursor.parse::<i64>().is_err() {
        return Err(AgentError::usage(
            "the cursor is not one a search in this chat returned",
        ));
    }
    let found = source
        .find_messages(chat_id, &query.text, cursor, query.limit as usize)
        .map_err(|_| AgentError::internal("Telegram did not answer the message search."))?;

    let next = found.next_cursor.map(|cursor| {
        let chat = chat_id.map_or_else(String::new, |id| format!(" --chat {id}"));
        let full_text = if query.full_text { " --full-text" } else { "" };
        // The text comes last, after `--`: it may look like a flag.
        format!(
            "rtg agent search{chat} --limit {} --cursor {}{full_text} -- {}",
            query.limit,
            shell_quoted(&cursor),
            shell_quoted(&query.text)
        )
    });
    let messages = found
        .hits
        .into_iter()
        .map(|hit| {
            let context = MessageContext {
                chat_id: hit.chat.chat_id,
                topic_id: hit.topic_id,
                full_text: query.full_text,
            };
            FoundMessageJson {
                message: MessageJson::new(source, hit.message, context),
                chat: ChatRefJson::from(hit.chat),
            }
        })
        .collect();

    Ok(SearchAnswer { messages, next })
}

/// `text` as one word of a POSIX shell command, in double quotes.
fn shell_quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        if matches!(character, '"' | '\\' | '$' | '`') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}
