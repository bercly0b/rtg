use super::*;
use crate::domain::chat::{ChatType, OutgoingReadStatus};

fn chat(chat_id: i64, title: &str) -> ChatSummary {
    ChatSummary {
        chat_id,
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
fn default_state_is_loading_without_selection() {
    let state = ChatListState::default();

    assert_eq!(state.ui_state(), ChatListUiState::Loading);
    assert!(state.chats().is_empty());
    assert_eq!(state.selected_index(), None);
}

#[test]
fn set_ready_with_data_sets_ready_and_selects_first_item() {
    let mut state = ChatListState::default();

    state.set_ready(vec![chat(1, "General"), chat(2, "Backend")]);

    assert_eq!(state.ui_state(), ChatListUiState::Ready);
    assert_eq!(state.selected_index(), Some(0));
    assert_eq!(state.selected_chat().map(|item| item.chat_id), Some(1));
}

#[test]
fn set_ready_with_empty_list_transitions_to_empty_state() {
    let mut state = ChatListState::default();

    state.set_ready(vec![]);

    assert_eq!(state.ui_state(), ChatListUiState::Empty);
    assert!(state.chats().is_empty());
    assert_eq!(state.selected_index(), None);
}

#[test]
fn set_error_clears_items_and_selection() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General")]);

    state.set_error();

    assert_eq!(state.ui_state(), ChatListUiState::Error);
    assert!(state.chats().is_empty());
    assert_eq!(state.selected_index(), None);
}

#[test]
fn set_loading_clears_items_and_selection() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General")]);

    state.set_loading();

    assert_eq!(state.ui_state(), ChatListUiState::Loading);
    assert!(state.chats().is_empty());
    assert_eq!(state.selected_index(), None);
}

#[test]
fn selection_moves_within_bounds() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General"), chat(2, "Backend")]);

    state.select_next();
    state.select_next();
    state.select_previous();

    assert_eq!(state.selected_index(), Some(0));
    assert_eq!(state.selected_chat().map(|item| item.chat_id), Some(1));
}

#[test]
fn set_ready_preserves_selection_by_chat_id() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General"), chat(2, "Backend"), chat(3, "Ops")]);
    state.select_next();

    state.set_ready(vec![
        chat(8, "Infra"),
        chat(2, "Backend"),
        chat(9, "Design"),
    ]);

    assert_eq!(state.selected_chat().map(|item| item.chat_id), Some(2));
    assert_eq!(state.selected_index(), Some(1));
}

#[test]
fn set_ready_falls_back_to_first_when_previous_selection_disappears() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General"), chat(2, "Backend")]);
    state.select_next();

    state.set_ready(vec![chat(10, "Infra"), chat(11, "Design")]);

    assert_eq!(state.selected_index(), Some(0));
    assert_eq!(state.selected_chat().map(|item| item.chat_id), Some(10));
}

#[test]
fn with_initial_chats_starts_ready_when_data_present() {
    let state = ChatListState::with_initial_chats(vec![chat(1, "Alpha"), chat(2, "Beta")]);

    assert_eq!(state.ui_state(), ChatListUiState::Ready);
    assert_eq!(state.chats().len(), 2);
    assert_eq!(state.selected_index(), Some(0));
    assert_eq!(state.selected_chat().map(|c| c.chat_id), Some(1));
}

#[test]
fn with_initial_chats_falls_back_to_loading_when_empty() {
    let state = ChatListState::with_initial_chats(vec![]);

    assert_eq!(state.ui_state(), ChatListUiState::Loading);
    assert!(state.chats().is_empty());
    assert_eq!(state.selected_index(), None);
}

#[test]
fn set_ready_with_selection_hint_preserves_selection_across_reload() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General"), chat(2, "Backend")]);
    state.select_next();

    state.set_loading();
    state.set_ready_with_selection_hint(
        vec![chat(10, "Infra"), chat(2, "Backend"), chat(11, "Design")],
        Some(2),
    );

    assert_eq!(state.selected_index(), Some(1));
    assert_eq!(state.selected_chat().map(|item| item.chat_id), Some(2));
}

fn chat_with_unread(chat_id: i64, title: &str, unread_count: u32) -> ChatSummary {
    let mut c = chat(chat_id, title);
    c.unread_count = unread_count;
    c
}

