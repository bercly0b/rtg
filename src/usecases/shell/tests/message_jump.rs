use super::global_search::{
    found_chat, found_forum, found_message, messages_found, page, press, searching,
};
use super::*;
use crate::domain::events::ChatUpdate;

fn messages(ids: std::ops::RangeInclusive<i64>) -> Vec<Message> {
    ids.map(|id| message(id, "msg")).collect()
}

fn loaded_ids(o: &TestOrchestrator) -> Vec<i64> {
    o.state()
        .open_chat()
        .messages()
        .iter()
        .map(|m| m.id)
        .collect()
}

fn selected_id(o: &TestOrchestrator) -> Option<i64> {
    o.state().open_chat().selected_message().map(|m| m.id)
}

fn background(o: &mut TestOrchestrator, result: BackgroundTaskResult) {
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![result]))
        .unwrap();
}

pub(super) fn around_loaded(
    o: &mut TestOrchestrator,
    chat_id: i64,
    message_id: i64,
    result: Result<Vec<Message>, BackgroundError>,
) {
    background(
        o,
        BackgroundTaskResult::MessagesAroundLoaded {
            chat_id,
            topic_id: None,
            message_id,
            result,
        },
    );
}

fn newer_loaded(o: &mut TestOrchestrator, from_message_id: i64, newer: Vec<Message>) {
    background(
        o,
        BackgroundTaskResult::NewerMessagesLoaded {
            chat_id: 2,
            topic_id: None,
            from_message_id,
            result: Ok(newer),
        },
    );
}

fn new_message(o: &mut TestOrchestrator, chat_id: i64, id: i64) {
    o.handle_event(AppEvent::ChatUpdateReceived {
        updates: vec![ChatUpdate::NewMessage {
            chat_id,
            message: Box::new(message(id, "new")),
        }],
    })
    .unwrap();
}

/// Global search found `message_id` in chat 2 (or in a topic of forum 60)
/// and the user pressed Enter on it.
pub(super) fn jump_started(
    chat: crate::domain::global_search_state::FoundChat,
    message_id: i64,
    topic_id: Option<i32>,
) -> TestOrchestrator {
    let mut o = searching("hi");
    messages_found(
        &mut o,
        "hi",
        "",
        Ok(page(vec![found_message(chat, message_id, topic_id)], None)),
    );
    press(&mut o, "enter");
    o
}

/// Chat 2 opened by a message jump on message 500, with 476..=524 loaded.
fn jumped() -> TestOrchestrator {
    let mut o = jump_started(found_chat(2, "Bob"), 500, None);
    around_loaded(&mut o, 2, 500, Ok(messages(476..=524)));
    o
}

/// As [`jumped`], after the newer page asked right after the jump brought
/// 525..=574: the window is 476..=574 and no load is in flight.
fn jumped_with_newer_page() -> TestOrchestrator {
    let mut o = jumped();
    newer_loaded(&mut o, 524, messages(525..=574));
    o
}

// ── starting a message jump ──

#[test]
fn enter_on_a_found_message_loads_the_history_around_it() {
    let o = jump_started(found_chat(2, "Bob"), 500, None);

    assert!(o.state().global_search().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().open_chat().chat_id(), Some(2));
    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Loading);
    assert_eq!(
        o.dispatcher.messages_around_dispatches(),
        vec![(2, None, 500)]
    );
    assert_eq!(o.dispatcher.messages_dispatch_count(), 0);
    assert_eq!(o.dispatcher.last_open_chat(), Some(2));
}

#[test]
fn the_loaded_window_opens_on_the_jump_target() {
    let o = jumped();

    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Ready);
    assert_eq!(loaded_ids(&o), (476..=524).collect::<Vec<_>>());
    assert_eq!(selected_id(&o), Some(500));
    assert!(!o.state().open_chat().at_latest());
}

#[test]
fn everything_loaded_by_a_jump_is_marked_as_read() {
    let o = jumped();

    assert_eq!(
        o.dispatcher.last_mark_as_read(),
        Some((2, (476..=524).collect()))
    );
}

#[test]
fn a_jump_window_is_not_written_to_the_message_cache() {
    let o = jumped();

    assert!(!o.state().message_cache().has_messages(2));
}

#[test]
fn a_jump_does_not_show_cached_latest_messages() {
    let mut o = searching("hi");
    o.state_mut()
        .message_cache_mut()
        .put(2, messages(900..=950), true);
    messages_found(
        &mut o,
        "hi",
        "",
        Ok(page(
            vec![found_message(found_chat(2, "Bob"), 500, None)],
            None,
        )),
    );

    press(&mut o, "enter");

    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Loading);
    assert!(o.state().open_chat().messages().is_empty());
}

