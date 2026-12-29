//! Rendering keeps each popup's scroll within what there is to scroll.

use ratatui::{backend::TestBackend, Terminal};

use super::super::render;
use crate::domain::{
    chat_info_state::{tests::sample_chat_info, ChatInfoPopupState, ChatInfoSubject},
    keymap::{KeyContext, Keymap},
    message_info_state::{MessageInfo, MessageInfoPopupState, ViewerDetail},
    shell_state::ShellState,
};

const PRESSES_PAST_THE_END: usize = 500;

fn draw(state: &mut ShellState, height: u16) -> String {
    let groups = Keymap::default().help_groups(KeyContext::Messages);
    let mut terminal = Terminal::new(TestBackend::new(100, height)).unwrap();
    terminal
        .draw(|frame| render(frame, state, &groups, ""))
        .unwrap();
    let buffer = terminal.backend().buffer();
    buffer.content().iter().map(|cell| cell.symbol()).collect()
}

#[test]
fn help_scrolled_past_the_end_stops_at_its_last_hotkey() {
    let mut state = ShellState::default();
    state.show_help();
    for _ in 0..PRESSES_PAST_THE_END {
        state.help_scroll_mut().scroll_down();
    }

    let text = draw(&mut state, 24);

    let offset = usize::from(state.help_scroll().offset());
    assert!(0 < offset && offset < PRESSES_PAST_THE_END, "{offset}");
    assert!(text.contains("j/k scroll, q, ? or Esc close"), "{text}");
}

#[test]
fn help_that_fits_does_not_scroll() {
    let mut state = ShellState::default();
    state.show_help();
    state.help_scroll_mut().scroll_down();

    let text = draw(&mut state, 200);

    assert_eq!(state.help_scroll().offset(), 0);
    assert!(text.contains("Press q, ? or Esc to close"), "{text}");
}

#[test]
fn chat_info_scrolled_past_the_end_stops_at_its_last_row() {
    let mut state = ShellState::default();
    state.show_chat_info_loading(ChatInfoSubject::Chat(1), "Alice");
    state.set_chat_info_loaded(ChatInfoPopupState::Loaded(Box::new(sample_chat_info(
        "Alice",
    ))));
    for _ in 0..PRESSES_PAST_THE_END {
        state.chat_info_scroll_mut().scroll_down();
    }

    let text = draw(&mut state, 12);

    let offset = usize::from(state.chat_info_scroll().offset());
    assert!(0 < offset && offset < PRESSES_PAST_THE_END, "{offset}");
    assert!(
        text.contains("j/k scroll, Enter open chat, q, Esc or I close"),
        "{text}"
    );
}

#[test]
fn message_info_scrolled_past_the_end_stops_at_its_last_row() {
    let mut state = ShellState::default();
    state.show_message_info_loading(1, 42);
    state.set_message_info_loaded(MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![],
        viewers: (0..30)
            .map(|i| ViewerDetail {
                name: format!("Viewer {i}"),
                view_date: 1_700_000_000,
            })
            .collect(),
        read_date: None,
        edit_date: None,
    }));
    for _ in 0..PRESSES_PAST_THE_END {
        state.message_info_scroll_mut().scroll_down();
    }

    let text = draw(&mut state, 24);

    let offset = usize::from(state.message_info_scroll().offset());
    assert!(0 < offset && offset < PRESSES_PAST_THE_END, "{offset}");
    assert!(text.contains("Viewer 29"), "{text}");
}
