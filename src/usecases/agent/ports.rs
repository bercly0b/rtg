//! What agent commands need from Telegram beyond the ports the TUI already
//! has.

use std::{collections::HashMap, time::Duration};

use crate::domain::{
    chat::ChatSummary,
    chat_folder::{ChatFolders, ChatListKind},
    global_search_state::FoundChat,
    message::MessageSender,
};

/// The account RTG is signed in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub name: String,
    /// Without the leading `@`.
    pub username: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountUnavailable;

pub trait AccountSource {
    fn account(&self) -> Result<Account, AccountUnavailable>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncError {
    /// There is no network.
    Network,
    /// Telegram is reachable, but catching up took longer than the wait.
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthorizationUnknown;

/// The Telegram session of one agent command.
pub trait AgentSession {
    /// Whether a signed-in session is stored; never starts a sign-in. An
    /// error when Telegram did not tell.
    fn is_authorized(&mut self) -> Result<bool, AuthorizationUnknown>;

    /// Blocks until the session has caught up with the server.
    fn wait_until_synced(&self, timeout: Duration) -> Result<(), SyncError>;
}

/// The chat folders and the unread chat counts, as Telegram has pushed them
/// since the session started.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatLists {
    pub folders: ChatFolders,
    /// A chat list is missing while Telegram has not reported its count.
    pub unread_chat_counts: HashMap<ChatListKind, u32>,
}

pub trait ChatListsSource {
    fn chat_lists(&self) -> ChatLists;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatSearchUnavailable;

pub trait ChatDirectory {
    /// Finds, in every chat list and outside them, the chats the account
    /// knows whose title or username matches `query`, and its contacts whose
    /// name does. A contact the account has never written to comes as an
    /// empty chat.
    fn find_chats(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ChatSummary>, ChatSearchUnavailable>;

    /// What identifies the chat; `None` when Telegram does not know it.
    fn chat(&self, chat_id: i64) -> Option<FoundChat>;

    /// The username of who sent a message, without the leading `@`.
    fn sender_username(&self, sender: MessageSender) -> Option<String>;
}
