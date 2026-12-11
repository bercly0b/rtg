use super::*;
use crate::domain::message_input_state::ReplyContext;

fn lines_to_text(lines: &[Line<'_>]) -> String {
    lines
        .iter()
        .map(|l| {
            l.spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn shows_placeholder_when_empty_and_unfocused() {
    let state = MessageInputState::default();
    let (lines, _, _) = wrap_input_with_cursor(&state, false, 80, PLACEHOLDER_TEXT);
    let text = lines_to_text(&lines);
    assert!(text.contains(PLACEHOLDER_TEXT));
    assert!(text.starts_with(PROMPT_SYMBOL));
}

#[test]
fn shows_custom_placeholder_when_empty_and_unfocused() {
    let state = MessageInputState::default();
    let (lines, _, _) = wrap_input_with_cursor(&state, false, 80, TOPIC_CLOSED_PLACEHOLDER);
    let text = lines_to_text(&lines);
    assert!(text.contains(TOPIC_CLOSED_PLACEHOLDER));
    assert!(!text.contains(PLACEHOLDER_TEXT));
}

#[test]
fn shows_empty_prompt_when_focused_and_empty() {
    let state = MessageInputState::default();
    let (lines, _, _) = wrap_input_with_cursor(&state, true, 80, PLACEHOLDER_TEXT);
    let text = lines_to_text(&lines);
    assert!(!text.contains(PLACEHOLDER_TEXT));
    assert!(text.starts_with(PROMPT_SYMBOL));
}

#[test]
fn shows_text_when_has_content() {
    let mut state = MessageInputState::default();
    state.insert_char('H');
    state.insert_char('i');
    let (lines, _, _) = wrap_input_with_cursor(&state, false, 80, PLACEHOLDER_TEXT);
    let text = lines_to_text(&lines);
    assert!(text.contains("Hi"));
    assert!(!text.contains(PLACEHOLDER_TEXT));
}

#[test]
fn cursor_position_on_first_line() {
    let mut state = MessageInputState::default();
    for ch in "Hello".chars() {
        state.insert_char(ch);
    }
    let (_, row, col) = wrap_input_with_cursor(&state, true, 80, PLACEHOLDER_TEXT);
    assert_eq!(row, 0);
    assert_eq!(col, 7); // "> " (2) + "Hello" (5)
}

#[test]
fn cursor_wraps_to_second_line() {
    let mut state = MessageInputState::default();
    // width=10, prompt "> " takes 2, so 8 chars fit on first line
    for ch in "abcdefghij".chars() {
        state.insert_char(ch);
    }
    // "> abcdefgh" = 10 chars on line 0, "ij" on line 1, cursor after "ij"
    let (lines, row, col) = wrap_input_with_cursor(&state, true, 10, PLACEHOLDER_TEXT);
    assert_eq!(lines.len(), 2);
    assert_eq!(row, 1);
    assert_eq!(col, 2);
}

#[test]
fn cursor_at_wrap_boundary() {
    let mut state = MessageInputState::default();
    // width=10, prompt "> " = 2, so first line fits 8 text chars exactly
    for ch in "abcdefgh".chars() {
        state.insert_char(ch);
    }
    // "> abcdefgh" = exactly 10, cursor at end of line 0
    let (lines, row, col) = wrap_input_with_cursor(&state, true, 10, PLACEHOLDER_TEXT);
    assert_eq!(lines.len(), 1);
    assert_eq!(row, 0);
    assert_eq!(col, 10);
}

#[test]
fn newline_breaks_line_and_moves_cursor_down() {
    let mut state = MessageInputState::default();
    state.insert_char('a');
    state.insert_char('\n');
    state.insert_char('b');

    let (lines, row, col) = wrap_input_with_cursor(&state, true, 80, PLACEHOLDER_TEXT);

    assert_eq!(lines_to_text(&lines), "> a\nb");
    assert_eq!(row, 1);
    assert_eq!(col, 1);
}

#[test]
fn trailing_newline_keeps_empty_last_line() {
    let mut state = MessageInputState::default();
    state.insert_char('a');
    state.insert_char('\n');

    let (lines, row, col) = wrap_input_with_cursor(&state, true, 80, PLACEHOLDER_TEXT);

    assert_eq!(lines.len(), 2);
    assert_eq!(row, 1);
    assert_eq!(col, 0);
}

#[test]
fn cursor_before_newline_stays_on_first_line() {
    let mut state = MessageInputState::default();
    state.insert_char('a');
    state.insert_char('\n');
    state.insert_char('b');
    state.move_cursor_home();
    state.move_cursor_right();

    let (_, row, col) = wrap_input_with_cursor(&state, true, 80, PLACEHOLDER_TEXT);

    assert_eq!(row, 0);
    assert_eq!(col, 3); // "> " (2) + "a" (1)
}

#[test]
fn cursor_after_wide_chars_counts_display_columns() {
    let mut state = MessageInputState::default();
    for ch in "日本👍".chars() {
        state.insert_char(ch);
    }

    let (_, row, col) = wrap_input_with_cursor(&state, true, 80, PLACEHOLDER_TEXT);

    assert_eq!(row, 0);
    assert_eq!(col, 8); // "> " (2) + three double-width chars (6)
}

#[test]
fn cursor_between_wide_chars_counts_display_columns() {
    let mut state = MessageInputState::default();
    for ch in "日本語".chars() {
        state.insert_char(ch);
    }
    state.move_cursor_left();

    let (_, row, col) = wrap_input_with_cursor(&state, true, 80, PLACEHOLDER_TEXT);

    assert_eq!(row, 0);
    assert_eq!(col, 6); // "> " (2) + "日本" (4)
}

#[test]
fn wide_char_that_does_not_fit_wraps_with_cursor() {
    let mut state = MessageInputState::default();
    // width=9: "> abcdef" takes 8 columns, so the double-width "日" moves
    // to the next line instead of being split.
    for ch in "abcdef日".chars() {
        state.insert_char(ch);
    }

    let (lines, row, col) = wrap_input_with_cursor(&state, true, 9, PLACEHOLDER_TEXT);

    assert_eq!(lines_to_text(&lines), "> abcdef\n日");
    assert_eq!(row, 1);
    assert_eq!(col, 2);
}

#[test]
fn unfocused_multiline_text_renders_as_separate_lines() {
    let mut state = MessageInputState::default();
    state.insert_char('a');
    state.insert_char('\n');
    state.insert_char('b');

    let (lines, _, _) = wrap_input_with_cursor(&state, false, 80, PLACEHOLDER_TEXT);

    assert_eq!(lines_to_text(&lines), "> a\nb");
}

#[test]
fn reply_preview_height_is_one_when_reply_set() {
    let mut state = MessageInputState::default();
    state.set_reply_to(ReplyContext {
        message_id: 1,
        sender_name: "Alice".to_owned(),
        text: "Hello".to_owned(),
    });

    assert_eq!(reply_preview_height(&state), 1);
}

#[test]
fn build_reply_preview_line_contains_sender_and_text() {
    let reply = ReplyContext {
        message_id: 1,
        sender_name: "Alice".to_owned(),
        text: "Hello there".to_owned(),
    };

    let line = build_reply_preview_line(&reply, 80);
    let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();

    assert!(text.contains("│"));
    assert!(text.contains("Alice"));
    assert!(text.contains("Hello there"));
}

#[test]
fn reply_preview_with_wide_text_fits_available_width() {
    let reply = ReplyContext {
        message_id: 1,
        sender_name: "Alice".to_owned(),
        text: "你好世界你好世界你好世界".to_owned(),
    };

    let line = build_reply_preview_line(&reply, 20);

    assert_eq!(line.width(), 20);
    assert!(line.to_string().ends_with('…'));
}

#[test]
fn reply_preview_counts_wide_sender_name_by_display_width() {
    let reply = ReplyContext {
        message_id: 1,
        sender_name: "李小龙".to_owned(),
        text: "abcdefghijklmnopqrstuvwxyz".to_owned(),
    };

    let line = build_reply_preview_line(&reply, 20);

    assert_eq!(line.width(), 20);
}

#[test]
fn editing_preview_with_emoji_fits_available_width() {
    let editing = EditContext {
        chat_id: 1,
        message_id: 1,
        original_text: "🎉🎉🎉🎉🎉🎉🎉🎉🎉🎉".to_owned(),
    };

    let line = build_editing_preview_line(&editing, 20);

    assert_eq!(line.width(), 20);
    assert!(line.to_string().ends_with('…'));
}

#[test]
fn editing_preview_keeps_short_text_intact() {
    let editing = EditContext {
        chat_id: 1,
        message_id: 1,
        original_text: "fix typo".to_owned(),
    };

    let line = build_editing_preview_line(&editing, 80);

    assert_eq!(line.to_string(), "│ Editing: fix typo");
}

fn forward_of(sender_name: &str, is_outgoing: bool, text: &str) -> ForwardContext {
    use crate::domain::message::{Message, MessageMedia, MessageStatus};

    ForwardContext {
        chat_id: 1,
        message: Message {
            id: 1,
            sender: None,
            sender_name: sender_name.to_owned(),
            text: text.to_owned(),
            timestamp_ms: 0,
            is_outgoing,
            media: MessageMedia::Photo,
            status: MessageStatus::Delivered,
            file_info: None,
            call_info: None,
            reply_to: None,
            forward_info: None,
            reaction_count: 0,
            links: Vec::new(),
            is_edited: false,
            is_service: false,
        },
    }
}

#[test]
fn reply_preview_height_is_one_when_forward_set() {
    let mut state = MessageInputState::default();
    state.set_forward(forward_of("Alice", false, "Hello"));

    assert_eq!(reply_preview_height(&state), 1);
}

#[test]
fn forward_preview_names_the_sender_and_the_first_line_of_the_message() {
    let line = build_forward_preview_line(&forward_of("Alice", false, ""), 80);

    assert_eq!(line.to_string(), "│ Forward: Alice: [Photo]");
}

#[test]
fn forward_preview_of_an_own_message_names_you() {
    let line = build_forward_preview_line(&forward_of("Me Myself", true, ""), 80);

    assert_eq!(line.to_string(), "│ Forward: You: [Photo]");
}

#[test]
fn forward_preview_fits_available_width() {
    let line = build_forward_preview_line(&forward_of("Alice", false, "caption"), 20);

    assert_eq!(line.width(), 20);
    assert!(line.to_string().ends_with('…'));
}
