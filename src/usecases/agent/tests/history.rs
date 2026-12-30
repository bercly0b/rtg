use std::{cell::RefCell, collections::HashMap};

use crate::{
    domain::{
        chat::{ChatSummary, ChatType},
        global_search_state::{
            ChatScope, FoundChat, FoundMessage, FoundMessagesPage, SearchedChat,
        },
        message::{
            DownloadStatus, FileInfo, ForwardInfo, Message, MessageLocation, MessageMedia,
            MessageSender, MessageStatus, ReplyInfo,
        },
    },
    usecases::{
        agent::{
            history, Account, AccountSource, AccountUnavailable, AgentError, ChatAddress,
            ChatDirectory, ChatSearchUnavailable, HistoryFrom, HistoryQuery,
        },
        global_search::{GlobalSearchError, GlobalSearchSource},
        load_messages::{HistoryPart, MessagesSource, MessagesSourceError},
        locate_message::{LocateMessageError, MessageLocator},
    },
};

const VASYA: i64 = 987654321;
const IVAN: i64 = 123456789;
const FORUM: i64 = -1001234567890;
/// TDLib looks at no more than this many messages per call for the messages
/// newer than a message, and that message is one of them.
const NEWER_MESSAGES_WINDOW: usize = 99;

struct StubTelegram {
    chats: Vec<FoundChat>,
    /// The messages of every chat, oldest first.
    messages: Vec<Message>,
    usernames: HashMap<i64, &'static str>,
    topics: HashMap<i64, i32>,
    messages_error: Option<MessagesSourceError>,
    /// The limit and the part of every `list_messages` call.
    list_calls: RefCell<Vec<(usize, HistoryPart)>>,
}

impl StubTelegram {
    fn with_messages(messages: Vec<Message>) -> Self {
        Self {
            chats: vec![
                found_chat(VASYA, "Vasya", ChatType::Private, false),
                found_chat(IVAN, "Saved Messages", ChatType::Private, false),
                found_chat(FORUM, "Rust RU", ChatType::Group, true),
            ],
            messages,
            usernames: HashMap::new(),
            topics: HashMap::new(),
            messages_error: None,
            list_calls: RefCell::new(Vec::new()),
        }
    }
}

impl MessagesSource for StubTelegram {
    fn list_messages(
        &self,
        _chat_id: i64,
        topic_id: Option<i32>,
        limit: usize,
        part: HistoryPart,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        assert_eq!(topic_id, None);
        self.list_calls.borrow_mut().push((limit, part));
        if let Some(error) = &self.messages_error {
            return Err(error.clone());
        }

        let older_than = |message_id| -> Vec<Message> {
            let older: Vec<Message> = self
                .messages
                .iter()
                .filter(|message| message.id < message_id)
                .cloned()
                .collect();
            older[older.len().saturating_sub(limit)..].to_vec()
        };
        Ok(match part {
            HistoryPart::Latest => older_than(i64::MAX),
            HistoryPart::OlderThan(message_id) => older_than(message_id),
            HistoryPart::NewerThan(message_id) => self
                .messages
                .iter()
                .filter(|message| message.id > message_id)
                .take(limit.min(NEWER_MESSAGES_WINDOW) - 1)
                .cloned()
                .collect(),
            HistoryPart::Around(_) => unreachable!("agent history reads no page around a message"),
        })
    }
}

impl MessageLocator for StubTelegram {
    fn locate_message(
        &self,
        location: MessageLocation,
    ) -> Result<FoundMessage, LocateMessageError> {
        let message = self
            .messages
            .iter()
            .find(|message| message.id == location.message_id)
            .ok_or(LocateMessageError::NotFound)?;

        Ok(FoundMessage {
            chat: self.chat(location.chat_id).expect("a known chat"),
            message_id: message.id,
            topic_id: self.topics.get(&message.id).copied(),
            sender_name: message.sender_name.clone(),
            timestamp_ms: message.timestamp_ms,
            preview: String::new(),
        })
    }
}

impl GlobalSearchSource for StubTelegram {
    fn search_chats(&self, _: &str, _: ChatScope) -> Result<Vec<FoundChat>, GlobalSearchError> {
        unreachable!("agent history does not search chats")
    }

    fn search_messages(&self, _: &str, _: &str) -> Result<FoundMessagesPage, GlobalSearchError> {
        unreachable!("agent history does not search messages")
    }

    fn search_chat_messages(
        &self,
        _: SearchedChat,
        _: &str,
        _: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        unreachable!("agent history does not search messages")
    }

