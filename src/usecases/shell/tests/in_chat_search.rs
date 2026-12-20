use super::global_search::{found_chat, found_forum, found_message, page, press};
use super::*;
use crate::domain::{
    chat::ChatType,
    global_search_state::{FoundMessagesPage, SearchedChat},
    message::{LinkTarget, TextLink},
};

const ALICE: SearchedChat = SearchedChat {
    chat_id: 1,
    topic_id: None,
};
const BACKEND: SearchedChat = SearchedChat {
    chat_id: 100,
    topic_id: Some(7),
};

fn messages(ids: std::ops::RangeInclusive<i64>) -> Vec<Message> {
    ids.map(|id| message(id, "msg")).collect()
}

/// Chat 1 "Alice" is open on messages 1..=50; chat 2 "Bob" is in the list.
fn open_chat() -> TestOrchestrator {
    orchestrator_with_open_chat(vec![chat(1, "Alice"), chat(2, "Bob")], 1, messages(1..=50))
}

/// Topic 7 "Backend" of forum 100 "Topics" is open.
fn open_topic() -> TestOrchestrator {
    let mut o = orchestrator_with_chats(vec![forum_chat(100, "Topics")]);
    press(&mut o, "enter");
    inject_forum_topics(&mut o, 100, vec![topic(100, 7, "Backend", 1000)]);
    press(&mut o, "enter");
    inject_topic_messages(&mut o, 100, Some(7), messages(1..=50));
    o
}

fn type_query(o: &mut TestOrchestrator, query: &str) {
    for ch in query.chars() {
        press(o, &ch.to_string());
    }
}

/// Lets the pause in typing pass and ticks, whether or not the popup is open.
fn pause_typing(o: &mut TestOrchestrator) {
    o.state_mut()
        .searches_mut()
        .for_each(|search| search.end_typing_pause());
    o.handle_event(AppEvent::Tick).unwrap();
}

fn messages_found(
    o: &mut TestOrchestrator,
    chat: SearchedChat,
    query: &str,
    offset: &str,
    result: Result<FoundMessagesPage, BackgroundError>,
) {
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::MessagesFound {
            chat: Some(chat),
            query: query.to_owned(),
            offset: offset.to_owned(),
            result,
        },
    ]))
    .unwrap();
}

/// Chat 1 is open, and its in-chat search found messages 20 and 10 for "x".
fn found_in_open_chat() -> TestOrchestrator {
    let mut o = open_chat();
    press(&mut o, "s");
    type_query(&mut o, "x");
    pause_typing(&mut o);
    let alice = || found_chat(1, "Alice");
    messages_found(
        &mut o,
        ALICE,
        "x",
        "",
        Ok(page(
            vec![
                found_message(alice(), 20, None),
                found_message(alice(), 10, None),
            ],
            None,
        )),
    );
    o
}

fn selected_id(o: &TestOrchestrator) -> Option<i64> {
    o.state().open_chat().selected_message().map(|m| m.id)
}

fn found_ids(o: &TestOrchestrator) -> Vec<i64> {
    let search = o.state().global_search().expect("the popup is open");
    search.messages().iter().map(|m| m.message_id).collect()
}

// ── opening ──

#[test]
fn s_in_the_messages_panel_opens_an_empty_search_of_the_open_chat() {
    let mut o = open_chat();

    press(&mut o, "s");

    let search = o.state().global_search().expect("the popup is open");
    assert_eq!(search.searched_chat(), Some(ALICE));
    assert_eq!(search.chat_title(), Some("Alice"));
    assert_eq!(search.query(), "");
    assert!(o.dispatcher.dispatched_chat_message_searches().is_empty());
}

#[test]
fn s_in_an_open_topic_searches_that_topic_under_its_name() {
    let mut o = open_topic();

    press(&mut o, "s");

    let search = o.state().global_search().expect("the popup is open");
    assert_eq!(search.searched_chat(), Some(BACKEND));
    assert_eq!(search.chat_title(), Some("Backend"));
}

#[test]
fn s_in_the_topic_list_opens_no_search() {
    let mut o = open_topic();
    press(&mut o, "h");

    press(&mut o, "s");

    assert!(o.state().global_search().is_none());
}

