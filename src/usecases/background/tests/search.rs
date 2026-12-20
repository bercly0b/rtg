use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::domain::chat::ChatType;
use crate::domain::global_search_state::{
    ChatScope, FoundChat, FoundMessage, FoundMessagesPage, SearchedChat,
};
use crate::usecases::background::search::{
    dispatch_look_up_username, dispatch_search_chats, dispatch_search_messages,
};
use crate::usecases::background::{BackgroundError, BackgroundTaskResult};
use crate::usecases::global_search::{GlobalSearchError, GlobalSearchSource};

/// Answers every request the same way, and remembers what it was asked to
/// search for. Reads `t.me/<name>` as a link to a public chat; nobody holds
/// the username `nobody`.
struct StubSearchSource {
    fails: bool,
    searched: Mutex<Vec<String>>,
}

impl StubSearchSource {
    fn new(fails: bool) -> Arc<Self> {
        Arc::new(Self {
            fails,
            searched: Mutex::new(Vec::new()),
        })
    }

    fn searched(&self) -> Vec<String> {
        self.searched.lock().unwrap().clone()
    }

    fn remember(&self, text: &str) {
        self.searched.lock().unwrap().push(text.to_owned());
    }
}

fn rust_chat() -> FoundChat {
    FoundChat {
        chat_id: 7,
        title: "Rust".to_owned(),
        username: None,
        chat_type: ChatType::Group,
        is_forum: false,
    }
}

fn last_page() -> FoundMessagesPage {
    FoundMessagesPage {
        messages: Vec::new(),
        next_offset: None,
    }
}

impl GlobalSearchSource for StubSearchSource {
    fn search_chats(
        &self,
        query: &str,
        _scope: ChatScope,
    ) -> Result<Vec<FoundChat>, GlobalSearchError> {
        self.remember(query);
        if self.fails {
            return Err(GlobalSearchError::Unavailable);
        }
        Ok(vec![rust_chat()])
    }

    fn search_messages(
        &self,
        query: &str,
        _offset: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        self.remember(query);
        if self.fails {
            return Err(GlobalSearchError::Unavailable);
        }
        Ok(last_page())
    }

    fn search_chat_messages(
        &self,
        chat: SearchedChat,
        query: &str,
        _offset: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        self.remember(query);
        Ok(FoundMessagesPage {
            messages: vec![FoundMessage {
                chat: FoundChat {
                    chat_id: chat.chat_id,
                    ..rust_chat()
                },
                message_id: 1,
                topic_id: chat.topic_id,
                sender_name: "Alice".to_owned(),
                timestamp_ms: 0,
                preview: "text".to_owned(),
            }],
            next_offset: None,
        })
    }

    fn public_chat_username(&self, link: &str) -> Option<String> {
        link.strip_prefix("t.me/").map(str::to_owned)
    }

    fn look_up_username(&self, username: &str) -> Result<Option<FoundChat>, GlobalSearchError> {
        self.remember(username);
        if self.fails {
            return Err(GlobalSearchError::Unavailable);
        }
        Ok((username != "nobody").then(rust_chat))
    }
}

fn look_up(source: &Arc<StubSearchSource>, query: &str) -> BackgroundTaskResult {
    let (tx, rx) = std::sync::mpsc::channel();
    dispatch_look_up_username(source, &tx, query.to_owned());
    rx.recv_timeout(Duration::from_secs(5))
        .expect("the answer of the username lookup should arrive")
}

fn looked_up(
    query: &str,
    username: Option<&str>,
    result: Result<Option<FoundChat>, BackgroundError>,
) -> BackgroundTaskResult {
    BackgroundTaskResult::UsernameLookedUp {
        query: query.to_owned(),
        username: username.map(str::to_owned),
        result,
    }
}

fn search_chats(source: &Arc<StubSearchSource>) -> BackgroundTaskResult {
    let (tx, rx) = std::sync::mpsc::channel();
    dispatch_search_chats(source, &tx, "rust".to_owned(), ChatScope::Public);
    rx.recv_timeout(Duration::from_secs(5))
        .expect("found chats should arrive")
}

fn search_messages(source: &Arc<StubSearchSource>) -> BackgroundTaskResult {
    let (tx, rx) = std::sync::mpsc::channel();
    dispatch_search_messages(source, &tx, None, "rust".to_owned(), "p2".to_owned());
    rx.recv_timeout(Duration::from_secs(5))
        .expect("message search result should arrive")
}

fn unavailable() -> BackgroundError {
    BackgroundError::new("GLOBAL_SEARCH_UNAVAILABLE")
}

#[test]
fn found_chats_are_reported_with_the_query_and_the_scope() {
    assert_eq!(
        search_chats(&StubSearchSource::new(false)),
        BackgroundTaskResult::ChatsFound {
            query: "rust".to_owned(),
            scope: ChatScope::Public,
            result: Ok(vec![rust_chat()]),
        }
    );
}

