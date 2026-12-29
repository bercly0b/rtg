//! `gd` in the messages panel: a message jump to the message a reply answers
//! or to the original of a forwarded message.

use super::global_search::{found_chat, found_forum, found_message, press};
use super::*;
use crate::{
    domain::{
        global_search_state::FoundMessage,
        message::{ForwardInfo, MessageLocation, ReplyInfo},
    },
    usecases::background::MESSAGE_NOT_FOUND,
};

fn at(chat_id: i64, message_id: i64) -> MessageLocation {
    MessageLocation {
        chat_id,
        message_id,
    }
}

fn reply(id: i64, target: Option<MessageLocation>) -> Message {
    let mut msg = message(id, "reply");
    msg.reply_to = Some(ReplyInfo {
        sender_name: "Bob".to_owned(),
        text: "original".to_owned(),
        is_outgoing: false,
        target,
    });
    msg
}

fn forward(id: i64, origin: Option<MessageLocation>) -> Message {
    let mut msg = message(id, "forwarded");
    msg.forward_info = Some(ForwardInfo {
        sender_name: "News".to_owned(),
        sender: None,
        origin,
    });
    msg
}

fn gd(o: &mut TestOrchestrator) {
    press(o, "g");
    press(o, "d");
}

fn located(
    o: &mut TestOrchestrator,
    location: MessageLocation,
    result: Result<FoundMessage, BackgroundError>,
) {
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::MessageLocated { location, result },
    ]))
    .unwrap();
}

fn selected_id(o: &TestOrchestrator) -> Option<i64> {
    o.state().open_chat().selected_message().map(|m| m.id)
}

/// Chat 1 is open on `messages`, the last of them selected, and `gd` was
/// pressed.
fn after_gd(messages: Vec<Message>) -> TestOrchestrator {
    let mut o = orchestrator_with_open_chat(vec![chat(1, "Alice"), chat(2, "Bob")], 1, messages);
    gd(&mut o);
    o
}

/// Topic 7 of forum 100 is open on `messages`, and `gd` was pressed.
fn after_gd_in_a_topic(messages: Vec<Message>) -> TestOrchestrator {
    let mut o = orchestrator_with_chats(vec![forum_chat(100, "Forum"), chat(2, "Bob")]);
    press(&mut o, "enter");
    inject_forum_topics(
        &mut o,
        100,
        vec![
            topic(100, 7, "Backend", 2000),
            topic(100, 8, "Design", 1000),
        ],
    );
    press(&mut o, "enter");
    inject_topic_messages(&mut o, 100, Some(7), messages);
    gd(&mut o);
    o
}

// ── where the jump leads ──

#[test]
fn gd_on_a_reply_selects_the_loaded_message_it_answers() {
    let o = after_gd(vec![
        message(10, "original"),
        message(11, "other"),
        reply(12, Some(at(1, 10))),
    ]);

    assert_eq!(selected_id(&o), Some(10));
    assert!(o.dispatcher.dispatched_message_lookups().is_empty());
    assert!(o.dispatcher.messages_around_dispatches().is_empty());
    assert_eq!(o.state().active_notification(), None);
}

#[test]
fn gd_on_a_reply_to_a_message_that_is_not_loaded_looks_it_up() {
    let o = after_gd(vec![message(11, "other"), reply(12, Some(at(1, 5)))]);

    assert_eq!(o.dispatcher.dispatched_message_lookups(), vec![at(1, 5)]);
    assert_eq!(selected_id(&o), Some(12));
    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Ready);
}

#[test]
fn a_found_target_of_the_open_chat_loads_the_history_around_it() {
    let mut o = after_gd(vec![reply(12, Some(at(1, 5)))]);

    located(
        &mut o,
        at(1, 5),
        Ok(found_message(found_chat(1, "Alice"), 5, None)),
    );

    assert_eq!(o.state().open_chat().chat_id(), Some(1));
    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Loading);
    assert_eq!(
        o.dispatcher.messages_around_dispatches(),
        vec![(1, None, 5)]
    );
}

#[test]
fn gd_on_a_forwarded_message_opens_the_chat_of_its_original_on_it() {
    let mut o = after_gd(vec![forward(12, Some(at(9, 5)))]);
    assert_eq!(o.dispatcher.dispatched_message_lookups(), vec![at(9, 5)]);

    located(
        &mut o,
        at(9, 5),
        Ok(found_message(found_chat(9, "News"), 5, None)),
    );

    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().open_chat().chat_id(), Some(9));
    assert_eq!(o.state().open_chat().chat_title(), "News");
    assert_eq!(
        o.dispatcher.messages_around_dispatches(),
        vec![(9, None, 5)]
    );
    assert_eq!(o.dispatcher.last_open_chat(), Some(9));
}

#[test]
fn gd_on_a_forwarded_reply_goes_to_the_message_it_answers() {
    let mut msg = reply(12, Some(at(1, 10)));
    msg.forward_info = forward(12, Some(at(9, 5))).forward_info;

    let o = after_gd(vec![message(10, "original"), msg]);

    assert_eq!(selected_id(&o), Some(10));
    assert!(o.dispatcher.dispatched_message_lookups().is_empty());
}

// ── forums ──