    fn public_chat_username(&self, _: &str) -> Option<String> {
        unreachable!("agent history does not read links")
    }

    fn look_up_username(&self, username: &str) -> Result<Option<FoundChat>, GlobalSearchError> {
        Ok(self
            .chats
            .iter()
            .find(|chat| chat.username.as_deref() == Some(username))
            .cloned())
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

impl ChatDirectory for StubTelegram {
    fn find_chats(&self, _: &str, _: usize) -> Result<Vec<ChatSummary>, ChatSearchUnavailable> {
        unreachable!("agent history does not search chats")
    }

    fn chat(&self, chat_id: i64) -> Option<FoundChat> {
        self.chats
            .iter()
            .find(|chat| chat.chat_id == chat_id)
            .cloned()
    }

    fn chat_summary(&self, _: i64) -> Option<ChatSummary> {
        unreachable!("agent history does not summarize a chat")
    }

    fn sender_username(&self, sender: MessageSender) -> Option<String> {
        let (MessageSender::User(id) | MessageSender::Chat(id)) = sender;
        self.usernames.get(&id).map(|name| (*name).to_owned())
    }
}

fn found_chat(chat_id: i64, title: &str, chat_type: ChatType, is_forum: bool) -> FoundChat {
    FoundChat {
        chat_id,
        title: title.to_owned(),
        username: (chat_id == VASYA).then(|| "vasya".to_owned()),
        chat_type,
        is_forum,
    }
}

/// A message Vasya sent at 2026-12-22T08:00:00Z plus `id` seconds.
fn message(id: i64, text: &str) -> Message {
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

fn query(chat: ChatAddress) -> HistoryQuery {
    HistoryQuery {
        chat,
        limit: 20,
        from: HistoryFrom::Newest,
        full_text: false,
    }
}

fn vasya() -> HistoryQuery {
    query(ChatAddress::Id(VASYA))
}

fn json(answer: Result<impl serde::Serialize, AgentError>) -> String {
    serde_json::to_string(&answer.expect("the command should answer")).expect("answer as JSON")
}

const VASYA_CHAT: &str = r#""chat":{"id":987654321,"title":"Vasya","type":"private"}"#;
const VASYA_SENDER: &str = r#""sender":{"id":987654321,"name":"Vasya"}"#;

#[test]
fn history_gives_the_newest_messages_oldest_first_with_the_command_of_the_older_page() {
    let telegram = StubTelegram::with_messages(vec![
        message(10, "older"),
        Message {
            sender: Some(MessageSender::User(IVAN)),
            sender_name: "Ivan Petrov".to_owned(),
            is_outgoing: true,
            ..message(20, "let's do 7 tomorrow")
        },
        Message {
            reply_to: Some(ReplyInfo {
                sender_name: "Ivan Petrov".to_owned(),
                text: "let's do 7 tomorrow".to_owned(),
                is_outgoing: true,
                target: Some(MessageLocation {
                    chat_id: VASYA,
                    message_id: 20,
                }),
            }),
            ..message(131, "still on for tomorrow?")
        },
    ]);

    let answer = history(
        &telegram,
        &HistoryQuery {
            limit: 2,
            ..vasya()
        },
    );

    assert_eq!(
        json(answer),
        format!(
            concat!(
                r#"{{{chat},"messages":["#,
                r#"{{"id":20,"date":"2026-12-22T08:00:20Z","sender":{{"id":123456789,"name":"Ivan Petrov"}},"#,
                r#""is_outgoing":true,"text":"let's do 7 tomorrow"}},"#,
                r#"{{"id":131,"date":"2026-12-22T08:02:11Z",{sender},"#,
                r#""text":"still on for tomorrow?","reply_to_message_id":20}}"#,
                r#"],"next":"rtg agent history 987654321 --limit 2 --before 20"}}"#
            ),
            chat = VASYA_CHAT,
            sender = VASYA_SENDER
        )
    );
    assert_eq!(
        *telegram.list_calls.borrow(),
        vec![(3, HistoryPart::Latest)]
    );
}

#[test]
fn history_has_no_next_when_the_chat_has_no_older_messages() {
    let telegram = StubTelegram::with_messages(vec![message(1, "hi")]);

    assert_eq!(
        json(history(&telegram, &vasya())),
        format!(
            r#"{{{VASYA_CHAT},"messages":[{{"id":1,"date":"2026-12-22T08:00:01Z",{VASYA_SENDER},"text":"hi"}}]}}"#
        )
    );
    assert_eq!(
        json(history(&StubTelegram::with_messages(Vec::new()), &vasya())),
        format!(r#"{{{VASYA_CHAT},"messages":[]}}"#)
    );
}

#[test]
fn a_message_carries_every_field_that_applies() {
    let file = FileInfo {
        file_id: 1,
        local_path: None,
        mime_type: "application/pdf".to_owned(),
        size: None,
        duration: None,
        file_name: Some("contract.pdf".to_owned()),
        is_listened: false,
        download_status: DownloadStatus::default(),
        upload_progress_percent: None,
    };
    let mut telegram = StubTelegram::with_messages(vec![
        Message {
            media: MessageMedia::Document,
            file_info: Some(file),
            forward_info: Some(ForwardInfo {
                sender_name: "Anna".to_owned(),
                sender: None,
                origin: None,
            }),
            is_edited: true,
            ..message(1, "here is the contract")
        },
        Message {
            media: MessageMedia::Photo,
            ..message(2, "")
        },
        Message {
            sender: Some(MessageSender::Chat(VASYA)),
            is_service: true,
            ..message(3, "Vasya pinned a message")
        },
        Message {
            sender: None,
            reply_to: Some(ReplyInfo {
                sender_name: "Anna".to_owned(),
                text: "elsewhere".to_owned(),
                is_outgoing: false,
                target: Some(MessageLocation {
                    chat_id: FORUM,
                    message_id: 7,
                }),
            }),
            ..message(4, "a reply to a message of another chat")
        },
    ]);
    telegram.usernames.insert(VASYA, "vasya");
    let sender = r#""sender":{"id":987654321,"name":"Vasya","username":"vasya"}"#;

    assert_eq!(
        json(history(&telegram, &vasya())),
        format!(
            concat!(
                r#"{{{chat},"messages":["#,
                r#"{{"id":1,"date":"2026-12-22T08:00:01Z",{sender},"text":"here is the contract","forwarded_from":"Anna","#,
                r#""attachment":{{"kind":"document","file_name":"contract.pdf"}},"is_edited":true}},"#,
                r#"{{"id":2,"date":"2026-12-22T08:00:02Z",{sender},"text":"","attachment":{{"kind":"photo"}}}},"#,
                r#"{{"id":3,"date":"2026-12-22T08:00:03Z",{sender},"text":"Vasya pinned a message","is_service":true}},"#,
                r#"{{"id":4,"date":"2026-12-22T08:00:04Z","sender":{{"name":"Vasya"}},"text":"a reply to a message of another chat"}}"#,
                r#"]}}"#
            ),
            chat = VASYA_CHAT,
            sender = sender
        )
    );
}

#[test]
fn a_long_text_is_cut_at_a_thousand_characters_unless_the_full_text_is_asked_for() {
    let long = "ж".repeat(1001);
    let exact = "ж".repeat(1000);
    let telegram = StubTelegram::with_messages(vec![message(1, &exact), message(2, &long)]);
    let texts = |full_text| {
        let answer = history(
            &telegram,
            &HistoryQuery {
                full_text,
                ..vasya()
            },
        );
        serde_json::to_value(answer.expect("answer")).expect("JSON")["messages"].clone()
    };

    let cut = texts(false);
    assert_eq!(cut[0]["text"], exact);
    assert!(cut[0].get("text_truncated").is_none());
    assert_eq!(cut[1]["text"], exact);
    assert_eq!(cut[1]["text_truncated"], true);

    let full = texts(true);
    assert_eq!(full[1]["text"], long);
    assert!(full[1].get("text_truncated").is_none());
}

#[test]
fn invisible_characters_of_a_text_are_kept() {
    let text = "a\u{200d}b\u{200c}c\u{202e}";
    let telegram = StubTelegram::with_messages(vec![message(1, text)]);

    let answer = serde_json::to_value(history(&telegram, &vasya()).expect("answer")).expect("JSON");

    assert_eq!(answer["messages"][0]["text"], text);
}

#[test]
fn before_gives_the_page_right_before_a_message_and_keeps_the_flags_in_next() {
    let telegram = StubTelegram::with_messages((1..=5).map(|id| message(id, "text")).collect());

    let answer = history(
        &telegram,
        &HistoryQuery {
            limit: 2,
            from: HistoryFrom::Before(4),
            full_text: true,
            ..vasya()
        },
    );
    let answer = serde_json::to_value(answer.expect("answer")).expect("JSON");

    assert_eq!(answer["messages"][0]["id"], 2);
    assert_eq!(answer["messages"][1]["id"], 3);
    assert_eq!(
        answer["next"],
        "rtg agent history 987654321 --limit 2 --before 2 --full-text"
    );
    assert_eq!(
        *telegram.list_calls.borrow(),
        vec![(3, HistoryPart::OlderThan(4))]
    );
}

#[test]
fn after_gives_the_page_right_after_a_message() {
    let telegram = StubTelegram::with_messages((1..=5).map(|id| message(id, "text")).collect());
    let after = |message_id| {
        let answer = history(
            &telegram,
            &HistoryQuery {
                limit: 2,
                from: HistoryFrom::After(message_id),
                ..vasya()
            },
        );
        serde_json::to_value(answer.expect("answer")).expect("JSON")
    };

    let page = after(2);
    assert_eq!(page["messages"][0]["id"], 3);
    assert_eq!(page["messages"][1]["id"], 4);
    assert_eq!(page["messages"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        page["next"],
        "rtg agent history 987654321 --limit 2 --before 3"
    );

    let nothing_newer = after(5);
    assert_eq!(nothing_newer["messages"].as_array().map(Vec::len), Some(0));
    assert!(nothing_newer.get("next").is_none());
}

#[test]
fn after_fills_a_page_larger_than_one_call_gives() {
    let telegram = StubTelegram::with_messages((1..=160).map(|id| message(id, "text")).collect());

    let answer = history(
        &telegram,
        &HistoryQuery {
            limit: 150,
            from: HistoryFrom::After(1),
            ..vasya()
        },
    );
    let answer = serde_json::to_value(answer.expect("answer")).expect("JSON");

    let messages = answer["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 150);
    assert_eq!(messages[0]["id"], 2);
    assert_eq!(messages[149]["id"], 151);
    assert_eq!(
        *telegram.list_calls.borrow(),
        vec![
            (151, HistoryPart::NewerThan(1)),
            (53, HistoryPart::NewerThan(99))
        ]
    );
}

#[test]
fn a_message_id_that_is_not_in_the_chat_is_message_not_found() {
    let telegram = StubTelegram::with_messages(vec![message(1, "hi")]);

    for from in [HistoryFrom::Before(99), HistoryFrom::After(99)] {
        let error = history(&telegram, &HistoryQuery { from, ..vasya() }).expect_err("no message");

        assert_eq!(error, AgentError::message_not_found(99));
    }
    assert!(telegram.list_calls.borrow().is_empty());
}

#[test]
fn a_chat_is_named_by_its_username_or_as_me() {
    let telegram = StubTelegram::with_messages(Vec::new());

    assert_eq!(
        json(history(
            &telegram,
            &query(ChatAddress::Username("vasya".to_owned()))
        )),
        format!(r#"{{{VASYA_CHAT},"messages":[]}}"#)
    );
    assert_eq!(
        json(history(&telegram, &query(ChatAddress::Me))),
        r#"{"chat":{"id":123456789,"title":"Saved Messages","type":"private"},"messages":[]}"#
    );
}

#[test]
fn an_unknown_chat_is_chat_not_found() {
    let telegram = StubTelegram::with_messages(Vec::new());

    for address in [
        ChatAddress::Id(42),
        ChatAddress::Username("nobody".to_owned()),
    ] {
        let error = history(&telegram, &query(address.clone())).expect_err("no chat");

        assert_eq!(error, AgentError::chat_not_found(&address));
    }
}

#[test]
fn a_message_of_a_forum_carries_its_topic() {
    let mut telegram = StubTelegram::with_messages(vec![message(1, "in a topic")]);
    telegram.topics.insert(1, 77);

    let answer = history(&telegram, &query(ChatAddress::Id(FORUM)));

    assert_eq!(
        json(answer),
        format!(
            concat!(
                r#"{{"chat":{{"id":-1001234567890,"title":"Rust RU","type":"group"}},"messages":["#,
                r#"{{"id":1,"date":"2026-12-22T08:00:01Z",{sender},"text":"in a topic","topic_id":77}}]}}"#
            ),
            sender = VASYA_SENDER
        )
    );
}

#[test]
fn messages_telegram_does_not_return_are_an_error() {
    let failing = |error| {
        let mut telegram = StubTelegram::with_messages(Vec::new());
        telegram.messages_error = Some(error);
        history(&telegram, &vasya()).expect_err("no messages")
    };

    assert_eq!(
        failing(MessagesSourceError::Unauthorized),
        AgentError::not_logged_in()
    );
    assert_eq!(
        failing(MessagesSourceError::ChatNotFound),
        AgentError::chat_not_found(&ChatAddress::Id(VASYA))
    );
    assert_eq!(
        failing(MessagesSourceError::Unavailable),
        AgentError::internal("Telegram did not return the messages.")
    );
}
