use super::*;
use crate::domain::{
    message::{ForwardInfo, MessageLocation, MessageStatus},
    message_input_state::{ForwardContext, OutgoingForward},
};

const SOURCE: MessageLocation = MessageLocation {
    chat_id: 1,
    message_id: 10,
};

fn press(o: &mut TestOrchestrator, key: &str) {
    o.handle_event(AppEvent::InputKey(KeyInput::new(key, false)))
        .unwrap();
}

fn type_text(o: &mut TestOrchestrator, text: &str) {
    for ch in text.chars() {
        press(o, &ch.to_string());
    }
}

fn forwardability_checked(o: &mut TestOrchestrator, result: Result<bool, BackgroundError>) {
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::ForwardabilityChecked {
            message: SOURCE,
            result,
        },
    ]))
    .unwrap();
}

fn source_forward() -> ForwardContext {
    ForwardContext {
        chat_id: SOURCE.chat_id,
        message: message(SOURCE.message_id, "Hello"),
    }
}

/// Chat 1 is open on message 10, with `others` after it in the chat list.
fn reading_chat_1(others: Vec<ChatSummary>) -> TestOrchestrator {
    let mut chats = vec![chat(1, "Alice")];
    chats.extend(others);
    orchestrator_with_open_chat(chats, 1, vec![message(SOURCE.message_id, "Hello")])
}

/// Message 10 of chat 1 is prepared for forwarding and the focus is in the
/// chat list, on chat 1.
fn choosing_a_chat(others: Vec<ChatSummary>) -> TestOrchestrator {
    let mut o = reading_chat_1(others);
    press(&mut o, "f");
    forwardability_checked(&mut o, Ok(true));
    o
}

/// The forwarding of message 10 is prepared at the input of the open chat 2.
fn forwarding_into_chat_2() -> TestOrchestrator {
    let mut o = choosing_a_chat(vec![chat(2, "Bob")]);
    press(&mut o, "j");
    press(&mut o, "enter");
    inject_messages(&mut o, 2, vec![message(20, "Earlier")]);
    o
}

/// The forwarding dispatched last, answered with `result`.
fn forward_ended(
    o: &mut TestOrchestrator,
    comment_sent: bool,
    result: Result<(), BackgroundError>,
) {
    let (chat_id, topic_id, forward) = o
        .dispatcher
        .dispatched_forwards()
        .pop()
        .expect("a forwarding should be dispatched");
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::MessageForwarded {
            chat_id,
            topic_id,
            forward: Box::new(forward),
            comment_sent,
            result,
        },
    ]))
    .unwrap();
}

fn message_texts(o: &TestOrchestrator) -> Vec<&str> {
    let messages = o.state().open_chat().messages();
    messages.iter().map(|m| m.text.as_str()).collect()
}

// ── preparing a forwarding ──

#[test]
fn f_asks_telegram_whether_the_selected_message_can_be_forwarded() {
    let mut o = reading_chat_1(vec![]);

    press(&mut o, "f");

    assert_eq!(o.dispatcher.dispatched_forward_checks(), vec![SOURCE]);
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert!(o.state().message_input().forward().is_none());
}

#[test]
fn a_forwardable_message_is_prepared_and_the_focus_goes_to_the_chat_list() {
    let o = choosing_a_chat(vec![]);

    assert_eq!(o.state().message_input().forward(), Some(&source_forward()));
    assert_eq!(o.state().active_pane(), ActivePane::ChatList);
    assert_eq!(
        o.state().active_notification(),
        Some("Choose a chat to forward to")
    );
    assert_eq!(o.dispatcher.last_close_chat(), Some(1));
}

#[test]
fn a_message_that_cannot_be_forwarded_says_so_and_keeps_the_focus() {
    let mut o = reading_chat_1(vec![]);
    press(&mut o, "f");

    forwardability_checked(&mut o, Ok(false));

    assert_eq!(
        o.state().active_notification(),
        Some("Message cannot be forwarded")
    );
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert!(o.state().message_input().forward().is_none());
}

#[test]
fn a_failed_check_says_the_message_is_unavailable() {
    let mut o = reading_chat_1(vec![]);
    press(&mut o, "f");

    forwardability_checked(&mut o, Err(BackgroundError::new("MESSAGE_UNAVAILABLE")));

    assert_eq!(o.state().active_notification(), Some("Message unavailable"));
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert!(o.state().message_input().forward().is_none());
}