#[test]
fn a_jump_to_a_loaded_message_only_moves_the_selection() {
    let mut o =
        orchestrator_with_open_chat(vec![chat(1, "Alice"), chat(2, "Bob")], 1, messages(1..=50));
    press(&mut o, "h");
    press(&mut o, "s");
    press(&mut o, "x");
    messages_found(
        &mut o,
        "x",
        "",
        Ok(page(
            vec![found_message(found_chat(1, "Alice"), 20, None)],
            None,
        )),
    );

    press(&mut o, "enter");

    assert!(o.dispatcher.messages_around_dispatches().is_empty());
    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Ready);
    assert_eq!(selected_id(&o), Some(20));
    assert_eq!(loaded_ids(&o), (1..=50).collect::<Vec<_>>());
    assert!(o.state().open_chat().at_latest());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
}

#[test]
fn a_jump_into_a_forum_topic_loads_the_topic_history_around_the_target() {
    let mut o = jump_started(found_forum(60, "Forum"), 500, Some(5));

    assert_eq!(o.state().open_chat().topic_id(), Some(5));
    assert_eq!(
        o.dispatcher.messages_around_dispatches(),
        vec![(60, Some(5), 500)]
    );
    assert_eq!(o.dispatcher.last_forum_topics_chat_id(), Some(60));

    background(
        &mut o,
        BackgroundTaskResult::MessagesAroundLoaded {
            chat_id: 60,
            topic_id: Some(5),
            message_id: 500,
            result: Ok(messages(490..=510)),
        },
    );

    assert_eq!(selected_id(&o), Some(500));
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
}

// ── a target that cannot be shown ──

#[test]
fn a_missing_jump_target_opens_the_latest_messages_with_a_notice() {
    let mut o = jump_started(found_chat(2, "Bob"), 500, None);

    around_loaded(&mut o, 2, 500, Ok(messages(510..=530)));

    assert_eq!(o.state().active_notification(), Some("Message not found"));
    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Loading);
    assert_eq!(o.dispatcher.last_load_messages(), Some((2, None)));

    inject_messages(&mut o, 2, messages(900..=950));

    assert_eq!(selected_id(&o), Some(950));
    assert!(o.state().open_chat().at_latest());
}

#[test]
fn a_failed_jump_load_shows_the_error_state() {
    let mut o = jump_started(found_chat(2, "Bob"), 500, None);

    around_loaded(&mut o, 2, 500, Err(BackgroundError::new("TEST_ERROR")));

    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Error);
}

#[test]
fn latest_messages_loaded_before_a_jump_do_not_replace_its_window() {
    let mut o = jump_started(found_chat(2, "Bob"), 500, None);

    inject_messages(&mut o, 2, messages(900..=950));
    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Loading);

    around_loaded(&mut o, 2, 500, Ok(messages(476..=524)));
    inject_messages(&mut o, 2, messages(900..=950));

    assert_eq!(loaded_ids(&o), (476..=524).collect::<Vec<_>>());
}

// ── loading in both directions ──

#[test]
fn a_jump_asks_for_a_newer_page_at_once() {
    let o = jumped();

    assert_eq!(
        o.dispatcher.newer_messages_dispatches(),
        vec![(2, None, 524)]
    );
}

#[test]
fn newer_messages_extend_the_window_and_are_marked_as_read() {
    let o = jumped_with_newer_page();

    assert_eq!(loaded_ids(&o), (476..=574).collect::<Vec<_>>());
    assert_eq!(selected_id(&o), Some(500));
    assert_eq!(
        o.dispatcher.last_mark_as_read(),
        Some((2, (525..=574).collect()))
    );
    assert!(!o.state().open_chat().at_latest());
}

#[test]
fn moving_down_near_the_end_of_the_window_loads_newer_messages() {
    let mut o = jumped_with_newer_page();

    for _ in 0..70 {
        press(&mut o, "j");
    }

    assert_eq!(
        o.dispatcher.newer_messages_dispatches(),
        vec![(2, None, 524), (2, None, 574)]
    );
    assert_eq!(o.state().active_notification(), None);
}

#[test]
fn an_empty_newer_page_means_the_window_reached_the_latest_messages() {
    let mut o = jumped();

    newer_loaded(&mut o, 524, vec![]);

    assert!(o.state().open_chat().at_latest());
    press(&mut o, "2");
    press(&mut o, "5");
    press(&mut o, "j");
    assert_eq!(selected_id(&o), Some(524));
    assert_eq!(o.state().active_notification(), None);
    press(&mut o, "j");
    assert_eq!(o.state().active_notification(), Some("End of messages"));
}

#[test]
fn a_newer_page_asked_from_a_replaced_history_is_dropped() {
    let mut o = jumped();

    newer_loaded(&mut o, 400, messages(401..=450));

    assert_eq!(loaded_ids(&o), (476..=524).collect::<Vec<_>>());
}

