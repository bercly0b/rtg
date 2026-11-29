use super::*;

fn messages(ids: std::ops::RangeInclusive<i64>) -> Vec<Message> {
    ids.map(|id| message(id, "msg")).collect()
}

fn ids(state: &OpenChatState) -> Vec<i64> {
    state.messages().iter().map(|m| m.id).collect()
}

fn live_state(loaded: Vec<Message>) -> OpenChatState {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);
    state.set_ready(loaded);
    state.set_message_source(MessageSource::Live);
    state
}

/// A chat opened by a message jump on message 50, with 40..=60 loaded.
fn jumped_state() -> OpenChatState {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);
    state.start_jump(50);
    assert!(state.finish_jump(messages(40..=60)));
    state
}

// ── message jump ──

#[test]
fn start_jump_shows_loading_until_the_window_arrives() {
    let mut state = live_state(messages(1..=10));

    state.start_jump(500);

    assert_eq!(state.ui_state(), OpenChatUiState::Loading);
    assert!(state.messages().is_empty());
    assert_eq!(state.pending_jump(), Some(500));
    assert_eq!(state.chat_title(), "Chat");
}

#[test]
fn finish_jump_selects_the_target_and_centres_it() {
    let state = jumped_state();

    assert_eq!(state.ui_state(), OpenChatUiState::Ready);
    assert_eq!(state.selected_message().map(|m| m.id), Some(50));
    assert_eq!(state.scroll_offset(), ScrollOffset::CENTER_SELECTED);
    assert_eq!(state.pending_jump(), None);
    assert!(!state.at_latest());
}

#[test]
fn finish_jump_refuses_a_window_without_the_target() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);
    state.start_jump(50);

    assert!(!state.finish_jump(messages(60..=70)));

    assert_eq!(state.ui_state(), OpenChatUiState::Loading);
    assert_eq!(state.pending_jump(), Some(50));
}

#[test]
fn opening_another_chat_drops_the_pending_jump() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);
    state.start_jump(50);

    state.set_loading(2, "Other".to_owned(), ChatType::Private);

    assert_eq!(state.pending_jump(), None);
    assert!(!state.finish_jump(messages(40..=60)));
}

#[test]
fn a_chat_opened_at_the_latest_messages_is_at_latest() {
    let mut state = jumped_state();

    state.set_loading(1, "Chat".to_owned(), ChatType::Private);
    state.set_ready(messages(1..=10));

    assert!(state.at_latest());
}

#[test]
fn select_message_moves_the_selection_to_a_loaded_message() {
    let mut state = live_state(messages(1..=30));

    assert!(state.select_message(7));

    assert_eq!(state.selected_message().map(|m| m.id), Some(7));
    assert_eq!(state.scroll_offset(), ScrollOffset::CENTER_SELECTED);
    assert!(state.at_latest());
}

#[test]
fn select_message_reports_a_message_that_is_not_loaded() {
    let mut state = live_state(messages(1..=30));

    assert!(!state.select_message(700));

    assert_eq!(state.selected_message().map(|m| m.id), Some(30));
}

#[test]
fn start_reload_returns_to_loading_the_latest_messages() {
    let mut state = jumped_state();
    state.set_all_messages_loaded(true);

    state.start_reload();

    assert_eq!(state.ui_state(), OpenChatUiState::Loading);
    assert!(state.messages().is_empty());
    assert!(state.at_latest());
    assert!(!state.all_messages_loaded());
    assert_eq!(state.chat_id(), Some(1));
}

// ── newer pages ──

#[test]
fn needs_newer_messages_near_the_bottom_of_a_jump_window() {
    let mut state = jumped_state();
    assert!(!state.needs_newer_messages());

    state.selected_index = Some(17);

    assert!(state.needs_newer_messages());
    assert_eq!(state.newest_message_id(), Some(60));
}

#[test]
fn needs_newer_messages_is_false_at_latest() {
    let state = live_state(messages(1..=10));

    assert!(!state.needs_newer_messages());
}

#[test]
fn append_newer_messages_extends_the_window_without_moving_the_selection() {
    let mut state = jumped_state();
    state.set_scroll_offset(ScrollOffset { item: 5, line: 1 });

    state.append_newer_messages(messages(60..=70));

    assert_eq!(ids(&state), (40..=70).collect::<Vec<_>>());
    assert_eq!(state.selected_message().map(|m| m.id), Some(50));
    assert_eq!(state.scroll_offset(), ScrollOffset { item: 5, line: 1 });
    assert!(!state.at_latest());
}

