//! One Telegram for the tests of `unread`, `search`, `send` and `mark-read`.

use std::{collections::HashMap, sync::Mutex, time::Duration};

use crate::{
    domain::{
        chat::{ChatSummary, ChatType, OutgoingReadStatus},
        chat_folder::ChatListKind,
        forum_topic::ForumTopicSummary,
        global_search_state::{
            ChatScope, FoundChat, FoundMessage, FoundMessagesPage, SearchedChat,
        },
        message::{Message, MessageLocation, MessageMedia, MessageSender, MessageStatus},
    },
    usecases::{
        agent::{
            Account, AccountSource, AccountUnavailable, AgentError, ChatDirectory, ChatLists,
            ChatListsSource, ChatSearchUnavailable, Delivery, DeliveryError, MessageDelivery,
            MessageHits, MessageSearch, MessageSearchUnavailable, OutgoingText,
        },
        chat_lifecycle::{ChatLifecycle, ChatLifecycleError, ChatReadMarker},
        global_search::{GlobalSearchError, GlobalSearchSource},
        list_chats::{ListChatsSource, ListChatsSourceError},
        list_forum_topics::{ForumTopicsSource, ListForumTopicsSourceError},
        load_messages::{HistoryPart, MessagesSource, MessagesSourceError},
        locate_message::{LocateMessageError, MessageLocator},
    },
};

pub const VASYA: i64 = 987654321;
pub const NEWS: i64 = -1009876543210;
pub const FORUM: i64 = -1001234567890;
pub const IVAN: i64 = 123456789;

/// What a command asked of Telegram, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    ListChats(ChatListKind, usize),
    ListMessages(i64, usize),
    FindMessages {
        chat_id: Option<i64>,
        text: String,
        cursor: String,
        limit: usize,
    },
    Deliver {
        chat_id: i64,
        topic_id: Option<i32>,
        text: String,
        reply_to: Option<i64>,
    },
    Open(i64),
    MarkRead(i64, Option<i32>, Vec<i64>),
    Close(i64),
}

pub struct StubTelegram {
    /// The chats Telegram knows; they are also the chats of every chat list.
    pub chats: Vec<ChatSummary>,
    /// The messages of each chat, oldest first.
    pub messages: HashMap<i64, Vec<Message>>,
    /// The topics of each forum; a forum without an entry fails to list them.
    pub topics: HashMap<i64, Vec<ForumTopicSummary>>,
    /// The forum topic of a message, by the message ID.
    pub message_topics: HashMap<i64, i32>,
    /// What the message search finds; `None` makes it fail.
    pub hits: Option<MessageHits>,
    pub delivery: Result<Delivery, DeliveryError>,
    pub marking_fails: bool,
    pub calls: Mutex<Vec<Call>>,
}

impl StubTelegram {
    pub fn with_chats(chats: Vec<ChatSummary>) -> Self {
        Self {
            chats,
            messages: HashMap::new(),
            topics: HashMap::new(),
            message_topics: HashMap::new(),
            hits: Some(MessageHits::default()),
            delivery: Ok(Delivery::Confirmed {
                message_id: 700,
                timestamp_ms: 1_797_926_400_000,
            }),
            marking_fails: false,
            calls: Mutex::new(Vec::new()),
        }
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().expect("calls").clone()
    }

    fn record(&self, call: Call) {
        self.calls.lock().expect("calls").push(call);
    }
}

impl ListChatsSource for StubTelegram {
    fn list_chats(
        &self,
        list: ChatListKind,
        limit: usize,
        _force: bool,
    ) -> Result<(Vec<ChatSummary>, bool), ListChatsSourceError> {
        self.record(Call::ListChats(list, limit));
        Ok((self.chats.iter().take(limit).cloned().collect(), true))
    }
}

impl ChatListsSource for StubTelegram {
    fn chat_lists(&self) -> ChatLists {
        ChatLists::default()
    }
}