#[test]
fn a_message_that_is_still_being_sent_is_not_checked() {
    let mut o = reading_chat_1(vec![]);
    press(&mut o, "i");
    type_text(&mut o, "new");
    press(&mut o, "enter");
    press(&mut o, "esc");

    press(&mut o, "f");

    assert_eq!(
        o.state().active_notification(),
        Some("Message is not sent yet")
    );
    assert!(o.dispatcher.dispatched_forward_checks().is_empty());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
}

#[test]
fn an_answer_about_a_message_the_user_has_left_is_dropped() {
    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Alice")],
        1,
        vec![message(9, "Before"), message(SOURCE.message_id, "Hello")],
    );
    press(&mut o, "f");
    press(&mut o, "k");

    forwardability_checked(&mut o, Ok(true));

    assert!(o.state().message_input().forward().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
}

#[test]
fn f_in_a_forum_topic_returns_to_its_topic_list() {
    let mut o = orchestrator_with_chats(vec![forum_chat(1, "Topics")]);
    press(&mut o, "enter");
    inject_forum_topics(&mut o, 1, vec![topic(1, 7, "Backend", 1000)]);
    press(&mut o, "enter");
    inject_messages(&mut o, 1, vec![message(SOURCE.message_id, "Hello")]);

    press(&mut o, "f");
    forwardability_checked(&mut o, Ok(true));

    assert_eq!(o.state().active_pane(), ActivePane::ChatList);
    assert!(o.state().forum_topic_list().is_some());
    assert!(o.state().message_input().forward().is_some());
}

// ── choosing the chat ──

#[test]
fn opening_a_chat_takes_the_focus_into_the_input_and_sends_nothing() {
    let o = forwarding_into_chat_2();

    assert_eq!(o.state().open_chat().chat_id(), Some(2));
    assert_eq!(o.state().active_pane(), ActivePane::MessageInput);
    assert_eq!(o.state().message_input().forward(), Some(&source_forward()));
    assert!(o.dispatcher.dispatched_forwards().is_empty());
}

#[test]
fn the_chat_the_message_lies_in_can_be_chosen() {
    let mut o = choosing_a_chat(vec![]);

    press(&mut o, "enter");

    assert_eq!(o.state().open_chat().chat_id(), Some(1));
    assert_eq!(o.state().active_pane(), ActivePane::MessageInput);
}

#[test]
fn a_chat_found_by_global_search_can_be_chosen() {
    let mut o = choosing_a_chat(vec![chat(2, "Bob")]);
    press(&mut o, "s");
    type_text(&mut o, "bo");
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::ChatsFound {
            query: "bo".to_owned(),
            scope: crate::domain::global_search_state::ChatScope::Known,
            result: Ok(vec![global_search::found_chat(2, "Bob")]),
        },
    ]))
    .unwrap();

    press(&mut o, "enter");

    assert_eq!(o.state().open_chat().chat_id(), Some(2));
    assert_eq!(o.state().active_pane(), ActivePane::MessageInput);
}

#[test]
fn a_channel_says_it_is_read_only_and_the_forwarding_stays() {
    let mut o = choosing_a_chat(vec![channel_chat(2, "News")]);
    press(&mut o, "j");

    press(&mut o, "enter");

    assert_eq!(
        o.state().active_notification(),
        Some("Channel is read-only")
    );
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().message_input().forward(), Some(&source_forward()));
}

#[test]
fn a_closed_topic_says_so_and_the_forwarding_stays() {
    let mut o = choosing_a_chat(vec![forum_chat(100, "Topics")]);
    press(&mut o, "j");
    press(&mut o, "enter");
    let mut closed = topic(100, 7, "Backend", 1000);
    closed.is_closed = true;
    inject_forum_topics(&mut o, 100, vec![closed]);

    press(&mut o, "enter");

    assert_eq!(o.state().active_notification(), Some("Topic is closed"));
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().message_input().forward(), Some(&source_forward()));
}