#[test]
fn a_failed_chat_search_is_reported_with_the_query_and_the_scope() {
    assert_eq!(
        search_chats(&StubSearchSource::new(true)),
        BackgroundTaskResult::ChatsFound {
            query: "rust".to_owned(),
            scope: ChatScope::Public,
            result: Err(unavailable()),
        }
    );
}

#[test]
fn found_messages_are_reported_with_the_query_and_the_offset() {
    assert_eq!(
        search_messages(&StubSearchSource::new(false)),
        BackgroundTaskResult::MessagesFound {
            chat: None,
            query: "rust".to_owned(),
            offset: "p2".to_owned(),
            result: Ok(last_page()),
        }
    );
}

#[test]
fn a_failed_message_search_is_reported_with_the_query_and_the_offset() {
    assert_eq!(
        search_messages(&StubSearchSource::new(true)),
        BackgroundTaskResult::MessagesFound {
            chat: None,
            query: "rust".to_owned(),
            offset: "p2".to_owned(),
            result: Err(unavailable()),
        }
    );
}

#[test]
fn an_in_chat_search_asks_for_the_messages_of_its_chat_and_reports_it() {
    let topic = SearchedChat {
        chat_id: 42,
        topic_id: Some(3),
    };
    let (tx, rx) = std::sync::mpsc::channel();

    dispatch_search_messages(
        &StubSearchSource::new(false),
        &tx,
        Some(topic),
        "rust".to_owned(),
        String::new(),
    );

    let BackgroundTaskResult::MessagesFound {
        chat,
        result: Ok(page),
        ..
    } = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("message search result should arrive")
    else {
        panic!("expected found messages");
    };
    assert_eq!(chat, Some(topic));
    assert_eq!(page.messages[0].chat.chat_id, 42);
    assert_eq!(page.messages[0].topic_id, Some(3));
}

#[test]
fn a_query_that_starts_with_an_at_sign_is_looked_up_as_a_username() {
    let source = StubSearchSource::new(false);

    assert_eq!(
        look_up(&source, "@rust"),
        looked_up("@rust", Some("rust"), Ok(Some(rust_chat())))
    );
    assert_eq!(source.searched(), ["rust"]);
}

#[test]
fn a_link_to_a_public_chat_is_looked_up_as_its_username() {
    let source = StubSearchSource::new(false);

    assert_eq!(
        look_up(&source, "t.me/rust"),
        looked_up("t.me/rust", Some("rust"), Ok(Some(rust_chat())))
    );
    assert_eq!(source.searched(), ["rust"]);
}

#[test]
fn an_ordinary_query_is_not_looked_up() {
    let source = StubSearchSource::new(false);

    assert_eq!(look_up(&source, "rust"), looked_up("rust", None, Ok(None)));
    assert_eq!(look_up(&source, "@"), looked_up("@", None, Ok(None)));
    assert!(source.searched().is_empty());
}

#[test]
fn a_username_nobody_holds_is_reported_as_not_found() {
    assert_eq!(
        look_up(&StubSearchSource::new(false), "@nobody"),
        looked_up("@nobody", Some("nobody"), Ok(None))
    );
}

#[test]
fn a_failed_username_lookup_is_reported_with_the_username() {
    assert_eq!(
        look_up(&StubSearchSource::new(true), "t.me/rust"),
        looked_up("t.me/rust", Some("rust"), Err(unavailable()))
    );
}

#[test]
fn a_link_to_a_public_chat_is_searched_for_as_its_username_everywhere() {
    let source = StubSearchSource::new(false);
    let (tx, rx) = std::sync::mpsc::channel();

    dispatch_search_chats(&source, &tx, "t.me/rust".to_owned(), ChatScope::Known);
    let chats = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    dispatch_search_messages(&source, &tx, None, "t.me/rust".to_owned(), String::new());
    let messages = rx.recv_timeout(Duration::from_secs(5)).unwrap();

    assert_eq!(source.searched(), ["@rust", "@rust"]);
    assert!(matches!(
        chats,
        BackgroundTaskResult::ChatsFound { query, .. } if query == "t.me/rust"
    ));
    assert!(matches!(
        messages,
        BackgroundTaskResult::MessagesFound { query, .. } if query == "t.me/rust"
    ));
}

#[test]
fn an_in_chat_search_looks_for_a_link_as_it_is() {
    let source = StubSearchSource::new(false);
    let (tx, rx) = std::sync::mpsc::channel();
    let chat = SearchedChat {
        chat_id: 42,
        topic_id: None,
    };

    dispatch_search_messages(
        &source,
        &tx,
        Some(chat),
        "t.me/rust".to_owned(),
        String::new(),
    );
    rx.recv_timeout(Duration::from_secs(5)).unwrap();

    assert_eq!(source.searched(), ["t.me/rust"]);
}