impl ChatDirectory for StubTelegram {
    fn find_chats(&self, _: &str, _: usize) -> Result<Vec<ChatSummary>, ChatSearchUnavailable> {
        unreachable!("the command does not search chats")
    }

    fn chat(&self, chat_id: i64) -> Option<FoundChat> {
        self.chat_summary(chat_id).map(|chat| found_chat(&chat))
    }

    fn chat_summary(&self, chat_id: i64) -> Option<ChatSummary> {
        self.chats
            .iter()
            .find(|chat| chat.chat_id == chat_id)
            .cloned()
    }

    fn sender_username(&self, _: MessageSender) -> Option<String> {
        None
    }
}

impl MessagesSource for StubTelegram {
    fn list_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        limit: usize,
        part: HistoryPart,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        assert_eq!((topic_id, part), (None, HistoryPart::Latest));
        self.record(Call::ListMessages(chat_id, limit));
        let messages = self.messages.get(&chat_id).cloned().unwrap_or_default();
        Ok(messages[messages.len().saturating_sub(limit)..].to_vec())
    }
}

impl ForumTopicsSource for StubTelegram {
    fn list_forum_topics(
        &self,
        chat_id: i64,
        _limit: usize,
    ) -> Result<Vec<ForumTopicSummary>, ListForumTopicsSourceError> {
        self.topics
            .get(&chat_id)
            .cloned()
            .ok_or(ListForumTopicsSourceError::Unavailable)
    }
}

impl MessageSearch for StubTelegram {
    fn find_messages(
        &self,
        chat_id: Option<i64>,
        text: &str,
        cursor: &str,
        limit: usize,
    ) -> Result<MessageHits, MessageSearchUnavailable> {
        self.record(Call::FindMessages {
            chat_id,
            text: text.to_owned(),
            cursor: cursor.to_owned(),
            limit,
        });
        self.hits.clone().ok_or(MessageSearchUnavailable)
    }
}

impl MessageLocator for StubTelegram {
    fn locate_message(
        &self,
        location: MessageLocation,
    ) -> Result<FoundMessage, LocateMessageError> {
        let message = self
            .messages
            .get(&location.chat_id)
            .and_then(|messages| messages.iter().find(|m| m.id == location.message_id))
            .ok_or(LocateMessageError::NotFound)?;

        Ok(FoundMessage {
            chat: self.chat(location.chat_id).expect("a known chat"),
            message_id: message.id,
            topic_id: self.message_topics.get(&message.id).copied(),
            sender_name: message.sender_name.clone(),
            timestamp_ms: message.timestamp_ms,
            preview: String::new(),
        })
    }
}

impl MessageDelivery for StubTelegram {
    fn deliver(&self, message: OutgoingText<'_>, _: Duration) -> Result<Delivery, DeliveryError> {
        self.record(Call::Deliver {
            chat_id: message.chat_id,
            topic_id: message.topic_id,
            text: message.text.to_owned(),
            reply_to: message.reply_to_message_id,
        });
        self.delivery.clone()
    }
}

impl ChatLifecycle for StubTelegram {
    fn open_chat(&self, chat_id: i64) -> Result<(), ChatLifecycleError> {
        self.record(Call::Open(chat_id));
        Ok(())
    }

    fn close_chat(&self, chat_id: i64) -> Result<(), ChatLifecycleError> {
        self.record(Call::Close(chat_id));
        Ok(())
    }
}

impl ChatReadMarker for StubTelegram {
    fn mark_messages_read(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        message_ids: Vec<i64>,
    ) -> Result<(), ChatLifecycleError> {
        self.record(Call::MarkRead(chat_id, topic_id, message_ids));
        if self.marking_fails {
            return Err(ChatLifecycleError::Unavailable);
        }
        Ok(())
    }
}

