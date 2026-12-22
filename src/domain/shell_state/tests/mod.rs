use super::*;
use crate::domain::chat::{ChatSummary, ChatType, OutgoingReadStatus};

mod chat_folders;
mod notification;
mod overlays;
mod update;

fn chat(id: i64, title: &str) -> ChatSummary {
    ChatSummary {
        chat_id: id,
        title: title.to_owned(),
        unread_count: 0,
        last_message_preview: None,
        last_message_unix_ms: None,
        is_pinned: false,
        is_archived: false,
        chat_type: ChatType::Private,
        last_message_sender: None,
        is_online: None,
        is_bot: false,
        outgoing_status: OutgoingReadStatus::default(),
        last_message_id: None,
        unread_reaction_count: 0,
        is_forum: false,
        unread_topic_count: None,
        warning_mark: None,
    }
}

#[test]
fn default_state_is_running() {
    let state = ShellState::default();
    assert!(state.is_running());
}

#[test]
fn default_connectivity_is_connecting() {
    let state = ShellState::default();
    assert_eq!(state.connectivity_status(), ConnectivityStatus::Connecting);
}

#[test]
fn default_active_pane_is_chat_list() {
    let state = ShellState::default();
    assert_eq!(state.active_pane(), ActivePane::ChatList);
}

#[test]
fn toggling_the_layout_flips_what_is_shown_and_pins_it_across_resizes() {
    let mut state = ShellState::default();
    state.set_window_width(80);
    assert_eq!(state.layout(), ColumnLayout::SingleColumn);

    state.toggle_layout();
    assert_eq!(state.layout(), ColumnLayout::TwoColumn);

    state.set_window_width(200);
    assert_eq!(state.layout(), ColumnLayout::TwoColumn);

    state.toggle_layout();
    assert_eq!(state.layout(), ColumnLayout::SingleColumn);
}

#[test]
fn auto_layout_follows_the_window_width_until_toggled() {
    let mut state = ShellState::default();
    state.set_window_width(80);
    assert_eq!(state.layout(), ColumnLayout::SingleColumn);

    state.set_window_width(200);
    assert_eq!(state.layout(), ColumnLayout::TwoColumn);
}

#[test]
fn configured_columns_override_the_window_width() {
    let mut state = ShellState::default().with_layout_columns(LayoutColumns::One);
    state.set_window_width(200);
    assert_eq!(state.layout(), ColumnLayout::SingleColumn);
}

#[test]
fn stop_sets_running_to_false() {
    let mut state = ShellState::default();
    state.stop();
    assert!(!state.is_running());
}

#[test]
fn set_connectivity_status_updates_value() {
    let mut state = ShellState::default();
    state.set_connectivity_status(ConnectivityStatus::Connected);
    assert_eq!(state.connectivity_status(), ConnectivityStatus::Connected);
}

#[test]
fn set_active_pane_switches_pane() {
    let mut state = ShellState::default();
    state.set_active_pane(ActivePane::Messages);
    assert_eq!(state.active_pane(), ActivePane::Messages);

    state.set_active_pane(ActivePane::MessageInput);
    assert_eq!(state.active_pane(), ActivePane::MessageInput);
}

#[test]
fn with_initial_chat_list_empty_falls_back_to_default() {
    let state = ShellState::with_initial_chat_list(vec![]);
    assert!(state.is_running());
    assert_eq!(state.connectivity_status(), ConnectivityStatus::Connecting);
    assert_eq!(state.active_pane(), ActivePane::ChatList);
}

#[test]
fn with_initial_chat_list_non_empty_populates_chats() {
    let chats = vec![chat(1, "Alice"), chat(2, "Bob")];
    let state = ShellState::with_initial_chat_list(chats);
    assert!(state.is_running());
    assert_eq!(state.chat_list().chats().len(), 2);
}

#[test]
fn message_input_mut_allows_mutation() {
    let mut state = ShellState::default();
    state.message_input_mut().insert_char('a');
    assert_eq!(state.message_input().text(), "a");
}