#[test]
fn a_target_in_another_topic_of_the_same_forum_opens_that_topic_on_it() {
    let mut o = after_gd_in_a_topic(vec![reply(12, Some(at(100, 5)))]);
    let topic_loads = o.dispatcher.forum_topics_dispatch_count();

    located(
        &mut o,
        at(100, 5),
        Ok(found_message(found_forum(100, "Forum"), 5, Some(8))),
    );

    assert_eq!(o.state().open_chat().topic_id(), Some(8));
    assert_eq!(o.state().open_chat().chat_title(), "Design");
    assert_eq!(o.state().open_chat().forum_title(), Some("Forum"));
    assert_eq!(
        o.dispatcher.messages_around_dispatches(),
        vec![(100, Some(8), 5)]
    );
    assert_eq!(o.dispatcher.forum_topics_dispatch_count(), topic_loads);
}

#[test]
fn a_target_outside_the_forum_leaves_the_forum() {
    let mut o = after_gd_in_a_topic(vec![forward(12, Some(at(2, 5)))]);

    located(
        &mut o,
        at(2, 5),
        Ok(found_message(found_chat(2, "Bob"), 5, None)),
    );

    assert!(o.state().forum_topic_list().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().open_chat().chat_id(), Some(2));
    assert_eq!(o.state().open_chat().topic_id(), None);
    assert_eq!(
        o.dispatcher.messages_around_dispatches(),
        vec![(2, None, 5)]
    );
}

// ── when the jump is not possible ──

#[test]
fn gd_on_a_message_that_is_neither_a_reply_nor_a_forward_says_so() {
    let o = after_gd(vec![message(12, "plain")]);

    assert_eq!(
        o.state().active_notification(),
        Some("Not a reply or a forwarded message")
    );
    assert!(o.dispatcher.dispatched_message_lookups().is_empty());
}

#[test]
fn gd_on_a_forward_telegram_names_no_original_for_says_it_is_unavailable() {
    let o = after_gd(vec![forward(12, None)]);

    assert_eq!(o.state().active_notification(), Some("Message unavailable"));
    assert!(o.dispatcher.dispatched_message_lookups().is_empty());
}

#[test]
fn gd_on_a_reply_to_a_message_telegram_does_not_reveal_says_it_is_unavailable() {
    let o = after_gd(vec![reply(12, None)]);

    assert_eq!(o.state().active_notification(), Some("Message unavailable"));
}

#[test]
fn a_target_that_is_gone_keeps_the_selection_and_says_it_is_not_found() {
    let mut o = after_gd(vec![message(11, "other"), reply(12, Some(at(1, 5)))]);

    located(
        &mut o,
        at(1, 5),
        Err(BackgroundError::new(MESSAGE_NOT_FOUND)),
    );

    assert_eq!(o.state().active_notification(), Some("Message not found"));
    assert_eq!(selected_id(&o), Some(12));
    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Ready);
    assert!(o.dispatcher.messages_around_dispatches().is_empty());
}

#[test]
fn a_target_in_a_chat_that_cannot_be_reached_says_it_is_unavailable() {
    let mut o = after_gd(vec![forward(12, Some(at(9, 5)))]);

    located(
        &mut o,
        at(9, 5),
        Err(BackgroundError::new("MESSAGE_UNAVAILABLE")),
    );

    assert_eq!(o.state().active_notification(), Some("Message unavailable"));
    assert_eq!(o.state().open_chat().chat_id(), Some(1));
    assert_eq!(selected_id(&o), Some(12));
}

// ── answers that come late ──

#[test]
fn a_target_found_after_the_user_left_the_chat_is_not_opened() {
    let mut o = after_gd(vec![forward(12, Some(at(9, 5)))]);
    press(&mut o, "h");

    located(
        &mut o,
        at(9, 5),
        Ok(found_message(found_chat(9, "News"), 5, None)),
    );

    assert_eq!(o.state().active_pane(), ActivePane::ChatList);
    assert_eq!(o.state().open_chat().chat_id(), Some(1));
    assert!(o.dispatcher.messages_around_dispatches().is_empty());
}

#[test]
fn a_target_found_after_the_selection_moved_on_is_not_opened() {
    let mut o = after_gd(vec![message(11, "other"), forward(12, Some(at(9, 5)))]);
    press(&mut o, "k");

    located(
        &mut o,
        at(9, 5),
        Ok(found_message(found_chat(9, "News"), 5, None)),
    );

    assert_eq!(o.state().open_chat().chat_id(), Some(1));
    assert_eq!(selected_id(&o), Some(11));
}

#[test]
fn a_jump_that_needs_no_lookup_drops_the_lookup_in_flight() {
    let mut o = after_gd(vec![
        message(10, "original"),
        reply(11, Some(at(1, 10))),
        forward(12, Some(at(9, 5))),
    ]);
    press(&mut o, "k");
    gd(&mut o);
    assert_eq!(selected_id(&o), Some(10));
    press(&mut o, "j");
    press(&mut o, "j");

    located(
        &mut o,
        at(9, 5),
        Ok(found_message(found_chat(9, "News"), 5, None)),
    );

    assert_eq!(o.state().open_chat().chat_id(), Some(1));
    assert_eq!(selected_id(&o), Some(12));
}

#[test]
fn only_the_target_asked_for_last_is_opened() {
    let mut o = after_gd(vec![
        forward(11, Some(at(8, 3))),
        forward(12, Some(at(9, 5))),
    ]);
    press(&mut o, "k");
    gd(&mut o);

    located(
        &mut o,
        at(9, 5),
        Ok(found_message(found_chat(9, "News"), 5, None)),
    );

    assert_eq!(o.state().open_chat().chat_id(), Some(1));

    located(
        &mut o,
        at(8, 3),
        Ok(found_message(found_chat(8, "Other"), 3, None)),
    );

    assert_eq!(o.state().open_chat().chat_id(), Some(8));
}
