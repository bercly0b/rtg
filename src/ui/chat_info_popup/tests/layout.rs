//! The header, the loading and error states, and the popup frame.

use super::*;
use crate::domain::chat_info_state::{ChannelInfo, ChatInfoSubject, GroupInfo, GroupKind, Joining};

fn group_with_description(description: String) -> ChatInfoKind {
    ChatInfoKind::Group(GroupInfo {
        link: None,
        kind: Some(GroupKind::BasicGroup),
        admins: None,
        linked_channel: None,
        slow_mode_delay: None,
        joining: Some(Joining::InviteOnly),
        history_visible: None,
        has_protected_content: false,
        invite_link: None,
        badges: vec![],
        description: Some(description),
        role: None,
        joined: None,
        location: None,
    })
}

fn rendered_popup_rect(state: &ChatInfoPopupState, width: u16, height: u16) -> Rect {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| {
            render_chat_info_popup(frame, frame.area(), state, &mut PopupScroll::default());
        })
        .unwrap();
    popup_utils::rendered_border_rect(terminal.backend().buffer()).unwrap()
}

#[test]
fn loading_state_shows_title_and_loading_text() {
    let state = ChatInfoPopupState::Loading {
        subject: ChatInfoSubject::Chat(1),
        title: "Alice".into(),
    };

    assert_eq!(rendered_lines(&state), vec!["Alice", "Loading..."]);
}

#[test]
fn error_state_shows_title_and_error_text() {
    let state = ChatInfoPopupState::Error {
        title: "Alice".into(),
    };

    assert_eq!(
        rendered_lines(&state),
        vec!["Alice", "Failed to load chat info"]
    );
}

#[test]
fn header_is_the_title_and_status_line_without_a_name_row() {
    let state = loaded("3 members", group_with_description("About".into()));

    let lines = build_info_lines(&state, VALUE_WIDTH);

    assert_eq!(line_text(&lines[0]), "Title");
    assert_eq!(
        lines[0].spans[0].style,
        styles::chat_info_popup_title_style()
    );
    assert_eq!(line_text(&lines[1]), "3 members");
    assert!(!rendered_lines(&state)
        .iter()
        .any(|line| line.contains("Name")));
}

#[test]
fn loading_popup_is_sized_to_content() {
    let state = ChatInfoPopupState::Loading {
        subject: ChatInfoSubject::Chat(1),
        title: "Alice".into(),
    };
    let rect = rendered_popup_rect(&state, 100, 40);
    // Minimum width; title and loading rows plus borders and padding.
    assert_eq!((rect.width, rect.height), (30, 6));
}

#[test]
fn long_description_wraps_within_the_popup_and_stays_visible() {
    let description = format!("{} width", "long description ".repeat(10));
    let state = loaded("5 members", group_with_description(description));

    let screen = rendered_screen(&state, 100, 60);
    let rect = rendered_popup_rect(&state, 100, 60);

    assert!(screen.contains("width"));
    assert!(rect.width <= 80, "popup is {} wide", rect.width);
}

fn channel_state() -> ChatInfoPopupState {
    let channel = ChannelInfo {
        link: None,
        discussion: None,
        signatures: None,
        has_protected_content: false,
        admins: None,
        badges: vec![],
        description: None,
        role: None,
        joined: None,
    };
    loaded("1 subscriber", ChatInfoKind::Channel(channel))
}

fn scrolled_screen(state: &ChatInfoPopupState, height: u16, scroll: &mut PopupScroll) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, height)).unwrap();
    terminal
        .draw(|frame| render_chat_info_popup(frame, frame.area(), state, scroll))
        .unwrap();
    popup_utils::rendered_rows(terminal.backend().buffer()).join("\n")
}

#[test]
fn popup_that_fits_ends_with_the_keys_that_open_the_chat_and_close_it() {
    let screen = rendered_screen(&channel_state(), 100, 60);

    assert!(screen.contains("Auto-delete"));
    assert!(screen.contains("  Enter open chat, q, Esc or I close"));
    assert!(!screen.contains("j/k scroll"));
}

#[test]
fn loading_popup_has_no_footer() {
    let state = ChatInfoPopupState::Loading {
        subject: ChatInfoSubject::Chat(1),
        title: "Alice".into(),
    };

    assert!(!rendered_screen(&state, 100, 40).contains("close"));
}

#[test]
fn failed_popup_has_no_footer() {
    let state = ChatInfoPopupState::Error {
        title: "Alice".into(),
    };

    assert!(!rendered_screen(&state, 100, 40).contains("close"));
}

#[test]
fn short_terminal_shows_the_top_and_the_scroll_hint() {
    let screen = rendered_screen(&channel_state(), 100, 12);

    assert!(screen.contains("Title"));
    assert!(!screen.contains("Auto-delete"));
    assert!(screen.contains("j/k scroll, Enter open chat, q, Esc or I close"));
}

#[test]
fn scrolling_to_the_end_on_a_short_terminal_shows_the_bottom() {
    let mut scroll = PopupScroll::default();
    for _ in 0..100 {
        scroll.scroll_down();
    }

    let screen = scrolled_screen(&channel_state(), 12, &mut scroll);

    assert!(!screen.contains("Title"));
    assert!(screen.contains("Auto-delete"));
    assert!(screen.contains("j/k scroll, Enter open chat, q, Esc or I close"));
}

#[test]
fn title_shows_only_chat_info_label() {
    let state = loaded("3 members", group_with_description("About".into()));
    let mut terminal = Terminal::new(TestBackend::new(100, 40)).unwrap();
    terminal
        .draw(|frame| {
            render_chat_info_popup(frame, frame.area(), &state, &mut PopupScroll::default());
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let rect = popup_utils::rendered_border_rect(buffer).unwrap();
    let top_border: String = (rect.x..rect.right())
        .map(|x| buffer[(x, rect.y)].symbol())
        .collect();

    assert!(top_border.contains(" Chat Info "));
    assert!(!top_border.contains("Title"));
}
