use super::*;

#[test]
fn help_not_visible_by_default() {
    let state = ShellState::default();
    assert!(!state.help_visible());
}

#[test]
fn show_help_makes_it_visible() {
    let mut state = ShellState::default();
    state.show_help();
    assert!(state.help_visible());
}

#[test]
fn hide_help_makes_it_invisible() {
    let mut state = ShellState::default();
    state.show_help();
    state.hide_help();
    assert!(!state.help_visible());
}

#[test]
fn chat_info_popup_none_by_default() {
    let state = ShellState::default();
    assert!(state.chat_info_popup().is_none());
}

#[test]
fn show_chat_info_loading_creates_popup() {
    let mut state = ShellState::default();
    state.show_chat_info_loading(ChatInfoSubject::Chat(1), "Alice");
    assert!(state.chat_info_popup().is_some());
    assert_eq!(state.chat_info_popup().unwrap().title(), "Alice");
}

#[test]
fn close_chat_info_popup_clears_state() {
    let mut state = ShellState::default();
    state.show_chat_info_loading(ChatInfoSubject::Chat(1), "Alice");
    state.close_chat_info_popup();
    assert!(state.chat_info_popup().is_none());
}

#[test]
fn set_chat_info_loaded_updates_popup() {
    use crate::domain::chat_info_state::{tests::sample_chat_info, ChatInfoPopupState};
    let mut state = ShellState::default();
    state.show_chat_info_loading(ChatInfoSubject::Chat(1), "Alice");
    state.set_chat_info_loaded(ChatInfoPopupState::Loaded(Box::new(sample_chat_info(
        "Alice",
    ))));
    match state.chat_info_popup().unwrap() {
        ChatInfoPopupState::Loaded(info) => assert_eq!(info.title, "Alice"),
        _ => panic!("expected Loaded state"),
    }
}

#[test]
fn command_popup_none_by_default() {
    let state = ShellState::default();
    assert!(state.command_popup().is_none());
}

#[test]
fn open_command_popup_creates_state() {
    use crate::domain::command_popup_state::CommandPopupKind;
    let mut state = ShellState::default();
    state.open_command_popup("Recording", CommandPopupKind::Recording);
    assert!(state.command_popup().is_some());
    assert_eq!(state.command_popup().unwrap().title(), "Recording");
}

#[test]
fn close_command_popup_clears_state() {
    use crate::domain::command_popup_state::CommandPopupKind;
    let mut state = ShellState::default();
    state.open_command_popup("Recording", CommandPopupKind::Recording);
    state.close_command_popup();
    assert!(state.command_popup().is_none());
}

#[test]
fn command_popup_mut_allows_mutation() {
    use crate::domain::command_popup_state::CommandPopupKind;
    let mut state = ShellState::default();
    state.open_command_popup("Test", CommandPopupKind::Recording);
    state
        .command_popup_mut()
        .unwrap()
        .push_line("output".into());
    assert_eq!(
        state.command_popup().unwrap().visible_lines(20),
        vec!["output"]
    );
}

#[test]
fn message_info_popup_none_by_default() {
    let state = ShellState::default();
    assert!(state.message_info_popup().is_none());
}

#[test]
fn show_message_info_loading_creates_popup() {
    let mut state = ShellState::default();
    state.show_message_info_loading(1, 42);
    assert!(state.message_info_popup().is_some());
    assert_eq!(state.message_info_popup().unwrap().ids(), Some((1, 42)));
}

#[test]
fn close_message_info_popup_clears_state() {
    let mut state = ShellState::default();
    state.show_message_info_loading(1, 42);
    state.close_message_info_popup();
    assert!(state.message_info_popup().is_none());
}

#[test]
fn set_message_info_loaded_updates_popup() {
    use crate::domain::message_info_state::{MessageInfo, MessageInfoPopupState};
    let mut state = ShellState::default();
    state.show_message_info_loading(1, 42);
    state.set_message_info_loaded(MessageInfoPopupState::Loaded(MessageInfo {
        author: None,
        reactions: vec![],
        reaction_counts: vec![],
        viewers: vec![],
        read_date: None,
        edit_date: Some(1700000000),
    }));
    match state.message_info_popup().unwrap() {
        MessageInfoPopupState::Loaded(info) => {
            assert_eq!(info.edit_date, Some(1700000000));
        }
        _ => panic!("expected Loaded state"),
    }
}