#[test]
fn s_in_a_secret_chat_opens_no_popup_and_says_why() {
    let mut secret = chat(1, "Alice");
    secret.chat_type = ChatType::Secret;
    let mut o = orchestrator_with_open_chat(vec![secret], 1, messages(1..=5));

    press(&mut o, "s");

    assert!(o.state().global_search().is_none());
    assert_eq!(
        o.state().active_notification(),
        Some("Search is not available in secret chats")
    );
}

// ── requests ──

#[test]
fn the_query_is_searched_for_in_the_open_chat_after_the_typing_pause() {
    let mut o = open_chat();
    press(&mut o, "s");

    type_query(&mut o, "rust");
    assert!(o.dispatcher.dispatched_chat_message_searches().is_empty());
    pause_typing(&mut o);

    assert_eq!(
        o.dispatcher.dispatched_chat_message_searches(),
        vec![(ALICE, "rust".to_owned(), String::new())]
    );
    assert!(o.dispatcher.dispatched_chat_searches().is_empty());
    assert!(o.dispatcher.dispatched_username_lookups().is_empty());
    assert!(o.dispatcher.dispatched_message_searches().is_empty());
}

#[test]
fn a_topic_is_searched_with_its_topic_id() {
    let mut o = open_topic();
    press(&mut o, "s");

    type_query(&mut o, "x");
    pause_typing(&mut o);

    assert_eq!(
        o.dispatcher.dispatched_chat_message_searches(),
        vec![(BACKEND, "x".to_owned(), String::new())]
    );
}

#[test]
fn the_next_page_is_asked_for_in_the_same_chat() {
    let mut o = open_chat();
    press(&mut o, "s");
    type_query(&mut o, "x");
    pause_typing(&mut o);
    messages_found(
        &mut o,
        ALICE,
        "x",
        "",
        Ok(page(
            vec![found_message(found_chat(1, "Alice"), 20, None)],
            Some("20"),
        )),
    );

    press(&mut o, "down");

    assert_eq!(
        o.dispatcher.dispatched_chat_message_searches().last(),
        Some(&(ALICE, "x".to_owned(), "20".to_owned()))
    );
}

#[test]
fn messages_found_in_another_chat_are_dropped() {
    let mut o = open_chat();
    press(&mut o, "s");
    type_query(&mut o, "x");
    pause_typing(&mut o);

    messages_found(
        &mut o,
        SearchedChat {
            chat_id: 2,
            topic_id: None,
        },
        "x",
        "",
        Ok(page(
            vec![found_message(found_chat(2, "Bob"), 5, None)],
            None,
        )),
    );

    assert!(found_ids(&o).is_empty());
}

#[test]
fn a_failed_search_is_reported_in_the_status_bar() {
    let mut o = open_chat();
    press(&mut o, "s");
    type_query(&mut o, "x");
    pause_typing(&mut o);

    messages_found(
        &mut o,
        ALICE,
        "x",
        "",
        Err(BackgroundError::new("GLOBAL_SEARCH_UNAVAILABLE")),
    );

    assert_eq!(
        o.state().active_notification(),
        Some("Could not search messages")
    );
}

// ── Enter ──

#[test]
fn enter_on_a_loaded_message_selects_it_and_closes_the_popup() {
    let mut o = found_in_open_chat();

    press(&mut o, "enter");

    assert!(o.state().global_search().is_none());
    assert_eq!(selected_id(&o), Some(20));
    assert!(o.dispatcher.messages_around_dispatches().is_empty());
}

#[test]
fn enter_on_a_message_that_is_not_loaded_loads_the_history_around_it() {
    let mut o = open_chat();
    press(&mut o, "s");
    type_query(&mut o, "x");
    pause_typing(&mut o);
    messages_found(
        &mut o,
        ALICE,
        "x",
        "",
        Ok(page(
            vec![found_message(found_chat(1, "Alice"), 900, None)],
            None,
        )),
    );

    press(&mut o, "enter");

    assert_eq!(
        o.dispatcher.messages_around_dispatches(),
        vec![(1, None, 900)]
    );
}

