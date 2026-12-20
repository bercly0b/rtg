use super::*;
use crate::domain::{
    events::ExternalEditorOutcome,
    message_input_state::{EditContext, ForwardContext, ReplyContext},
};

fn press(o: &mut TestOrchestrator, key: &str) {
    o.handle_event(AppEvent::InputKey(KeyInput::new(key, false)))
        .unwrap();
}

/// Chat 1 is open and the focus is in the message input, holding `text`.
fn writing(text: &str) -> TestOrchestrator {
    let mut o = orchestrator_with_open_chat(vec![chat(1, "General")], 1, vec![message(1, "Hello")]);
    press(&mut o, "i");
    o.state.message_input_mut().set_text(text);
    o
}

fn editor_finished(o: &mut TestOrchestrator, outcome: ExternalEditorOutcome) {
    o.handle_event(AppEvent::ExternalEditorFinished(outcome))
        .unwrap();
}

fn saved(text: &str) -> ExternalEditorOutcome {
    ExternalEditorOutcome::Saved(text.to_owned())
}

#[test]
fn ctrl_g_asks_for_the_external_editor_with_the_text_of_the_input() {
    let mut o = writing("draft");

    o.handle_event(AppEvent::InputKey(KeyInput::new("g", true)))
        .unwrap();

    let effects = o.take_effects();
    assert!(matches!(
        effects.as_slice(),
        [ShellEffect::EditInExternalEditor { text }] if text == "draft"
    ));
    assert_eq!(o.state().message_input().text(), "draft");
}

#[test]
fn ctrl_g_works_with_caps_lock_on() {
    let mut o = writing("draft");

    o.handle_event(AppEvent::InputKey(KeyInput::new("G", true)))
        .unwrap();

    assert_eq!(o.take_effects().len(), 1);
    assert_eq!(o.state().message_input().text(), "draft");
}

#[test]
fn plain_g_is_typed_and_opens_no_editor() {
    let mut o = writing("");

    press(&mut o, "g");

    assert!(o.take_effects().is_empty());
    assert_eq!(o.state().message_input().text(), "g");
}

#[test]
fn ctrl_g_outside_the_input_opens_no_editor() {
    let mut o = orchestrator_with_open_chat(vec![chat(1, "General")], 1, vec![message(1, "Hello")]);

    o.handle_event(AppEvent::InputKey(KeyInput::new("g", true)))
        .unwrap();

    assert!(o.take_effects().is_empty());
}

#[test]
fn the_saved_text_replaces_the_input_and_is_not_sent() {
    let mut o = writing("draft");

    editor_finished(&mut o, saved("first\nsecond"));

    let input = o.state().message_input();
    assert_eq!(input.text(), "first\nsecond");
    assert_eq!(input.cursor_position(), "first\nsecond".chars().count());
    assert_eq!(o.state().active_pane(), ActivePane::MessageInput);
    assert_eq!(o.dispatcher.send_dispatch_count(), 0);
}

#[test]
fn enter_sends_the_text_from_the_editor() {
    let mut o = writing("");
    editor_finished(&mut o, saved("first\nsecond\n"));

    press(&mut o, "enter");

    assert_eq!(
        o.dispatcher.last_send(),
        Some((1, "first\nsecond".to_owned(), None))
    );
}

#[test]
fn trailing_line_breaks_of_the_saved_file_are_dropped() {
    let mut o = writing("");

    editor_finished(&mut o, saved("  one\n\ntwo \n\n"));

    assert_eq!(o.state().message_input().text(), "  one\n\ntwo ");
}

#[test]
fn crlf_line_endings_become_line_breaks() {
    let mut o = writing("");

    editor_finished(&mut o, saved("one\r\ntwo\r\n"));

    assert_eq!(o.state().message_input().text(), "one\ntwo");
}

#[test]
fn an_empty_saved_file_empties_the_input() {
    let mut o = writing("draft");

    editor_finished(&mut o, saved("\n"));

    assert_eq!(o.state().message_input().text(), "");
}

#[test]
fn a_cancelled_editor_leaves_the_input_as_it_was() {
    let mut o = writing("draft");

    editor_finished(&mut o, ExternalEditorOutcome::Cancelled);

    assert_eq!(o.state().message_input().text(), "draft");
    assert_eq!(o.state().active_notification(), None);
}

