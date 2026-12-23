use std::str::FromStr;

use crate::{domain::global_search_state::FoundChat, usecases::global_search::GlobalSearchSource};

use super::{AccountSource, AgentError, ChatDirectory};

/// How an agent names a chat. A title is never accepted: titles change, and
/// two chats can share one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatAddress {
    Id(i64),
    /// Without the leading `@`.
    Username(String),
    /// Saved Messages.
    Me,
}

impl FromStr for ChatAddress {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text == "me" {
            return Ok(Self::Me);
        }
        if let Some(username) = text.strip_prefix('@').filter(|name| !name.is_empty()) {
            return Ok(Self::Username(username.to_owned()));
        }
        text.parse().map(Self::Id).map_err(|_| {
            "a chat is named by its ID, `@username` or `me`; find the ID of a chat by its title with `rtg agent chats --query`".to_owned()
        })
    }
}

impl std::fmt::Display for ChatAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Id(id) => write!(f, "{id}"),
            Self::Username(username) => write!(f, "@{username}"),
            Self::Me => f.write_str("me"),
        }
    }
}

impl ChatAddress {
    pub(super) fn resolve<S>(&self, source: &S) -> Result<FoundChat, AgentError>
    where
        S: ChatDirectory + GlobalSearchSource + AccountSource,
    {
        let found = match self {
            Self::Id(chat_id) => source.chat(*chat_id),
            Self::Username(username) => source.look_up_username(username).map_err(|_| {
                AgentError::internal("Telegram did not answer the username lookup.")
            })?,
            Self::Me => {
                let account = source.account().map_err(|_| {
                    AgentError::internal("Telegram did not tell which account is signed in.")
                })?;
                source.chat(account.id)
            }
        };

        found.ok_or_else(|| AgentError::chat_not_found(self))
    }
}
