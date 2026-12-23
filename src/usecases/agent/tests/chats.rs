use std::{cell::RefCell, collections::HashMap};

use crate::{
    domain::{
        chat::{ChatSummary, ChatType, OutgoingReadStatus, WarningMark},
        chat_folder::{ChatFolder, ChatFolders, ChatListKind},
        global_search_state::{ChatScope, FoundChat, FoundMessagesPage, SearchedChat},
        message::MessageSender,
    },
    usecases::{
        agent::{
            chats, error::AgentErrorCode, folders, AgentError, ChatDirectory, ChatListChoice,
            ChatLists, ChatListsSource, ChatSearchUnavailable, ChatsQuery,
        },
        global_search::{GlobalSearchError, GlobalSearchSource},
        list_chats::{ListChatsSource, ListChatsSourceError},
    },
};

#[derive(Default)]
struct StubTelegram {
    chats: Vec<ChatSummary>,
    usernames: HashMap<i64, &'static str>,
    lists: ChatLists,
    looked_up: Option<FoundChat>,
    list_error: Option<ListChatsSourceError>,
    /// The chat list and the limit of every `list_chats` call.
    list_calls: RefCell<Vec<(ChatListKind, usize)>>,
    /// What the chat search finds; `None` makes it fail.
    found: Option<Vec<ChatSummary>>,
    /// The query and the limit of every `find_chats` call.
    search_calls: RefCell<Vec<(String, usize)>>,
}

impl ListChatsSource for StubTelegram {
    fn list_chats(
        &self,
        list: ChatListKind,
        limit: usize,
        _force: bool,
    ) -> Result<(Vec<ChatSummary>, bool), ListChatsSourceError> {
        self.list_calls.borrow_mut().push((list, limit));
        match &self.list_error {
            Some(error) => Err(error.clone()),
            None => Ok((self.chats.iter().take(limit).cloned().collect(), true)),
        }
    }
}

impl GlobalSearchSource for StubTelegram {
    fn search_chats(&self, _: &str, _: ChatScope) -> Result<Vec<FoundChat>, GlobalSearchError> {
        unreachable!("agent chats does not search chats")
    }

    fn search_messages(&self, _: &str, _: &str) -> Result<FoundMessagesPage, GlobalSearchError> {
        unreachable!("agent chats does not search messages")
    }

    fn search_chat_messages(
        &self,
        _: SearchedChat,
        _: &str,
        _: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        unreachable!("agent chats does not search messages")
    }

    fn public_chat_username(&self, _: &str) -> Option<String> {
        unreachable!("agent chats does not read links")
    }

    fn look_up_username(&self, username: &str) -> Result<Option<FoundChat>, GlobalSearchError> {
        Ok(self
            .looked_up
            .clone()
            .filter(|chat| chat.username.as_deref() == Some(username)))
    }
}

impl ChatListsSource for StubTelegram {
    fn chat_lists(&self) -> ChatLists {
        self.lists.clone()
    }
}

