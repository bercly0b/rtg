use super::global_search::{found_chat, found_forum, found_message, page, press};
use super::*;
use crate::domain::{
    chat::ChatType,
    events::ChatUpdate,
    global_search_state::{FoundMessagesPage, SearchedChat},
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

fn secret_chat() -> TestOrchestrator {
    let mut secret = chat(1, "Alice");
    secret.chat_type = ChatType::Secret;
    orchestrator_with_open_chat(vec![secret], 1, messages(1..=5))
}

fn count_loaded(
    o: &mut TestOrchestrator,
    chat: SearchedChat,
    result: Result<u32, BackgroundError>,
) {
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::PinnedMessageCountLoaded { chat, result },
    ]))
    .unwrap();
}

fn pinned_loaded(
    o: &mut TestOrchestrator,
    chat: SearchedChat,
    offset: &str,
    result: Result<FoundMessagesPage, BackgroundError>,
) {
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::PinnedMessagesLoaded {
            chat,
            offset: offset.to_owned(),
            result,
        },
    ]))
    .unwrap();
}

fn pin_changed(o: &mut TestOrchestrator, chat_id: i64) {
    o.handle_event(AppEvent::ChatUpdateReceived {
        updates: vec![ChatUpdate::PinnedMessagesChanged { chat_id }],
    })
    .unwrap();
}

fn alice_page(ids: &[i64], next_offset: Option<&str>) -> FoundMessagesPage {
    page(
        ids.iter()
            .map(|&id| found_message(found_chat(1, "Alice"), id, None))
            .collect(),
        next_offset,
    )
}

/// Chat 1 is open and its popup lists the pinned messages 40 and 10.
fn popup_with_two_pinned() -> TestOrchestrator {
    let mut o = open_chat();
    press(&mut o, "P");
    pinned_loaded(&mut o, ALICE, "", Ok(alice_page(&[40, 10], None)));
    o
}

fn pinned_ids(o: &TestOrchestrator) -> Vec<i64> {
    let pinned = o.state().pinned_messages().expect("the popup is open");
    pinned.messages().iter().map(|m| m.message_id).collect()
}

fn selected_id(o: &TestOrchestrator) -> Option<i64> {
    o.state().open_chat().selected_message().map(|m| m.id)
}

// ── the pin indicator's count ──

#[test]
fn opening_a_chat_asks_how_many_pinned_messages_it_has() {
    let o = open_chat();

    assert_eq!(o.dispatcher.dispatched_pinned_counts(), vec![ALICE]);
    assert_eq!(o.state().open_chat().pinned_message_count(), None);
}

#[test]
fn opening_a_topic_asks_for_the_pinned_messages_of_that_topic() {
    let o = open_topic();

    assert_eq!(o.dispatcher.dispatched_pinned_counts(), vec![BACKEND]);
}

#[test]
fn opening_a_secret_chat_asks_for_no_count() {
    let o = secret_chat();

    assert!(o.dispatcher.dispatched_pinned_counts().is_empty());
}

#[test]
fn the_count_of_the_open_chat_is_kept() {
    let mut o = open_chat();

    count_loaded(&mut o, ALICE, Ok(3));

    assert_eq!(o.state().open_chat().pinned_message_count(), Some(3));
}

#[test]
fn a_count_of_another_chat_or_topic_is_dropped() {
    let mut o = open_chat();

    count_loaded(&mut o, BACKEND, Ok(3));
    count_loaded(
        &mut o,
        SearchedChat {
            chat_id: 1,
            topic_id: Some(7),
        },
        Ok(4),
    );

    assert_eq!(o.state().open_chat().pinned_message_count(), None);
}

#[test]
fn a_failed_count_leaves_the_known_one() {
    let mut o = open_chat();
    count_loaded(&mut o, ALICE, Ok(3));

    count_loaded(&mut o, ALICE, Err(BackgroundError::new("X")));

    assert_eq!(o.state().open_chat().pinned_message_count(), Some(3));
}

#[test]
fn the_count_is_forgotten_when_another_chat_opens() {
    let mut o = open_chat();
    count_loaded(&mut o, ALICE, Ok(3));

    press(&mut o, "h");
    press(&mut o, "j");
    press(&mut o, "enter");

    assert_eq!(o.state().open_chat().pinned_message_count(), None);
}

#[test]
fn a_pin_or_unpin_in_the_open_chat_counts_again() {
    let mut o = open_chat();

    pin_changed(&mut o, 1);

    assert_eq!(o.dispatcher.dispatched_pinned_counts(), vec![ALICE, ALICE]);
}