#[test]
fn select_first_moves_to_index_zero() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "Alpha"), chat(2, "Beta"), chat(3, "Gamma")]);
    state.select_next();
    state.select_next();
    assert_eq!(state.selected_index(), Some(2));

    state.select_first();
    assert_eq!(state.selected_index(), Some(0));
    assert_eq!(state.selected_chat().map(|c| c.chat_id), Some(1));
}

#[test]
fn select_first_noop_on_empty_list() {
    let mut state = ChatListState::default();
    state.select_first();
    assert_eq!(state.selected_index(), None);
}

#[test]
fn clear_selected_chat_unread_zeroes_counter() {
    let mut state = ChatListState::default();
    state.set_ready(vec![
        chat_with_unread(1, "General", 3),
        chat_with_unread(2, "Backend", 7),
    ]);
    state.select_next(); // select chat 2

    state.clear_selected_chat_unread();

    assert_eq!(state.selected_chat().unwrap().unread_count, 0);
    // chat 1 remains unchanged
    assert_eq!(state.chats()[0].unread_count, 3);
}

#[test]
fn clear_selected_chat_unread_noop_without_selection() {
    let mut state = ChatListState::default();
    state.clear_selected_chat_unread(); // should not panic
}

fn forum_chat_with_topics(chat_id: i64, title: &str, unread_topic_count: u32) -> ChatSummary {
    let mut c = chat(chat_id, title);
    c.is_forum = true;
    c.unread_topic_count = Some(unread_topic_count);
    c
}

#[test]
fn mark_forum_topic_read_decrements_by_one_and_saturates() {
    let mut state = ChatListState::default();
    state.set_ready(vec![
        forum_chat_with_topics(1, "Forum", 2),
        forum_chat_with_topics(2, "Other", 3),
    ]);

    state.mark_forum_topic_read(1);
    assert_eq!(state.chats()[0].unread_topic_count, Some(1));
    // unrelated forum is untouched
    assert_eq!(state.chats()[1].unread_topic_count, Some(3));

    // decrementing past zero saturates rather than wrapping
    state.mark_forum_topic_read(1);
    state.mark_forum_topic_read(1);
    assert_eq!(state.chats()[0].unread_topic_count, Some(0));
}

#[test]
fn mark_forum_topic_read_noop_when_count_unknown() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat_with_unread(1, "Plain", 5)]);
    state.mark_forum_topic_read(1); // no topic count to decrement
    assert_eq!(state.chats()[0].unread_topic_count, None);
    assert_eq!(state.chats()[0].unread_count, 5);
}

#[test]
fn mark_forum_topic_read_noop_for_unknown_chat() {
    let mut state = ChatListState::default();
    state.set_ready(vec![forum_chat_with_topics(1, "Forum", 2)]);
    state.mark_forum_topic_read(999); // should not panic or change anything
    assert_eq!(state.chats()[0].unread_topic_count, Some(2));
}

#[test]
fn clear_selected_chat_unread_zeroes_forum_topic_count() {
    let mut state = ChatListState::default();
    state.set_ready(vec![forum_chat_with_topics(1, "Forum", 4)]);
    state.clear_selected_chat_unread();
    assert_eq!(state.chats()[0].unread_topic_count, Some(0));
}

#[test]
fn select_chat_moves_selection_to_a_listed_chat() {
    let mut state = ChatListState::with_initial_chats(vec![chat(1, "Alice"), chat(2, "Bob")]);

    state.select_chat(2);

    assert_eq!(state.selected_chat().map(|c| c.chat_id), Some(2));
}

#[test]
fn select_chat_keeps_selection_for_an_unlisted_chat() {
    let mut state = ChatListState::with_initial_chats(vec![chat(1, "Alice"), chat(2, "Bob")]);

    state.select_chat(99);

    assert_eq!(state.selected_chat().map(|c| c.chat_id), Some(1));
}

#[test]
fn select_by_query_finds_match_forward() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "Alice"), chat(2, "Bob"), chat(3, "Charlie")]);
    assert!(state.select_by_query("bob"));
    assert_eq!(state.selected_index(), Some(1));
}

#[test]
fn select_by_query_case_insensitive() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "Alice"), chat(2, "Bob")]);
    assert!(state.select_by_query("BOB"));
    assert_eq!(state.selected_index(), Some(1));
}

#[test]
fn select_by_query_wraps_around() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "Alice"), chat(2, "Bob"), chat(3, "Charlie")]);
    state.select_next();
    state.select_next(); // now at Charlie (index 2)
    assert!(state.select_by_query("alice"));
    assert_eq!(state.selected_index(), Some(0));
}