impl ChatDirectory for StubTelegram {
    fn find_chats(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ChatSummary>, ChatSearchUnavailable> {
        self.search_calls
            .borrow_mut()
            .push((query.to_owned(), limit));
        match &self.found {
            Some(found) => Ok(found.iter().take(limit).cloned().collect()),
            None => Err(ChatSearchUnavailable),
        }
    }

    fn chat(&self, chat_id: i64) -> Option<FoundChat> {
        let username = self.usernames.get(&chat_id)?;
        Some(FoundChat {
            chat_id,
            title: String::new(),
            username: Some((*username).to_owned()),
            chat_type: ChatType::Private,
            is_forum: false,
        })
    }

    fn chat_summary(&self, _: i64) -> Option<ChatSummary> {
        unreachable!("agent chats does not summarize a chat")
    }

    fn sender_username(&self, _: MessageSender) -> Option<String> {
        unreachable!("agent chats does not describe messages")
    }
}

fn chat(chat_id: i64, title: &str, unread_count: u32) -> ChatSummary {
    ChatSummary {
        chat_id,
        title: title.to_owned(),
        unread_count,
        last_message_preview: None,
        last_message_unix_ms: None,
        is_pinned: false,
        is_archived: false,
        chat_type: ChatType::Private,
        last_message_sender: None,
        is_online: None,
        is_bot: false,
        outgoing_status: OutgoingReadStatus::NotOutgoing,
        last_message_id: None,
        unread_reaction_count: 0,
        is_forum: false,
        unread_topic_count: None,
        warning_mark: None,
    }
}

fn query() -> ChatsQuery {
    ChatsQuery {
        list: ChatListChoice::Main,
        unread: false,
        query: None,
        limit: 50,
    }
}

fn work_and_family() -> ChatLists {
    ChatLists {
        folders: ChatFolders {
            folders: vec![
                ChatFolder {
                    id: 2,
                    title: "Work".to_owned(),
                },
                ChatFolder {
                    id: 5,
                    title: "Family".to_owned(),
                },
            ],
            main_list_position: 0,
        },
        unread_chat_counts: HashMap::from([
            (ChatListKind::Main, 7),
            (ChatListKind::Archive, 12),
            (ChatListKind::Folder(2), 3),
            (ChatListKind::Folder(5), 0),
        ]),
    }
}

fn json(answer: Result<impl serde::Serialize, AgentError>) -> String {
    serde_json::to_string(&answer.expect("the command should answer")).expect("answer as JSON")
}

#[test]
fn chats_lists_a_chat_list_in_its_order_and_tells_that_it_is_longer() {
    let telegram = StubTelegram {
        chats: vec![
            ChatSummary {
                chat_type: ChatType::Group,
                is_forum: true,
                last_message_id: Some(98765432),
                last_message_unix_ms: Some(1_797_930_843_000),
                last_message_sender: Some("Anna".to_owned()),
                last_message_preview: Some("did anyone try...".to_owned()),
                ..chat(-1001234567890, "Rust RU", 42)
            },
            ChatSummary {
                last_message_id: Some(55512345),
                last_message_unix_ms: Some(1_797_926_531_000),
                last_message_sender: Some("Vasya".to_owned()),
                last_message_preview: Some("still on for tomorrow?".to_owned()),
                ..chat(987654321, "Vasya", 2)
            },
            chat(3, "Left out", 0),
        ],
        usernames: HashMap::from([(-1001234567890, "rust_ru"), (987654321, "vasya")]),
        ..StubTelegram::default()
    };

    let answer = chats(
        &telegram,
        &ChatsQuery {
            limit: 2,
            ..query()
        },
    );

    assert_eq!(
        json(answer),
        concat!(
            r#"{"chats":["#,
            r#"{"id":-1001234567890,"title":"Rust RU","type":"group","username":"rust_ru","unread_count":42,"is_forum":true,"#,
            r#""last_message":{"id":98765432,"date":"2026-12-22T09:14:03Z","sender_name":"Anna","text":"did anyone try..."}},"#,
            r#"{"id":987654321,"title":"Vasya","type":"private","username":"vasya","unread_count":2,"#,
            r#""last_message":{"id":55512345,"date":"2026-12-22T08:02:11Z","sender_name":"Vasya","text":"still on for tomorrow?"}}"#,
            r#"],"more":true}"#
        )
    );
    assert_eq!(*telegram.list_calls.borrow(), vec![(ChatListKind::Main, 3)]);
}

#[test]
fn a_chat_carries_every_field_that_applies_and_no_other() {
    let telegram = StubTelegram {
        chats: vec![
            ChatSummary {
                chat_type: ChatType::Channel,
                is_archived: true,
                is_pinned: true,
                is_forum: true,
                unread_topic_count: Some(3),
                is_bot: true,
                warning_mark: Some(WarningMark::Scam),
                ..chat(1, "Everything", 0)
            },
            ChatSummary {
                chat_type: ChatType::Secret,
                warning_mark: Some(WarningMark::Stranger),
                ..chat(2, "Plain", 0)
            },
        ],
        ..StubTelegram::default()
    };

    assert_eq!(
        json(chats(&telegram, &query())),
        concat!(
            r#"{"chats":["#,
            r#"{"id":1,"title":"Everything","type":"channel","unread_count":0,"is_archived":true,"is_pinned":true,"#,
            r#""is_forum":true,"unread_topic_count":3,"is_bot":true,"warning":"scam"},"#,
            r#"{"id":2,"title":"Plain","type":"secret","unread_count":0,"warning":"stranger"}"#,
            r#"]}"#
        )
    );
}

#[test]
fn an_empty_chat_list_answers_with_no_chats() {
    assert_eq!(
        json(chats(&StubTelegram::default(), &query())),
        r#"{"chats":[]}"#
    );
}

#[test]
fn unread_keeps_the_chats_with_something_unread_from_beyond_the_limit() {
    let mut listed: Vec<ChatSummary> = (1..=60).map(|id| chat(id, "Read", 0)).collect();
    listed.push(chat(61, "Unread", 4));
    listed.push(ChatSummary {
        is_forum: true,
        unread_topic_count: Some(1),
        ..chat(62, "Forum", 0)
    });
    let telegram = StubTelegram {
        chats: listed,
        ..StubTelegram::default()
    };

    let answer = chats(
        &telegram,
        &ChatsQuery {
            unread: true,
            ..query()
        },
    );

    assert_eq!(
        json(answer),
        concat!(
            r#"{"chats":[{"id":61,"title":"Unread","type":"private","unread_count":4},"#,
            r#"{"id":62,"title":"Forum","type":"private","unread_count":0,"is_forum":true,"unread_topic_count":1}]}"#
        )
    );
    assert_eq!(
        *telegram.list_calls.borrow(),
        vec![(ChatListKind::Main, 501)]
    );
}

#[test]
fn a_query_searches_every_chat_and_contact_unless_a_chat_list_is_chosen() {
    let archived = ChatSummary {
        is_archived: true,
        ..chat(7, "Vasya work", 3)
    };
    let telegram = StubTelegram {
        found: Some(vec![
            chat(2, "Vasya", 0),
            archived,
            chat(9, "Vasya Pupkin", 0),
        ]),
        usernames: HashMap::from([(2, "vasya")]),
        ..StubTelegram::default()
    };
    let search = |unread, limit| {
        chats(
            &telegram,
            &ChatsQuery {
                query: Some("Vasya".to_owned()),
                unread,
                limit,
                ..query()
            },
        )
    };

    assert_eq!(
        json(search(false, 2)),
        concat!(
            r#"{"chats":[{"id":2,"title":"Vasya","type":"private","username":"vasya","unread_count":0},"#,
            r#"{"id":7,"title":"Vasya work","type":"private","unread_count":3,"is_archived":true}],"more":true}"#
        )
    );
    assert_eq!(
        json(search(true, 2)),
        r#"{"chats":[{"id":7,"title":"Vasya work","type":"private","unread_count":3,"is_archived":true}]}"#
    );
    assert_eq!(
        *telegram.search_calls.borrow(),
        vec![("Vasya".to_owned(), 501), ("Vasya".to_owned(), 501)]
    );
    assert!(telegram.list_calls.borrow().is_empty());
}

#[test]
fn a_chat_search_telegram_does_not_answer_is_an_internal_error() {
    let answer = chats(
        &StubTelegram::default(),
        &ChatsQuery {
            query: Some("Vasya".to_owned()),
            ..query()
        },
    );

    assert_eq!(answer.unwrap_err().code, AgentErrorCode::Internal);
}

#[test]
fn a_query_on_a_chosen_chat_list_keeps_its_chats_whose_title_or_username_matches() {
    let telegram = StubTelegram {
        chats: vec![
            chat(1, "Rust RU", 0),
            chat(2, "Vasya", 0),
            chat(3, "News", 0),
            chat(4, "Trust fund", 0),
        ],
        usernames: HashMap::from([(3, "RustNews")]),
        ..StubTelegram::default()
    };

    let answer = chats(
        &telegram,
        &ChatsQuery {
            list: ChatListChoice::Archive,
            query: Some("RUST".to_owned()),
            limit: 2,
            ..query()
        },
    );

    assert_eq!(
        json(answer),
        concat!(
            r#"{"chats":[{"id":1,"title":"Rust RU","type":"private","unread_count":0},"#,
            r#"{"id":3,"title":"News","type":"private","username":"RustNews","unread_count":0}],"more":true}"#
        )
    );
}

#[test]
fn a_query_with_a_leading_at_looks_the_username_up_outside_the_chat_lists() {
    let telegram = StubTelegram {
        looked_up: Some(FoundChat {
            chat_id: -1009876543210,
            title: "News".to_owned(),
            username: Some("news".to_owned()),
            chat_type: ChatType::Channel,
            is_forum: false,
        }),
        ..StubTelegram::default()
    };
    let lookup = |username: &str| {
        chats(
            &telegram,
            &ChatsQuery {
                query: Some(username.to_owned()),
                ..query()
            },
        )
    };

    assert_eq!(
        json(lookup("@news")),
        r#"{"chats":[{"id":-1009876543210,"title":"News","type":"channel","username":"news"}]}"#
    );
    assert_eq!(json(lookup("@nobody")), r#"{"chats":[]}"#);
    assert!(telegram.list_calls.borrow().is_empty());
}

#[test]
fn chats_works_on_the_archive_and_on_a_folder_by_id_or_title() {
    let telegram = StubTelegram {
        lists: work_and_family(),
        ..StubTelegram::default()
    };

    for (choice, list) in [
        (ChatListChoice::Archive, ChatListKind::Archive),
        (
            ChatListChoice::Folder("5".to_owned()),
            ChatListKind::Folder(5),
        ),
        (
            ChatListChoice::Folder("work".to_owned()),
            ChatListKind::Folder(2),
        ),
    ] {
        telegram.list_calls.borrow_mut().clear();

        chats(
            &telegram,
            &ChatsQuery {
                list: choice,
                ..query()
            },
        )
        .expect("the chat list exists");

        assert_eq!(*telegram.list_calls.borrow(), vec![(list, 51)]);
    }
}

#[test]
fn an_unknown_folder_is_folder_not_found() {
    let telegram = StubTelegram {
        lists: work_and_family(),
        ..StubTelegram::default()
    };

    let error = chats(
        &telegram,
        &ChatsQuery {
            list: ChatListChoice::Folder("Wor".to_owned()),
            ..query()
        },
    )
    .expect_err("no such folder");

    assert_eq!(error, AgentError::folder_not_found("Wor"));
}

#[test]
fn a_chat_list_telegram_does_not_return_is_an_error() {
    let failing = |error| StubTelegram {
        list_error: Some(error),
        ..StubTelegram::default()
    };

    assert_eq!(
        chats(&failing(ListChatsSourceError::Unauthorized), &query()).expect_err("unauthorized"),
        AgentError::not_logged_in()
    );
    assert_eq!(
        chats(&failing(ListChatsSourceError::Unavailable), &query()).expect_err("unavailable"),
        AgentError::internal("Telegram did not return the chat list.")
    );
}

#[test]
fn folders_lists_the_folders_with_the_unread_chat_count_of_each_chat_list() {
    let telegram = StubTelegram {
        lists: work_and_family(),
        ..StubTelegram::default()
    };

    assert_eq!(
        json(folders(&telegram)),
        concat!(
            r#"{"main":{"unread_chat_count":7},"archive":{"unread_chat_count":12},"#,
            r#""folders":[{"id":2,"title":"Work","unread_chat_count":3},{"id":5,"title":"Family","unread_chat_count":0}]}"#
        )
    );
}

#[test]
fn folders_leaves_out_a_count_telegram_has_not_reported() {
    let mut lists = work_and_family();
    lists.unread_chat_counts.remove(&ChatListKind::Archive);
    lists.unread_chat_counts.remove(&ChatListKind::Folder(5));
    let telegram = StubTelegram {
        lists,
        ..StubTelegram::default()
    };

    assert_eq!(
        json(folders(&telegram)),
        concat!(
            r#"{"main":{"unread_chat_count":7},"archive":{},"#,
            r#""folders":[{"id":2,"title":"Work","unread_chat_count":3},{"id":5,"title":"Family"}]}"#
        )
    );
}