#[test]
fn a_pin_or_unpin_in_the_forum_of_the_open_topic_counts_that_topic_again() {
    let mut o = open_topic();

    pin_changed(&mut o, 100);

    assert_eq!(
        o.dispatcher.dispatched_pinned_counts(),
        vec![BACKEND, BACKEND]
    );
}

#[test]
fn several_pin_changes_that_arrive_together_count_once() {
    let mut o = open_chat();

    o.handle_event(AppEvent::ChatUpdateReceived {
        updates: vec![
            ChatUpdate::PinnedMessagesChanged { chat_id: 1 },
            ChatUpdate::PinnedMessagesChanged { chat_id: 1 },
            ChatUpdate::PinnedMessagesChanged { chat_id: 1 },
        ],
    })
    .unwrap();

    assert_eq!(o.dispatcher.dispatched_pinned_counts(), vec![ALICE, ALICE]);
}

#[test]
fn a_pin_or_unpin_in_another_chat_counts_nothing() {
    let mut o = open_chat();

    pin_changed(&mut o, 2);

    assert_eq!(o.dispatcher.dispatched_pinned_counts(), vec![ALICE]);
}

// ── opening the popup ──

#[test]
fn p_opens_a_loading_popup_and_asks_for_the_first_page() {
    let mut o = open_chat();
    count_loaded(&mut o, ALICE, Ok(2));

    press(&mut o, "P");

    let pinned = o.state().pinned_messages().expect("the popup is open");
    assert_eq!(pinned.chat(), ALICE);
    assert_eq!(pinned.topic_name(), None);
    assert!(pinned.is_loading());
    assert_eq!(
        o.dispatcher.dispatched_pinned_messages(),
        vec![(ALICE, String::new())]
    );
}

#[test]
fn p_in_an_open_topic_shows_the_pinned_messages_of_that_topic_under_its_name() {
    let mut o = open_topic();

    press(&mut o, "P");

    let pinned = o.state().pinned_messages().expect("the popup is open");
    assert_eq!(pinned.chat(), BACKEND);
    assert_eq!(pinned.topic_name(), Some("Backend"));
}

#[test]
fn p_in_the_topic_list_opens_nothing() {
    let mut o = open_topic();
    press(&mut o, "h");

    press(&mut o, "P");

    assert!(o.state().pinned_messages().is_none());
    assert!(o.dispatcher.dispatched_pinned_messages().is_empty());
}

#[test]
fn p_in_a_chat_known_to_have_no_pinned_messages_opens_no_popup_and_says_so() {
    let mut o = open_chat();
    count_loaded(&mut o, ALICE, Ok(0));

    press(&mut o, "P");

    assert!(o.state().pinned_messages().is_none());
    assert!(o.dispatcher.dispatched_pinned_messages().is_empty());
    assert_eq!(o.state().active_notification(), Some("No pinned messages"));
}

#[test]
fn p_in_a_secret_chat_opens_no_popup_and_says_why() {
    let mut o = secret_chat();

    press(&mut o, "P");

    assert!(o.state().pinned_messages().is_none());
    assert_eq!(
        o.state().active_notification(),
        Some("Pinned messages are not available in secret chats")
    );
}

// ── loading ──

#[test]
fn the_first_page_fills_the_popup_newest_first() {
    let o = popup_with_two_pinned();

    assert_eq!(pinned_ids(&o), vec![40, 10]);
    assert!(!o.state().pinned_messages().unwrap().is_loading());
}

#[test]
fn an_empty_list_closes_the_popup_and_says_there_are_no_pinned_messages() {
    let mut o = open_chat();
    press(&mut o, "P");

    pinned_loaded(&mut o, ALICE, "", Ok(alice_page(&[], None)));

    assert!(o.state().pinned_messages().is_none());
    assert_eq!(o.state().active_notification(), Some("No pinned messages"));
}

#[test]
fn an_empty_page_that_is_not_the_last_asks_for_the_next_one() {
    let mut o = open_chat();
    press(&mut o, "P");

    pinned_loaded(&mut o, ALICE, "", Ok(alice_page(&[], Some("30"))));

    assert!(o.state().pinned_messages().unwrap().is_loading());
    assert_eq!(
        o.dispatcher.dispatched_pinned_messages(),
        vec![(ALICE, String::new()), (ALICE, "30".to_owned())]
    );
}