#[test]
fn append_newer_messages_with_nothing_newer_reaches_latest() {
    let mut state = jumped_state();

    state.append_newer_messages(vec![message(60, "msg")]);

    assert_eq!(ids(&state), (40..=60).collect::<Vec<_>>());
    assert!(state.at_latest());
}

#[test]
fn older_pages_do_not_overflow_the_centre_sentinel() {
    let mut state = jumped_state();

    state.prepend_older_messages(messages(30..=39));

    assert_eq!(state.scroll_offset(), ScrollOffset::CENTER_SELECTED);
    assert_eq!(state.selected_message().map(|m| m.id), Some(50));
}

// ── refresh of a jump window ──

#[test]
fn refresh_window_replaces_the_covered_part_and_keeps_the_rest() {
    let mut state = jumped_state();
    state.set_scroll_offset(ScrollOffset { item: 8, line: 0 });
    let mut window = messages(45..=55);
    window.retain(|m| m.id != 47);
    window[1].text = "edited".to_owned();

    state.refresh_window(window);

    let mut expected: Vec<i64> = (40..=60).collect();
    expected.retain(|&id| id != 47);
    assert_eq!(ids(&state), expected);
    assert_eq!(state.messages()[6].text, "edited");
    assert_eq!(state.selected_message().map(|m| m.id), Some(50));
    assert_eq!(state.scroll_offset(), ScrollOffset { item: 7, line: 0 });
    assert!(!state.at_latest());
}

#[test]
fn refresh_window_moves_the_selection_to_the_next_message_when_it_is_deleted() {
    let mut state = jumped_state();
    let mut window = messages(45..=55);
    window.retain(|m| m.id != 50);

    state.refresh_window(window);

    assert_eq!(state.selected_message().map(|m| m.id), Some(51));
}

#[test]
fn refresh_window_ignores_a_window_apart_from_the_loaded_history() {
    let mut state = jumped_state();

    state.refresh_window(messages(100..=120));

    assert_eq!(ids(&state), (40..=60).collect::<Vec<_>>());
}

// ── refresh at latest ──

#[test]
fn update_messages_keeps_loaded_older_pages() {
    let mut state = live_state(messages(51..=100));
    state.prepend_older_messages(messages(1..=50));
    state.selected_index = Some(20);
    state.set_scroll_offset(ScrollOffset { item: 15, line: 0 });
    state.set_all_messages_loaded(true);

    state.update_messages(messages(52..=101));

    assert_eq!(ids(&state), (1..=101).collect::<Vec<_>>());
    assert_eq!(state.selected_message().map(|m| m.id), Some(21));
    assert_eq!(state.scroll_offset(), ScrollOffset { item: 15, line: 0 });
    assert!(state.all_messages_loaded());
}

#[test]
fn update_messages_drops_messages_deleted_from_the_latest_ones() {
    let mut state = live_state(messages(51..=100));
    state.prepend_older_messages(messages(1..=50));

    state.update_messages(messages(50..=99));

    assert_eq!(ids(&state), (1..=99).collect::<Vec<_>>());
}

#[test]
fn update_messages_replaces_history_it_does_not_touch() {
    let mut state = live_state(messages(51..=100));
    state.prepend_older_messages(messages(1..=50));
    state.set_all_messages_loaded(true);

    state.update_messages(messages(201..=250));

    assert_eq!(ids(&state), (201..=250).collect::<Vec<_>>());
    assert!(!state.all_messages_loaded());
}

#[test]
fn update_messages_replaces_a_cached_preview() {
    let mut state = live_state(messages(1..=100));
    state.set_message_source(MessageSource::Cache);

    state.update_messages(messages(51..=100));

    assert_eq!(ids(&state), (51..=100).collect::<Vec<_>>());
}

// ── sending from a jump window ──

#[test]
fn a_pending_message_resets_a_jump_window_to_the_latest_messages() {
    let mut state = jumped_state();
    state.set_all_messages_loaded(true);

    let pending_id = state.add_pending_message(
        "hi".to_owned(),
        crate::domain::message::MessageMedia::None,
        None,
    );

    assert_eq!(ids(&state), vec![pending_id]);
    assert!(state.at_latest());
    assert!(!state.all_messages_loaded());
    assert_eq!(state.selected_message().map(|m| m.id), Some(pending_id));
}