#[test]
fn a_forwarding_into_a_forum_goes_into_the_chosen_topic() {
    let mut o = choosing_a_chat(vec![forum_chat(100, "Topics")]);
    press(&mut o, "j");
    press(&mut o, "enter");
    assert_eq!(o.state().active_pane(), ActivePane::ChatList);
    inject_forum_topics(&mut o, 100, vec![topic(100, 7, "Backend", 1000)]);
    press(&mut o, "enter");
    assert_eq!(o.state().active_pane(), ActivePane::MessageInput);

    press(&mut o, "enter");

    let forwards = o.dispatcher.dispatched_forwards();
    assert_eq!(forwards.len(), 1);
    assert_eq!((forwards[0].0, forwards[0].1), (100, Some(7)));
}

#[test]
fn a_reply_replaces_the_prepared_forwarding() {
    let mut o = choosing_a_chat(vec![channel_chat(2, "News")]);
    press(&mut o, "j");
    press(&mut o, "enter");
    inject_messages(&mut o, 2, vec![message(20, "Post")]);

    press(&mut o, "r");

    assert!(o.state().message_input().forward().is_none());
    assert!(o.state().message_input().reply_to().is_some());
}

#[test]
fn esc_in_the_chat_list_drops_the_forwarding_and_says_so() {
    let mut o = choosing_a_chat(vec![chat(2, "Bob")]);

    press(&mut o, "esc");

    assert!(o.state().message_input().forward().is_none());
    assert_eq!(
        o.state().active_notification(),
        Some("Forwarding cancelled")
    );
    assert_eq!(o.state().active_pane(), ActivePane::ChatList);
}

#[test]
fn esc_in_the_topic_list_drops_the_forwarding() {
    let mut o = orchestrator_with_chats(vec![forum_chat(1, "Topics")]);
    press(&mut o, "enter");
    inject_forum_topics(&mut o, 1, vec![topic(1, 7, "Backend", 1000)]);
    press(&mut o, "enter");
    inject_messages(&mut o, 1, vec![message(SOURCE.message_id, "Hello")]);
    press(&mut o, "f");
    forwardability_checked(&mut o, Ok(true));

    press(&mut o, "esc");

    assert!(o.state().message_input().forward().is_none());
    assert!(o.state().forum_topic_list().is_some());
}

#[test]
fn esc_in_the_chat_list_without_a_forwarding_says_nothing() {
    let mut o = orchestrator_with_chats(vec![chat(1, "Alice")]);

    press(&mut o, "esc");

    assert_eq!(o.state().active_notification(), None);
}

#[test]
fn esc_in_the_input_drops_the_forwarding_and_keeps_the_text() {
    let mut o = forwarding_into_chat_2();
    type_text(&mut o, "Look");

    press(&mut o, "esc");

    assert!(o.state().message_input().forward().is_none());
    assert_eq!(o.state().message_input().text(), "Look");
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
}

// ── sending ──

#[test]
fn enter_with_an_empty_input_sends_only_the_forwarding() {
    let mut o = forwarding_into_chat_2();

    press(&mut o, "enter");

    let pending = o.state().open_chat().messages().last().unwrap().clone();
    assert_eq!(
        o.dispatcher.dispatched_forwards(),
        vec![(
            2,
            None,
            OutgoingForward {
                pending_id: pending.id,
                forward: source_forward(),
                comment: None,
            }
        )]
    );
    assert_eq!(o.dispatcher.send_dispatch_count(), 0);
    assert!(o.state().message_input().forward().is_none());
}

#[test]
fn a_forwarding_without_a_comment_returns_the_focus_to_the_messages() {
    let mut o = forwarding_into_chat_2();

    press(&mut o, "enter");

    assert_eq!(o.state().active_pane(), ActivePane::Messages);
}

#[test]
fn a_forwarding_with_a_comment_keeps_the_focus_in_the_input() {
    let mut o = forwarding_into_chat_2();
    type_text(&mut o, "Look");

    press(&mut o, "enter");

    assert_eq!(o.state().active_pane(), ActivePane::MessageInput);
}

#[test]
fn the_forwarded_message_shows_up_at_once_as_being_sent() {
    let mut o = forwarding_into_chat_2();

    press(&mut o, "enter");

    assert_eq!(message_texts(&o), vec!["Earlier", "Hello"]);
    let pending = o.state().open_chat().messages().last().unwrap();
    assert_eq!(pending.status, MessageStatus::Sending);
    assert_eq!(
        pending.forward_info,
        Some(ForwardInfo {
            sender_name: "User".to_owned(),
            sender: None,
            origin: None,
        })
    );
}