#[test]
fn enter_in_a_topic_jumps_within_that_topic() {
    let mut o = open_topic();
    press(&mut o, "s");
    type_query(&mut o, "x");
    pause_typing(&mut o);
    messages_found(
        &mut o,
        BACKEND,
        "x",
        "",
        Ok(page(
            vec![found_message(found_forum(100, "Topics"), 900, Some(7))],
            None,
        )),
    );

    press(&mut o, "enter");

    assert_eq!(o.state().open_chat().topic_id(), Some(7));
    assert_eq!(
        o.dispatcher.messages_around_dispatches(),
        vec![(100, Some(7), 900)]
    );
}

// ── the remembered search ──

#[test]
fn s_after_enter_shows_the_search_as_it_was_and_asks_telegram_nothing() {
    let mut o = found_in_open_chat();
    press(&mut o, "down");
    press(&mut o, "enter");
    let asked = o.dispatcher.dispatched_chat_message_searches().len();

    press(&mut o, "s");

    let search = o.state().global_search().expect("the popup is open");
    assert_eq!(search.query(), "x");
    assert_eq!(found_ids(&o), vec![20, 10]);
    assert_eq!(search.selected_index(), Some(1));
    assert_eq!(o.dispatcher.dispatched_chat_message_searches().len(), asked);
}

#[test]
fn s_after_esc_shows_the_search_as_it_was() {
    let mut o = found_in_open_chat();
    press(&mut o, "esc");
    assert!(o.state().global_search().is_none());

    press(&mut o, "s");

    assert_eq!(found_ids(&o), vec![20, 10]);
}

#[test]
fn an_answer_that_arrives_after_the_popup_was_closed_is_kept() {
    let mut o = open_chat();
    press(&mut o, "s");
    type_query(&mut o, "x");
    press(&mut o, "esc");
    pause_typing(&mut o);
    assert_eq!(
        o.dispatcher.dispatched_chat_message_searches(),
        vec![(ALICE, "x".to_owned(), String::new())]
    );
    messages_found(
        &mut o,
        ALICE,
        "x",
        "",
        Ok(page(
            vec![found_message(found_chat(1, "Alice"), 20, None)],
            None,
        )),
    );

    press(&mut o, "s");

    assert_eq!(found_ids(&o), vec![20]);
}

#[test]
fn shift_g_and_a_sent_message_keep_the_search() {
    let mut o = found_in_open_chat();
    press(&mut o, "enter");

    press(&mut o, "G");
    press(&mut o, "i");
    type_query(&mut o, "hi");
    press(&mut o, "enter");
    press(&mut o, "esc");
    press(&mut o, "s");

    assert_eq!(found_ids(&o), vec![20, 10]);
}

#[test]
fn leaving_to_the_chat_list_forgets_the_search_even_for_the_same_chat() {
    let mut o = found_in_open_chat();
    press(&mut o, "esc");

    press(&mut o, "h");
    press(&mut o, "enter");
    press(&mut o, "s");

    let search = o.state().global_search().expect("the popup is open");
    assert_eq!(search.query(), "");
    assert!(found_ids(&o).is_empty());
}

#[test]
fn leaving_to_the_topic_list_forgets_the_search() {
    let mut o = open_topic();
    press(&mut o, "s");
    type_query(&mut o, "x");
    press(&mut o, "esc");

    press(&mut o, "h");
    press(&mut o, "enter");
    press(&mut o, "s");

    let search = o.state().global_search().expect("the popup is open");
    assert_eq!(search.query(), "");
}

#[test]
fn leaving_for_a_forum_forgets_the_search_even_for_the_same_chat() {
    let mut mentioning = message(1, "see @forum");
    mentioning.links = vec![TextLink {
        offset: 4,
        length: 6,
        target: LinkTarget::Mention("forum".to_owned()),
    }];
    let mut o = orchestrator_with_open_chat(vec![chat(1, "Alice")], 1, vec![mentioning]);
    press(&mut o, "s");
    type_query(&mut o, "x");
    press(&mut o, "esc");

    press(&mut o, "o");
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::MentionResolved {
            username: "forum".to_owned(),
            result: Ok(Some(forum_chat(100, "Topics"))),
        },
    ]))
    .unwrap();
    assert!(o.state().forum_topic_list().is_some());
    press(&mut o, "h");
    press(&mut o, "enter");
    press(&mut o, "s");

    let search = o.state().global_search().expect("the popup is open");
    assert_eq!(search.searched_chat(), Some(ALICE));
    assert_eq!(search.query(), "");
}