#[test]
fn pressing_5k_moves_up_five_messages() {
    let mut o = jumped();
    assert_eq!(selected_id(&o), Some(500));

    press(&mut o, "5");
    press(&mut o, "k");

    assert_eq!(selected_id(&o), Some(495));
}

#[test]
fn moving_up_in_a_jump_window_loads_older_messages() {
    let mut o = jumped();

    for _ in 0..20 {
        press(&mut o, "k");
    }

    assert_eq!(o.dispatcher.last_older_messages(), Some((2, 476)));
}

// ── a window away from the latest messages ──

#[test]
fn a_new_message_refreshes_the_window_around_the_selection() {
    let mut o = jumped();

    new_message(&mut o, 2, 999);

    assert_eq!(
        o.dispatcher.messages_around_dispatches().last(),
        Some(&(2, None, 500))
    );
    assert_eq!(o.dispatcher.messages_dispatch_count(), 0);

    let mut window = messages(476..=524);
    window[30].text = "edited".to_owned();
    around_loaded(&mut o, 2, 500, Ok(window));

    assert_eq!(loaded_ids(&o), (476..=524).collect::<Vec<_>>());
    assert_eq!(o.state().open_chat().messages()[30].text, "edited");
    assert_eq!(selected_id(&o), Some(500));
    assert!(!o.state().open_chat().at_latest());
}

#[test]
fn shift_g_reloads_the_latest_messages() {
    let mut o = jumped();

    press(&mut o, "G");

    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Loading);
    assert_eq!(o.dispatcher.last_load_messages(), Some((2, None)));

    inject_messages(&mut o, 2, messages(900..=950));

    assert_eq!(selected_id(&o), Some(950));
    assert!(o.state().open_chat().at_latest());
}

#[test]
fn a_window_refresh_that_lands_after_shift_g_is_dropped() {
    let mut o = jumped();
    new_message(&mut o, 2, 999);
    press(&mut o, "G");
    inject_messages(&mut o, 2, messages(900..=950));

    around_loaded(&mut o, 2, 500, Ok(messages(476..=524)));

    assert_eq!(loaded_ids(&o), (900..=950).collect::<Vec<_>>());
}

#[test]
fn sending_a_message_returns_to_the_latest_messages() {
    let mut o = jumped();
    press(&mut o, "i");
    press(&mut o, "y");

    press(&mut o, "enter");

    let open = o.state().open_chat();
    assert!(open.at_latest());
    assert_eq!(open.messages().len(), 1);
    assert_eq!(open.messages()[0].text, "y");
    assert_eq!(o.dispatcher.last_load_messages(), Some((2, None)));
    assert_eq!(o.dispatcher.send_dispatch_count(), 1);
}

#[test]
fn reopening_the_chat_while_a_jump_is_loading_shows_the_latest_messages() {
    let mut o = jump_started(found_chat(2, "Bob"), 500, None);
    press(&mut o, "h");
    press(&mut o, "j");

    press(&mut o, "enter");

    assert_eq!(o.dispatcher.last_load_messages(), Some((2, None)));
    around_loaded(&mut o, 2, 500, Ok(messages(476..=524)));
    assert!(o.state().open_chat().at_latest());
}

#[test]
fn reopening_the_chat_from_the_chat_list_shows_the_latest_messages() {
    let mut o = jumped();
    press(&mut o, "h");

    press(&mut o, "enter");

    assert_eq!(o.dispatcher.last_load_messages(), Some((2, None)));
    inject_messages(&mut o, 2, messages(900..=950));
    assert_eq!(selected_id(&o), Some(950));
    assert!(o.state().open_chat().at_latest());
}

// ── a chat at its latest messages ──

#[test]
fn a_new_message_keeps_loaded_older_pages_and_the_selection() {
    let mut o = orchestrator_with_open_chat(vec![chat(1, "Alice")], 1, messages(51..=100));
    for _ in 0..47 {
        press(&mut o, "k");
    }
    background(
        &mut o,
        BackgroundTaskResult::OlderMessagesLoaded {
            chat_id: 1,
            topic_id: None,
            from_message_id: 51,
            result: Ok(messages(1..=50)),
        },
    );
    assert_eq!(selected_id(&o), Some(53));

    new_message(&mut o, 1, 101);
    inject_messages(&mut o, 1, messages(52..=101));

    assert_eq!(loaded_ids(&o), (1..=101).collect::<Vec<_>>());
    assert_eq!(selected_id(&o), Some(53));
}

#[test]
fn an_older_page_asked_from_a_replaced_history_is_dropped() {
    let mut o = jumped();

    background(
        &mut o,
        BackgroundTaskResult::OlderMessagesLoaded {
            chat_id: 2,
            topic_id: None,
            from_message_id: 900,
            result: Ok(messages(850..=899)),
        },
    );

    assert_eq!(loaded_ids(&o), (476..=524).collect::<Vec<_>>());
}