impl GlobalSearchSource for StubTelegram {
    fn search_chats(&self, _: &str, _: ChatScope) -> Result<Vec<FoundChat>, GlobalSearchError> {
        unreachable!("the command does not search chats")
    }

    fn search_messages(&self, _: &str, _: &str) -> Result<FoundMessagesPage, GlobalSearchError> {
        unreachable!("the command searches messages through its own port")
    }

    fn search_chat_messages(
        &self,
        _: SearchedChat,
        _: &str,
        _: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        unreachable!("the command searches messages through its own port")
    }

    fn public_chat_username(&self, _: &str) -> Option<String> {
        unreachable!("the command does not read links")
    }

    fn look_up_username(&self, username: &str) -> Result<Option<FoundChat>, GlobalSearchError> {
        Ok(self
            .chats
            .iter()
            .map(found_chat)
            .find(|chat| chat.username.as_deref() == Some(username)))
    }
}

impl AccountSource for StubTelegram {
    fn account(&self) -> Result<Account, AccountUnavailable> {
        Ok(Account {
            id: IVAN,
            name: "Ivan Petrov".to_owned(),
            username: None,
        })
    }
}

/// Only Vasya has a username.
pub fn found_chat(chat: &ChatSummary) -> FoundChat {
    FoundChat {
        chat_id: chat.chat_id,
        title: chat.title.clone(),
        username: (chat.chat_id == VASYA).then(|| "vasya".to_owned()),
        chat_type: chat.chat_type,
        is_forum: chat.is_forum,
    }
}

pub fn chat(chat_id: i64, title: &str, chat_type: ChatType, unread_count: u32) -> ChatSummary {
    ChatSummary {
        chat_id,
        title: title.to_owned(),
        unread_count,
        last_message_preview: None,
        last_message_unix_ms: None,
        is_pinned: false,
        is_archived: false,
        chat_type,
        last_message_sender: None,
        is_online: None,
        is_bot: false,
        outgoing_status: OutgoingReadStatus::default(),
        last_message_id: None,
        unread_reaction_count: 0,
        is_forum: false,
        unread_topic_count: None,
        warning_mark: None,
    }
}

pub fn vasya(unread_count: u32) -> ChatSummary {
    chat(VASYA, "Vasya", ChatType::Private, unread_count)
}

pub fn forum(unread_count: u32) -> ChatSummary {
    ChatSummary {
        is_forum: true,
        ..chat(FORUM, "Rust RU", ChatType::Group, unread_count)
    }
}

pub fn topic(topic_id: i32, unread_count: u32, last_message_id: Option<i64>) -> ForumTopicSummary {
    ForumTopicSummary {
        chat_id: FORUM,
        topic_id,
        name: format!("Topic {topic_id}"),
        is_general: false,
        is_closed: false,
        is_hidden: false,
        is_pinned: false,
        unread_count,
        last_message_preview: None,
        last_message_unix_ms: None,
        last_message_id,
        order: 0,
    }
}

/// A message Vasya sent at 2026-12-22T08:00:00Z plus `id` seconds.
pub fn message(id: i64, text: &str) -> Message {
    Message {
        buttons: Vec::new(),
        id,
        sender: Some(MessageSender::User(VASYA)),
        sender_name: "Vasya".to_owned(),
        text: text.to_owned(),
        timestamp_ms: 1_797_926_400_000 + id * 1000,
        is_outgoing: false,
        media: MessageMedia::None,
        status: MessageStatus::Delivered,
        file_info: None,
        call_info: None,
        reply_to: None,
        forward_info: None,
        reaction_count: 0,
        links: Vec::new(),
        is_edited: false,
        is_service: false,
    }
}

pub fn json(answer: Result<impl serde::Serialize, AgentError>) -> String {
    serde_json::to_string(&answer.expect("the command should answer")).expect("answer as JSON")
}

pub const VASYA_SENDER: &str = r#""sender":{"id":987654321,"name":"Vasya"}"#;
