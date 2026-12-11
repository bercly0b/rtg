use crate::domain::global_search_state::{FoundMessagesPage, SearchedChat};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinnedMessagesError {
    Unavailable,
}

/// Reads the pinned messages of a chat, or of one forum topic of it.
pub trait PinnedMessagesSource {
    /// How many pinned messages `chat` has.
    fn pinned_message_count(&self, chat: SearchedChat) -> Result<u32, PinnedMessagesError>;

    /// A page of the pinned messages of `chat`, newest first. `offset` is
    /// empty for the first page, or the `next_offset` of the page before.
    fn pinned_messages(
        &self,
        chat: SearchedChat,
        offset: &str,
    ) -> Result<FoundMessagesPage, PinnedMessagesError>;
}