#[test]
fn an_editor_that_did_not_start_is_reported_and_the_input_stays() {
    let mut o = writing("draft");

    editor_finished(
        &mut o,
        ExternalEditorOutcome::FailedToStart {
            command: "no-such-editor --wait".to_owned(),
        },
    );

    assert_eq!(o.state().message_input().text(), "draft");
    assert_eq!(
        o.state().active_notification(),
        Some("Could not start editor: no-such-editor --wait")
    );
}

#[test]
fn the_reply_context_survives_the_editor() {
    let mut o = writing("draft");
    let reply = ReplyContext {
        message_id: 1,
        sender_name: "Alice".to_owned(),
        text: "Hello".to_owned(),
    };
    o.state.message_input_mut().set_reply_to(reply.clone());

    editor_finished(&mut o, saved("answer"));

    assert_eq!(o.state().message_input().reply_to(), Some(&reply));
    assert_eq!(o.state().message_input().text(), "answer");
}

#[test]
fn the_edit_context_survives_the_editor() {
    let mut o = writing("");
    let editing = EditContext {
        chat_id: 1,
        message_id: 1,
        original_text: "Hello".to_owned(),
    };
    o.state.message_input_mut().set_editing(editing.clone());

    o.handle_event(AppEvent::InputKey(KeyInput::new("g", true)))
        .unwrap();
    let effects = o.take_effects();
    assert!(matches!(
        effects.as_slice(),
        [ShellEffect::EditInExternalEditor { text }] if text == "Hello"
    ));
    editor_finished(&mut o, saved("Hello there"));

    assert_eq!(o.state().message_input().editing(), Some(&editing));
    assert_eq!(o.state().message_input().text(), "Hello there");
}

#[test]
fn the_forward_context_survives_the_editor() {
    let mut o = writing("");
    let forward = ForwardContext {
        chat_id: 1,
        message: message(1, "Hello"),
    };
    o.state.message_input_mut().set_forward(forward.clone());

    editor_finished(&mut o, saved("look at this"));

    assert_eq!(o.state().message_input().forward(), Some(&forward));
    assert_eq!(o.state().message_input().text(), "look at this");
}

const TOO_LONG: &str = "Message is longer than 4096 characters";

#[test]
fn a_text_longer_than_the_limit_comes_from_the_editor_whole() {
    let mut o = writing("");
    let long = "я".repeat(5000);

    editor_finished(&mut o, saved(&long));

    assert_eq!(o.state().message_input().text(), long);
}

#[test]
fn a_text_longer_than_the_limit_is_not_sent() {
    let long = "я".repeat(4097);
    let mut o = writing(&long);

    press(&mut o, "enter");

    assert_eq!(o.dispatcher.send_dispatch_count(), 0);
    assert_eq!(o.state().message_input().text(), long);
    assert_eq!(o.state().active_notification(), Some(TOO_LONG));
}

#[test]
fn a_text_of_exactly_the_limit_is_sent() {
    let mut o = writing(&"я".repeat(4096));

    press(&mut o, "enter");

    assert_eq!(o.dispatcher.send_dispatch_count(), 1);
}

#[test]
fn an_edit_longer_than_the_limit_is_not_applied() {
    let long = "a".repeat(4097);
    let mut o = writing("");
    let editing = EditContext {
        chat_id: 1,
        message_id: 1,
        original_text: "Hello".to_owned(),
    };
    o.state.message_input_mut().set_editing(editing.clone());
    o.state.message_input_mut().set_text(&long);

    press(&mut o, "enter");

    assert_eq!(o.state().message_input().editing(), Some(&editing));
    assert_eq!(o.state().message_input().text(), long);
    assert_eq!(o.state().active_notification(), Some(TOO_LONG));
}

#[test]
fn a_forward_comment_longer_than_the_limit_is_not_sent() {
    let long = "a".repeat(4097);
    let mut o = writing(&long);
    let forward = ForwardContext {
        chat_id: 1,
        message: message(1, "Hello"),
    };
    o.state.message_input_mut().set_forward(forward.clone());

    press(&mut o, "enter");

    assert!(o.dispatcher.dispatched_forwards().is_empty());
    assert_eq!(o.state().message_input().forward(), Some(&forward));
    assert_eq!(o.state().active_notification(), Some(TOO_LONG));
}

#[test]
fn typing_still_stops_at_the_limit_and_backspace_works_above_it() {
    let mut o = writing(&"a".repeat(4097));

    press(&mut o, "b");
    assert_eq!(o.state().message_input().text().chars().count(), 4097);

    press(&mut o, "backspace");
    assert_eq!(o.state().message_input().text().chars().count(), 4096);
}
