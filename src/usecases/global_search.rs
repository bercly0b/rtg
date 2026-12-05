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
}