#[test]
fn a_failed_load_closes_the_popup_and_says_so() {
    let mut o = open_chat();
    press(&mut o, "P");

    pinned_loaded(&mut o, ALICE, "", Err(BackgroundError::new("X")));

    assert!(o.state().pinned_messages().is_none());
    assert_eq!(
        o.state().active_notification(),
        Some("Could not load pinned messages")
    );
}

#[test]
fn a_page_nobody_waits_for_is_dropped() {
    let mut o = popup_with_two_pinned();

    pinned_loaded(&mut o, ALICE, "", Ok(alice_page(&[5], None)));
    pinned_loaded(&mut o, BACKEND, "", Err(BackgroundError::new("X")));
    press(&mut o, "q");
    pinned_loaded(&mut o, ALICE, "", Ok(alice_page(&[5], None)));

    assert!(o.state().pinned_messages().is_none());
    assert_eq!(o.state().active_notification(), None);
}

#[test]
fn the_list_is_loaded_anew_every_time_the_popup_opens() {
    let mut o = popup_with_two_pinned();
    press(&mut o, "q");

    press(&mut o, "P");

    assert!(pinned_ids(&o).is_empty());
    assert!(o.state().pinned_messages().unwrap().is_loading());
    assert_eq!(o.dispatcher.dispatched_pinned_messages().len(), 2);
}

// ── keys ──

#[test]
fn j_k_and_the_arrows_move_the_selection() {
    let mut o = popup_with_two_pinned();
    let selected = |o: &TestOrchestrator| o.state().pinned_messages().unwrap().selected_index();

    press(&mut o, "j");
    assert_eq!(selected(&o), Some(1));
    press(&mut o, "k");
    assert_eq!(selected(&o), Some(0));
    press(&mut o, "down");
    assert_eq!(selected(&o), Some(1));
    press(&mut o, "up");
    assert_eq!(selected(&o), Some(0));
    assert_eq!(selected_id(&o), Some(50), "the history stays where it was");
}

#[test]
fn reaching_the_last_row_loads_the_next_page() {
    let mut o = open_chat();
    press(&mut o, "P");
    pinned_loaded(&mut o, ALICE, "", Ok(alice_page(&[40, 30], Some("30"))));

    press(&mut o, "j");
    assert_eq!(
        o.dispatcher.dispatched_pinned_messages().last(),
        Some(&(ALICE, "30".to_owned()))
    );

    pinned_loaded(&mut o, ALICE, "30", Ok(alice_page(&[10], None)));
    assert_eq!(pinned_ids(&o), vec![40, 30, 10]);
}

#[test]
fn enter_jumps_to_the_selected_message_and_closes_the_popup() {
    let mut o = popup_with_two_pinned();
    press(&mut o, "j");

    press(&mut o, "enter");

    assert!(o.state().pinned_messages().is_none());
    assert_eq!(selected_id(&o), Some(10));
}

#[test]
fn enter_on_a_message_that_is_not_loaded_loads_the_history_around_it() {
    let mut o = open_chat();
    press(&mut o, "P");
    pinned_loaded(&mut o, ALICE, "", Ok(alice_page(&[900], None)));

    press(&mut o, "enter");

    assert!(o.state().pinned_messages().is_none());
    assert_eq!(
        o.dispatcher.messages_around_dispatches().last(),
        Some(&(1, None, 900))
    );
}

#[test]
fn enter_in_a_topic_jumps_within_that_topic() {
    let mut o = open_topic();
    press(&mut o, "P");
    pinned_loaded(
        &mut o,
        BACKEND,
        "",
        Ok(page(
            vec![found_message(found_forum(100, "Topics"), 10, Some(7))],
            None,
        )),
    );

    press(&mut o, "enter");

    assert_eq!(o.state().open_chat().topic_id(), Some(7));
    assert_eq!(selected_id(&o), Some(10));
}

#[test]
fn enter_while_the_list_is_loading_does_nothing() {
    let mut o = open_chat();
    press(&mut o, "P");

    press(&mut o, "enter");

    assert!(o.state().pinned_messages().is_some());
}

#[test]
fn q_and_esc_close_the_popup_and_leave_the_chat_open() {
    for key in ["q", "esc"] {
        let mut o = popup_with_two_pinned();

        press(&mut o, key);

        assert!(o.state().pinned_messages().is_none());
        assert!(o.state().is_running());
        assert_eq!(o.state().active_pane(), ActivePane::Messages);
    }
}

#[test]
fn other_keys_do_not_reach_the_chat_behind_the_popup() {
    let mut o = popup_with_two_pinned();

    press(&mut o, "i");
    press(&mut o, "G");

    assert!(o.state().pinned_messages().is_some());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
}
