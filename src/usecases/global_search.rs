use crate::domain::global_search_state::{ChatScope, FoundChat, FoundMessagesPage, SearchedChat};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlobalSearchError {
    Unavailable,
}

/// Looks through the account and Telegram itself for global search, and
/// through one chat for in-chat search.
pub trait GlobalSearchSource {
    /// Finds the chats of `scope` that match `query`.
    fn search_chats(
        &self,
        query: &str,
        scope: ChatScope,
    ) -> Result<Vec<FoundChat>, GlobalSearchError>;

    /// Finds a page of messages that match `query` in every chat, newest
    /// first.
    /// `offset` is empty for the first page, or the `next_offset` of the
    /// page before.
    fn search_messages(
        &self,
        query: &str,
        offset: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError>;

    /// Finds a page of messages that match `query` in `chat`, newest first.
    /// `offset` is as in [`Self::search_messages`].
    fn search_chat_messages(
        &self,
        chat: SearchedChat,
        query: &str,
        offset: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError>;

    /// Reads the username, without the leading `@`, out of a link to a
    /// public chat; `None` for any other link and for text that is no link.
    /// Needs no server.
    fn public_chat_username(&self, link: &str) -> Option<String>;

    /// Finds the chat that holds exactly `username`; `Ok(None)` when nobody
    /// holds it.
    fn look_up_username(&self, username: &str) -> Result<Option<FoundChat>, GlobalSearchError>;
}

/// The username a query of global search asks for, without the leading `@`:
/// the query is `@name` or a link to a public chat. Any other query asks
/// for none.
pub fn queried_username(source: &impl GlobalSearchSource, query: &str) -> Option<String> {
    match query.strip_prefix('@') {
        Some(username) => Some(username.to_owned()).filter(|username| !username.is_empty()),
        None => source.public_chat_username(query),
    }
}
