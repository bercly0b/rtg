use super::*;
use crate::domain::message_info_state::{ReactionCount, ReactionDetail, ViewerDetail};

#[test]
fn footer_names_the_keys_that_close_the_popup() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let screen = rendered_screen(&state, 40, &mut PopupScroll::default());
    assert!(screen.contains("Press q, Esc or m to close"));
}

fn rendered_screen(state: &MessageInfoPopupState, height: u16, scroll: &mut PopupScroll) -> String {
    use ratatui::{backend::TestBackend, Terminal};

    let mut terminal = Terminal::new(TestBackend::new(100, height)).unwrap();
    terminal
        .draw(|frame| render_message_info_popup(frame, frame.area(), state, scroll))
        .unwrap();
    popup_utils::rendered_rows(terminal.backend().buffer()).join("\n")
}

fn read_by_many() -> MessageInfoPopupState {
    MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![],
        viewers: (0..30)
            .map(|i| ViewerDetail {
                name: format!("Viewer {i:02}"),
                view_date: 1700000000,
            })
            .collect(),
        read_date: None,
        edit_date: None,
    })
}

#[test]
fn long_read_by_list_shows_the_scroll_hint() {
    let screen = rendered_screen(&read_by_many(), 24, &mut PopupScroll::default());

    assert!(screen.contains("Viewer 00"));
    assert!(!screen.contains("Viewer 29"));
    assert!(screen.contains("j/k scroll, q, Esc or m close"));
}

#[test]
fn long_read_by_list_scrolls_to_its_end() {
    let mut scroll = PopupScroll::default();
    for _ in 0..100 {
        scroll.scroll_down();
    }

    let screen = rendered_screen(&read_by_many(), 24, &mut scroll);

    assert!(!screen.contains("Viewer 00"));
    assert!(screen.contains("Viewer 29"));
}

#[test]
fn loading_state_shows_loading_text() {
    let state = MessageInfoPopupState::Loading {
        chat_id: 1,
        message_id: 2,
    };
    let lines = build_info_lines(&state);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].spans[0].content.contains("Loading"));
}

#[test]
fn error_state_shows_error_text() {
    let state = MessageInfoPopupState::Error;
    let lines = build_info_lines(&state);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].spans[0].content.contains("Failed"));
}

#[test]
fn empty_info_shows_no_info_message() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert!(lines[0].spans[0].content.contains("No additional info"));
}

fn line_text(line: &Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

#[test]
fn author_with_username_shows_name_and_handle() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: Some(MessageAuthor {
            name: "Alice Smith".to_owned(),
            username: Some("alice".to_owned()),
        }),
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert_eq!(line_text(&lines[0]), "Author: Alice Smith @alice");
    assert_eq!(
        lines[0].spans[0].style,
        styles::chat_info_popup_label_style()
    );
}

#[test]
fn author_without_username_shows_name_only() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: Some(MessageAuthor {
            name: "Alice".to_owned(),
            username: None,
        }),
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert_eq!(line_text(&lines[0]), "Author: Alice");
    assert!(!lines
        .iter()
        .any(|l| line_text(l).contains("No additional info")));
}

#[test]
fn author_is_shown_above_reactions() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: Some(MessageAuthor {
            name: "Alice".to_owned(),
            username: Some("alice".to_owned()),
        }),
        reactions: vec![ReactionDetail {
            emoji: "👍".to_owned(),
            sender_name: "Bob".to_owned(),
        }],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert_eq!(line_text(&lines[0]), "Author: Alice @alice");
    assert_eq!(line_text(&lines[1]), "");
    assert_eq!(line_text(&lines[2]), "Reactions");
    assert!(line_text(&lines[3]).contains("Bob"));
}

#[test]
fn loaded_with_reactions_shows_section() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![ReactionDetail {
            emoji: "👍".to_owned(),
            sender_name: "Alice".to_owned(),
        }],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert!(lines[0].spans[0].content.contains("Reactions"));
    assert!(lines[1].spans[0].content.contains("Alice"));
}

#[test]
fn loaded_with_reaction_counts_shows_counts() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![ReactionCount {
            emoji: "👍".to_owned(),
            count: 42,
        }],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert!(lines[0].spans[0].content.contains("Reactions"));
    assert!(lines[1].spans[0].content.contains("42"));
}

#[test]
fn named_reactions_take_precedence_over_counts() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![ReactionDetail {
            emoji: "👍".to_owned(),
            sender_name: "Alice".to_owned(),
        }],
        reaction_counts: vec![ReactionCount {
            emoji: "👍".to_owned(),
            count: 42,
        }],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert!(lines[1].spans[0].content.contains("Alice"));
    assert!(!lines[1].spans[0].content.contains("42"));
}

#[test]
fn loaded_with_viewers_shows_section() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![ViewerDetail {
            name: "Bob".to_owned(),
            view_date: 1700000000,
        }],
        read_date: None,
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert!(lines[0].spans[0].content.contains("Read by"));
    assert!(lines[1].spans[0].content.contains("Bob"));
}

#[test]
fn loaded_with_edit_date_shows_section() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: Some(1700000000),
    });
    let lines = build_info_lines(&state);
    assert!(lines[0].spans[0].content.contains("Edited"));
}

#[test]
fn loaded_with_read_date_shows_section() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: Some(1700000000),
        edit_date: None,
    });
    let lines = build_info_lines(&state);
    assert!(lines[0].spans[0].content.contains("Read at"));
}

fn rendered_popup_rect(state: &MessageInfoPopupState, width: u16, height: u16) -> Rect {
    use ratatui::{backend::TestBackend, Terminal};

    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| {
            render_message_info_popup(frame, frame.area(), state, &mut PopupScroll::default());
        })
        .unwrap();
    popup_utils::rendered_border_rect(terminal.backend().buffer()).unwrap()
}

#[test]
fn loading_popup_is_sized_to_content() {
    let state = MessageInfoPopupState::Loading {
        chat_id: 1,
        message_id: 2,
    };
    let rect = rendered_popup_rect(&state, 100, 40);
    assert_eq!((rect.width, rect.height), (30, 5));
}

#[test]
fn loaded_popup_height_follows_lines() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: Some(MessageAuthor {
            name: "Alice".to_owned(),
            username: None,
        }),
        reactions: vec![ReactionDetail {
            emoji: "👍".to_owned(),
            sender_name: "Bob".to_owned(),
        }],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let rect = rendered_popup_rect(&state, 100, 40);
    // Author, blank, label, reaction, blank, footer.
    assert_eq!(rect.height, 6 + 4);
}

#[test]
fn long_author_wraps_instead_of_being_cut() {
    let state = MessageInfoPopupState::Loaded(MessageInfo {
        author: Some(MessageAuthor {
            name: "Name ".repeat(20).trim_end().to_owned(),
            username: Some("tail".to_owned()),
        }),
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: None,
    });
    let rect = rendered_popup_rect(&state, 60, 30);
    assert_eq!(rect.width, 48);
    assert!(rect.height > 3 + 4);
}