#[test]
fn select_by_query_no_match_returns_false() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "Alice"), chat(2, "Bob")]);
    assert!(!state.select_by_query("xyz"));
    assert_eq!(state.selected_index(), Some(0));
}

#[test]
fn select_by_query_empty_query_returns_false() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "Alice")]);
    assert!(!state.select_by_query(""));
}

#[test]
fn select_by_query_empty_list_returns_false() {
    let mut state = ChatListState::default();
    assert!(!state.select_by_query("alice"));
}

#[test]
fn select_by_query_substring_match() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "Alice Johnson"), chat(2, "Bob Smith")]);
    assert!(state.select_by_query("john"));
    assert_eq!(state.selected_index(), Some(0));
}

#[test]
fn needs_more_chats_true_when_near_end() {
    let chats: Vec<ChatSummary> = (1..=20).map(|i| chat(i, &format!("Chat {i}"))).collect();
    let mut state = ChatListState::default();
    state.set_ready(chats);

    for _ in 0..15 {
        state.select_next();
    }

    assert!(state.needs_more_chats());
}

#[test]
fn needs_more_chats_false_when_far_from_end() {
    let chats: Vec<ChatSummary> = (1..=50).map(|i| chat(i, &format!("Chat {i}"))).collect();
    let mut state = ChatListState::default();
    state.set_ready(chats);

    state.select_next();

    assert!(!state.needs_more_chats());
}

#[test]
fn needs_more_chats_false_when_all_loaded() {
    let chats: Vec<ChatSummary> = (1..=5).map(|i| chat(i, &format!("Chat {i}"))).collect();
    let mut state = ChatListState::default();
    state.set_all_chats_loaded(true);
    state.set_ready(chats);

    for _ in 0..4 {
        state.select_next();
    }

    assert!(!state.needs_more_chats());
}

#[test]
fn request_more_chats_increases_total_limit() {
    let mut state = ChatListState::default();
    assert_eq!(state.total_limit(), 50);

    state.request_more_chats();
    assert_eq!(state.total_limit(), 100);

    state.request_more_chats();
    assert_eq!(state.total_limit(), 150);
}

#[test]
fn set_loading_resets_pagination_state() {
    let mut state = ChatListState::default();
    state.set_all_chats_loaded(true);
    state.request_more_chats();

    state.set_loading();

    assert!(!state.all_chats_loaded());
    assert_eq!(state.total_limit(), 50);
}

#[test]
fn set_empty_marks_all_loaded() {
    let mut state = ChatListState::default();
    state.set_empty();
    assert!(state.all_chats_loaded());
}

#[test]
fn default_state_shows_main_list() {
    assert_eq!(ChatListState::default().kind(), ChatListKind::Main);
}

#[test]
fn switch_to_drops_chats_and_resets_pagination() {
    let mut state = ChatListState::with_initial_chats(vec![chat(1, "General")]);
    state.request_more_chats();
    state.set_all_chats_loaded(true);

    state.switch_to(ChatListKind::Folder(3));

    assert_eq!(state.kind(), ChatListKind::Folder(3));
    assert_eq!(state.ui_state(), ChatListUiState::Loading);
    assert!(state.chats().is_empty());
    assert_eq!(state.selected_index(), None);
    assert!(!state.all_chats_loaded());
    assert_eq!(state.total_limit(), DEFAULT_CHAT_PAGE_SIZE);
}

#[test]
fn remove_selected_chat_moves_cursor_to_next_chat() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General"), chat(2, "Backend"), chat(3, "Ops")]);
    state.select_next();

    state.remove_selected_chat();

    let ids: Vec<i64> = state.chats().iter().map(|c| c.chat_id).collect();
    assert_eq!(ids, vec![1, 3]);
    assert_eq!(state.selected_chat().map(|c| c.chat_id), Some(3));
    assert_eq!(state.ui_state(), ChatListUiState::Ready);
}

#[test]
fn remove_selected_chat_empties_list_without_marking_all_loaded() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General")]);

    state.remove_selected_chat();

    assert_eq!(state.ui_state(), ChatListUiState::Empty);
    assert_eq!(state.selected_index(), None);
    assert!(!state.all_chats_loaded());
}

#[test]
fn set_selected_chat_archived_updates_only_selected_chat() {
    let mut state = ChatListState::default();
    state.set_ready(vec![chat(1, "General"), chat(2, "Backend")]);

    state.set_selected_chat_archived(true);

    assert!(state.chats()[0].is_archived);
    assert!(!state.chats()[1].is_archived);
}