#[test]
fn text_in_the_input_goes_first_as_a_message_of_its_own() {
    let mut o = forwarding_into_chat_2();
    type_text(&mut o, "Look");

    press(&mut o, "enter");

    assert_eq!(message_texts(&o), vec!["Earlier", "Look", "Hello"]);
    let messages = o.state().open_chat().messages();
    assert_eq!(messages[1].forward_info, None);
    let (_, _, forward) = o.dispatcher.dispatched_forwards().pop().unwrap();
    assert_eq!(
        forward.comment,
        Some(OutgoingMessage {
            pending_id: messages[1].id,
            text: "Look".to_owned(),
            reply_to: None,
        })
    );
    assert_eq!(forward.pending_id, messages[2].id);
    assert_eq!(o.dispatcher.send_dispatch_count(), 0);
    assert_eq!(o.state().message_input().text(), "");
}

#[test]
fn a_sent_forwarding_leaves_the_input_empty() {
    let mut o = forwarding_into_chat_2();
    press(&mut o, "enter");

    forward_ended(&mut o, false, Ok(()));

    assert!(o.state().message_input().forward().is_none());
    assert_eq!(message_texts(&o), vec!["Earlier", "Hello"]);
}

// ── a failed forwarding ──

#[test]
fn a_failed_forwarding_returns_to_the_input_with_its_comment() {
    let mut o = forwarding_into_chat_2();
    type_text(&mut o, "Look");
    press(&mut o, "enter");

    forward_ended(&mut o, false, Err(BackgroundError::new("SEND_UNAVAILABLE")));

    assert_eq!(message_texts(&o), vec!["Earlier"]);
    assert_eq!(o.state().message_input().forward(), Some(&source_forward()));
    assert_eq!(o.state().message_input().text(), "Look");
    assert_eq!(
        o.state().active_notification(),
        Some("Failed to forward the message")
    );
}

#[test]
fn a_failed_forwarding_without_a_comment_is_retried_from_the_input() {
    let mut o = forwarding_into_chat_2();
    press(&mut o, "enter");
    forward_ended(
        &mut o,
        false,
        Err(BackgroundError::new("FORWARD_MESSAGE_FAILED")),
    );

    press(&mut o, "i");
    press(&mut o, "enter");

    assert_eq!(o.dispatcher.dispatched_forwards().len(), 2);
}

#[test]
fn a_comment_that_was_sent_does_not_return_with_the_failed_forwarding() {
    let mut o = forwarding_into_chat_2();
    type_text(&mut o, "Look");
    press(&mut o, "enter");

    forward_ended(
        &mut o,
        true,
        Err(BackgroundError::new("FORWARD_MESSAGE_FAILED")),
    );

    assert_eq!(message_texts(&o), vec!["Earlier", "Look"]);
    assert_eq!(o.state().message_input().forward(), Some(&source_forward()));
    assert_eq!(o.state().message_input().text(), "");
}

#[test]
fn a_forwarding_telegram_refuses_says_the_message_cannot_be_forwarded() {
    let mut o = forwarding_into_chat_2();
    press(&mut o, "enter");

    forward_ended(
        &mut o,
        false,
        Err(BackgroundError::new("MESSAGE_NOT_FORWARDABLE")),
    );

    assert_eq!(
        o.state().active_notification(),
        Some("Message cannot be forwarded")
    );
}

#[test]
fn a_forwarding_that_fails_after_the_user_left_the_chat_keeps_the_typed_text() {
    let mut o = forwarding_into_chat_2();
    press(&mut o, "enter");
    press(&mut o, "esc");
    press(&mut o, "h");
    press(&mut o, "k");
    press(&mut o, "enter");
    inject_messages(&mut o, 1, vec![message(SOURCE.message_id, "Hello")]);
    press(&mut o, "i");
    type_text(&mut o, "draft");

    forward_ended(
        &mut o,
        false,
        Err(BackgroundError::new("FORWARD_MESSAGE_FAILED")),
    );

    assert_eq!(message_texts(&o), vec!["Hello"]);
    assert_eq!(o.state().message_input().forward(), Some(&source_forward()));
    assert_eq!(o.state().message_input().text(), "draft");
}
