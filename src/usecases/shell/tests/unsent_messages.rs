use super::*;
use crate::domain::message::MessageStatus;

const UNSENT_ID: i64 = 20;

fn press(o: &mut TestOrchestrator, key: &str) {
    o.handle_event(AppEvent::InputKey(KeyInput::new(key, false)))
        .unwrap();
}

/// Chat 1 with the message Telegram refused selected.
fn chat_with_unsent_message() -> TestOrchestrator {
    let unsent = Message {
        is_outgoing: true,
        status: MessageStatus::NotSent,
        ..message(UNSENT_ID, "Refused")
    };
    orchestrator_with_open_chat(
        vec![chat(1, "General")],
        1,
        vec![message(10, "Hello"), unsent],
    )
}

#[test]
fn unsent_message_cannot_be_replied_to() {
    let mut o = chat_with_unsent_message();

    press(&mut o, "r");

    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert!(o.state().message_input().reply_to().is_none());
}

#[test]
fn unsent_message_cannot_be_edited() {
    let mut o = chat_with_unsent_message();

    press(&mut o, "e");

    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert!(o.state().message_input().editing().is_none());
}

#[test]
fn unsent_message_cannot_be_reacted_to() {
    let mut o = chat_with_unsent_message();

    press(&mut o, "R");

    assert!(o.state().reaction_picker().is_none());
}

#[test]
fn forwarding_an_unsent_message_says_it_is_not_sent() {
    let mut o = chat_with_unsent_message();

    press(&mut o, "f");

    assert_eq!(o.state().active_notification(), Some("Message is not sent"));
    assert!(o.dispatcher.dispatched_forward_checks().is_empty());
}

#[test]
fn unsent_message_is_deleted_with_dd() {
    let mut o = chat_with_unsent_message();

    press(&mut o, "d");
    press(&mut o, "d");

    assert_eq!(o.dispatcher.last_delete(), Some((1, UNSENT_ID)));
    assert_eq!(o.state().open_chat().messages().len(), 1);
}

fn send_failed(o: &mut TestOrchestrator, chat_id: i64) {
    o.handle_event(AppEvent::ChatUpdateReceived {
        updates: vec![ChatUpdate::MessageSendFailed {
            chat_id,
            reason: "CHAT_SEND_MEDIA_FORBIDDEN".to_owned(),
        }],
    })
    .unwrap();
}

#[test]
fn refused_message_is_reported_with_telegrams_reason_and_the_chat_is_reloaded() {
    let mut o = orchestrator_with_open_chat(vec![chat(1, "General")], 1, vec![message(1, "Hello")]);
    let messages_before = o.dispatcher.messages_dispatch_count();
    let chat_list_before = o.dispatcher.chat_list_dispatch_count();

    send_failed(&mut o, 1);

    assert_eq!(
        o.state().active_notification(),
        Some("Message not sent: CHAT_SEND_MEDIA_FORBIDDEN")
    );
    assert_eq!(o.dispatcher.messages_dispatch_count(), messages_before + 1);
    assert_eq!(
        o.dispatcher.chat_list_dispatch_count(),
        chat_list_before + 1
    );
}

#[test]
fn refused_message_of_another_chat_is_reported_too() {
    let mut o = orchestrator_with_open_chat(vec![chat(1, "General")], 1, vec![message(1, "Hello")]);
    let messages_before = o.dispatcher.messages_dispatch_count();

    send_failed(&mut o, 2);

    assert_eq!(
        o.state().active_notification(),
        Some("Message not sent: CHAT_SEND_MEDIA_FORBIDDEN")
    );
    assert_eq!(o.dispatcher.messages_dispatch_count(), messages_before);
}