#[test]
fn key_context_follows_the_focused_pane() {
    let mut state = ShellState::default();
    assert_eq!(state.key_context(), KeyContext::ChatList);

    state.set_active_pane(ActivePane::Messages);
    assert_eq!(state.key_context(), KeyContext::Messages);

    state.set_active_pane(ActivePane::MessageInput);
    assert_eq!(state.key_context(), KeyContext::Messages);
}

#[test]
fn key_context_is_forum_topic_list_while_topics_replace_the_chat_list() {
    let mut state = ShellState::default();
    state.enter_forum(100, "Forum");
    assert_eq!(state.key_context(), KeyContext::ForumTopicList);

    state.set_active_pane(ActivePane::Messages);
    assert_eq!(state.key_context(), KeyContext::Messages);
}

#[test]
fn forum_topic_list_none_by_default() {
    let state = ShellState::default();
    assert!(state.forum_topic_list().is_none());
}

#[test]
fn enter_forum_installs_loading_topic_list() {
    let mut state = ShellState::default();
    state.enter_forum(100, "Topics");

    let list = state.forum_topic_list().expect("topic list should exist");
    assert_eq!(list.parent_chat_id(), 100);
    assert_eq!(list.parent_chat_title(), "Topics");
    assert_eq!(
        list.ui_state(),
        crate::domain::forum_topic_list_state::ForumTopicListUiState::Loading
    );
}

#[test]
fn enter_forum_preserves_root_chat_list_state() {
    let chats = vec![chat(1, "Alice"), chat(2, "Bob")];
    let mut state = ShellState::with_initial_chat_list(chats.clone());
    state.chat_list_mut().select_next();
    let prior_selection = state.chat_list().selected_chat().map(|c| c.chat_id);

    state.enter_forum(100, "Forum");

    assert_eq!(state.chat_list().chats(), chats.as_slice());
    assert_eq!(
        state.chat_list().selected_chat().map(|c| c.chat_id),
        prior_selection
    );
}

#[test]
fn leave_forum_clears_topic_list_without_touching_root_chat_list() {
    let chats = vec![chat(1, "Alice"), chat(2, "Bob")];
    let mut state = ShellState::with_initial_chat_list(chats.clone());
    state.chat_list_mut().select_next();
    let prior_selection = state.chat_list().selected_chat().map(|c| c.chat_id);
    state.enter_forum(100, "Forum");

    state.leave_forum();

    assert!(state.forum_topic_list().is_none());
    assert_eq!(state.chat_list().chats(), chats.as_slice());
    assert_eq!(
        state.chat_list().selected_chat().map(|c| c.chat_id),
        prior_selection
    );
}

#[test]
fn open_topic_is_closed_returns_false_when_no_topic_open() {
    let state = ShellState::default();
    assert!(!state.open_topic_is_closed());
}

#[test]
fn open_topic_is_closed_reflects_topic_summary_flag() {
    use crate::domain::forum_topic::ForumTopicSummary;
    let mut closed = ForumTopicSummary {
        chat_id: 100,
        topic_id: 7,
        name: "Backend".to_owned(),
        is_general: false,
        is_closed: true,
        is_hidden: false,
        is_pinned: false,
        unread_count: 0,
        last_message_preview: None,
        last_message_unix_ms: None,
        last_message_id: None,
        order: 0,
    };

    let mut state = ShellState::default();
    state.enter_forum(100, "Forum");
    state
        .forum_topic_list_mut()
        .unwrap()
        .set_ready(vec![closed.clone()]);
    state
        .open_chat_mut()
        .set_loading_with_topic(100, Some(7), "x".to_owned(), ChatType::Group);

    assert!(state.open_topic_is_closed());

    closed.is_closed = false;
    state
        .forum_topic_list_mut()
        .unwrap()
        .set_ready(vec![closed]);
    assert!(!state.open_topic_is_closed());
}
