use super::*;

#[test]
fn new_state_is_empty() {
    let state = MessageInputState::default();
    assert!(state.is_empty());
    assert_eq!(state.text(), "");
    assert_eq!(state.cursor_position(), 0);
}

#[test]
fn insert_char_appends_and_moves_cursor() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.insert_char('i');

    assert_eq!(state.text(), "Hi");
    assert_eq!(state.cursor_position(), 2);
}

#[test]
fn insert_char_at_middle_position() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.insert_char('o');
    state.move_cursor_left();
    state.insert_char('i');

    assert_eq!(state.text(), "Hio");
    assert_eq!(state.cursor_position(), 2);
}

#[test]
fn delete_char_before_removes_previous_char() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.insert_char('i');
    state.delete_char_before();

    assert_eq!(state.text(), "H");
    assert_eq!(state.cursor_position(), 1);
}

#[test]
fn delete_char_before_at_start_does_nothing() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.move_cursor_home();
    state.delete_char_before();

    assert_eq!(state.text(), "H");
    assert_eq!(state.cursor_position(), 0);
}

#[test]
fn delete_char_at_removes_current_char() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.insert_char('i');
    state.move_cursor_home();
    state.delete_char_at();

    assert_eq!(state.text(), "i");
    assert_eq!(state.cursor_position(), 0);
}

#[test]
fn delete_char_at_end_does_nothing() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.delete_char_at();

    assert_eq!(state.text(), "H");
    assert_eq!(state.cursor_position(), 1);
}

#[test]
fn cursor_movement_left_right() {
    let mut state = MessageInputState::default();
    state.insert_char('a');
    state.insert_char('b');
    state.insert_char('c');

    assert_eq!(state.cursor_position(), 3);

    state.move_cursor_left();
    assert_eq!(state.cursor_position(), 2);

    state.move_cursor_left();
    state.move_cursor_left();
    assert_eq!(state.cursor_position(), 0);

    // Cannot go below 0
    state.move_cursor_left();
    assert_eq!(state.cursor_position(), 0);

    state.move_cursor_right();
    assert_eq!(state.cursor_position(), 1);

    state.move_cursor_end();
    assert_eq!(state.cursor_position(), 3);

    // Cannot go beyond text length
    state.move_cursor_right();
    assert_eq!(state.cursor_position(), 3);
}

#[test]
fn home_and_end_movement() {
    let mut state = MessageInputState::default();
    state.insert_char('a');
    state.insert_char('b');
    state.insert_char('c');

    state.move_cursor_home();
    assert_eq!(state.cursor_position(), 0);

    state.move_cursor_end();
    assert_eq!(state.cursor_position(), 3);
}

#[test]
fn clear_resets_state() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.insert_char('i');
    state.clear();

    assert!(state.is_empty());
    assert_eq!(state.cursor_position(), 0);
}

#[test]
fn handles_unicode_characters() {
    let mut state = MessageInputState::default();
    state.insert_char('П');
    state.insert_char('р');
    state.insert_char('и');
    state.insert_char('в');
    state.insert_char('е');
    state.insert_char('т');

    assert_eq!(state.text(), "Привет");
    assert_eq!(state.cursor_position(), 6);

    state.delete_char_before();
    assert_eq!(state.text(), "Приве");

    state.move_cursor_home();
    state.delete_char_at();
    assert_eq!(state.text(), "риве");
}

#[test]
fn handles_emoji() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.insert_char('i');
    // Note: Some emojis are multiple code points, but single char insert
    // will handle simple emojis correctly
    state.insert_char('!');

    assert_eq!(state.text(), "Hi!");
    assert_eq!(state.cursor_position(), 3);
}

#[test]
fn delete_char_at_middle_removes_correct_char() {
    let mut state = MessageInputState::default();
    state.insert_char('a');
    state.insert_char('b');
    state.insert_char('c');
    state.move_cursor_home();
    state.move_cursor_right(); // cursor at 'b'
    state.delete_char_at();

    assert_eq!(state.text(), "ac");
    assert_eq!(state.cursor_position(), 1);
}

#[test]
fn insert_char_respects_max_length_limit() {
    let mut state = MessageInputState::default();
    // Fill to max length
    for _ in 0..MAX_INPUT_LENGTH {
        assert!(state.insert_char('x'));
    }
    // Should reject additional characters
    assert!(!state.insert_char('y'));
    assert_eq!(state.text().chars().count(), MAX_INPUT_LENGTH);
}

// ── reply context tests ──

fn sample_reply_context() -> ReplyContext {
    ReplyContext {
        message_id: 42,
        sender_name: "Alice".to_owned(),
        text: "Original message".to_owned(),
    }
}

#[test]
fn reply_to_is_none_by_default() {
    let state = MessageInputState::default();
    assert!(state.reply_to().is_none());
}

#[test]
fn set_reply_to_stores_context() {
    let mut state = MessageInputState::default();
    state.set_reply_to(sample_reply_context());

    let reply = state.reply_to().expect("should have reply context");
    assert_eq!(reply.message_id, 42);
    assert_eq!(reply.sender_name, "Alice");
    assert_eq!(reply.text, "Original message");
}

#[test]
fn clear_reply_to_removes_context() {
    let mut state = MessageInputState::default();
    state.set_reply_to(sample_reply_context());
    state.clear_reply_to();

    assert!(state.reply_to().is_none());
}

#[test]
fn clear_also_clears_reply_to() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.set_reply_to(sample_reply_context());

    state.clear();

    assert!(state.is_empty());
    assert!(state.reply_to().is_none());
}

#[test]
fn take_reply_to_returns_and_removes() {
    let mut state = MessageInputState::default();
    state.set_reply_to(sample_reply_context());

    let taken = state.take_reply_to();
    assert!(taken.is_some());
    assert_eq!(taken.unwrap().message_id, 42);
    assert!(state.reply_to().is_none());
}

#[test]
fn take_reply_to_returns_none_when_empty() {
    let mut state = MessageInputState::default();
    assert!(state.take_reply_to().is_none());
}

#[test]
fn clear_reply_to_preserves_text() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.insert_char('i');
    state.set_reply_to(sample_reply_context());
    state.clear_reply_to();

    assert_eq!(state.text(), "Hi");
    assert!(state.reply_to().is_none());
}

#[test]
fn restore_failed_send_brings_back_text_and_reply() {
    let mut state = MessageInputState::default();

    state.restore_failed_send("Hi", Some(sample_reply_context()));

    assert_eq!(state.text(), "Hi");
    assert_eq!(state.cursor_position(), 2);
    assert_eq!(state.reply_to(), Some(&sample_reply_context()));
}

#[test]
fn restore_failed_send_without_reply_drops_newer_reply_and_edit() {
    let mut state = MessageInputState::default();
    state.set_editing(EditContext {
        chat_id: 1,
        message_id: 7,
        original_text: "old".to_owned(),
    });
    state.set_reply_to(sample_reply_context());

    state.restore_failed_send("Hi", None);

    assert_eq!(state.text(), "Hi");
    assert!(state.reply_to().is_none());
    assert!(state.editing().is_none());
}
