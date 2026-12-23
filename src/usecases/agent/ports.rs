//! What agent commands need from Telegram beyond the ports the TUI already
//! has.

use std::{collections::HashMap, time::Duration};

use crate::domain::{
    chat::ChatSummary,
    chat_folder::{ChatFolders, ChatListKind},
    global_search_state::FoundChat,
    message::{Message, MessageSender},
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

    /// The chat as a chat list shows it, whether or not it is in one; `None`
    /// when Telegram does not know it.
    fn chat_summary(&self, chat_id: i64) -> Option<ChatSummary>;

    /// The username of who sent a message, without the leading `@`.
    fn sender_username(&self, sender: MessageSender) -> Option<String>;
}

/// A message a search found, with the chat it lies in.
#[derive(Debug, Clone)]
pub struct MessageHit {
    pub chat: FoundChat,
    /// The forum topic the message lies in.
    pub topic_id: Option<i32>,
    pub message: Message,
}

#[derive(Debug, Clone, Default)]
pub struct MessageHits {
    /// Newest first.
    pub hits: Vec<MessageHit>,
    /// What asks for the next page; `None` on the last one.
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageSearchUnavailable;

/// The message searches of the TUI give pages of a fixed size and a one-line
/// preview of each message; an agent names the size and reads whole messages.
pub trait MessageSearch {
    /// A page of at most `limit` messages that match `text`: of the chat, or
    /// of every chat when there is none. `cursor` is empty for the first
    /// page, or the `next_cursor` of the page before.
    fn find_messages(
        &self,
        chat_id: Option<i64>,
        text: &str,
        cursor: &str,
        limit: usize,
    ) -> Result<MessageHits, MessageSearchUnavailable>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutgoingText<'a> {
    pub chat_id: i64,
    /// The forum topic the message goes to.
    pub topic_id: Option<i32>,
    pub text: &'a str,
    pub reply_to_message_id: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Confirmed {
        message_id: i64,
        timestamp_ms: i64,
    },
    /// Telegram did not confirm the message within the wait; it stays in the
    /// queue and has no ID of its own yet.
    Unconfirmed {
        timestamp_ms: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryError {
    RateLimited {
        retry_after_seconds: u64,
    },
    /// Telegram refused the message, for this reason.
    Refused(String),
    Unavailable,
}

/// `MessageSender` of the TUI hands a message over and returns; an agent
/// needs to know how the sending ended.
pub trait MessageDelivery {
    /// Sends plain text and waits up to `wait` for Telegram to confirm it.
    fn deliver(&self, message: OutgoingText<'_>, wait: Duration)
        -> Result<Delivery, DeliveryError>;
}