#[test]
fn reaction_picker_none_by_default() {
    let state = ShellState::default();
    assert!(state.reaction_picker().is_none());
}

#[test]
fn show_reaction_picker_loading_creates_picker() {
    let mut state = ShellState::default();
    state.show_reaction_picker_loading(1, 42);
    assert!(state.reaction_picker().is_some());
    assert_eq!(state.reaction_picker().unwrap().ids(), Some((1, 42)));
}

#[test]
fn close_reaction_picker_clears_state() {
    let mut state = ShellState::default();
    state.show_reaction_picker_loading(1, 42);
    state.close_reaction_picker();
    assert!(state.reaction_picker().is_none());
}

#[test]
fn set_reaction_picker_updates_state() {
    use crate::domain::reaction_picker_state::{
        AvailableReaction, ReactionPickerData, ReactionPickerState,
    };
    let mut state = ShellState::default();
    state.show_reaction_picker_loading(1, 42);
    state.set_reaction_picker(ReactionPickerState::Ready(ReactionPickerData::new(
        vec![AvailableReaction {
            emoji: "👍".into(),
            needs_premium: false,
            is_chosen: false,
        }],
        1,
        42,
    )));
    match state.reaction_picker().unwrap() {
        ReactionPickerState::Ready(data) => {
            assert_eq!(data.items.len(), 1);
        }
        _ => panic!("expected Ready state"),
    }
}

#[test]
fn reaction_picker_mut_allows_mutation() {
    use crate::domain::reaction_picker_state::{
        AvailableReaction, ReactionPickerData, ReactionPickerState,
    };
    let mut state = ShellState::default();
    state.set_reaction_picker(ReactionPickerState::Ready(ReactionPickerData::new(
        vec![
            AvailableReaction {
                emoji: "👍".into(),
                needs_premium: false,
                is_chosen: false,
            },
            AvailableReaction {
                emoji: "❤".into(),
                needs_premium: false,
                is_chosen: false,
            },
        ],
        1,
        42,
    )));
    if let Some(data) = state.reaction_picker_mut().and_then(|p| p.data_mut()) {
        data.select_next();
    }
    match state.reaction_picker().unwrap() {
        ReactionPickerState::Ready(data) => {
            assert_eq!(data.selected_index, 1);
        }
        _ => panic!("expected Ready state"),
    }
}

#[test]
fn opening_help_starts_at_the_top() {
    let mut state = ShellState::default();
    state.show_help();
    state.help_scroll_mut().scroll_down();
    state.hide_help();

    state.show_help();

    assert_eq!(state.help_scroll().offset(), 0);
}

#[test]
fn opening_chat_info_starts_at_the_top() {
    let mut state = ShellState::default();
    state.show_chat_info_loading(ChatInfoSubject::Chat(1), "Alice");
    state.chat_info_scroll_mut().scroll_down();
    state.close_chat_info_popup();

    state.show_chat_info_loading(ChatInfoSubject::Chat(1), "Alice");

    assert_eq!(state.chat_info_scroll().offset(), 0);
}

#[test]
fn loaded_chat_info_starts_at_the_top() {
    use crate::domain::chat_info_state::{tests::sample_chat_info, ChatInfoPopupState};
    let mut state = ShellState::default();
    state.show_chat_info_loading(ChatInfoSubject::Chat(1), "Alice");
    state.chat_info_scroll_mut().scroll_down();

    state.set_chat_info_loaded(ChatInfoPopupState::Loaded(Box::new(sample_chat_info(
        "Alice",
    ))));

    assert_eq!(state.chat_info_scroll().offset(), 0);
}

#[test]
fn opening_message_info_starts_at_the_top() {
    let mut state = ShellState::default();
    state.show_message_info_loading(1, 42);
    state.message_info_scroll_mut().scroll_down();
    state.close_message_info_popup();

    state.show_message_info_loading(1, 42);

    assert_eq!(state.message_info_scroll().offset(), 0);
}

#[test]
fn loaded_message_info_starts_at_the_top() {
    use crate::domain::message_info_state::MessageInfoPopupState;
    let mut state = ShellState::default();
    state.show_message_info_loading(1, 42);
    state.message_info_scroll_mut().scroll_down();

    state.set_message_info_loaded(MessageInfoPopupState::Error);

    assert_eq!(state.message_info_scroll().offset(), 0);
}
