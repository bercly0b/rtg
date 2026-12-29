use super::*;
use crate::domain::{global_search_state::SearchedChat, message::MessageMedia};

#[test]
fn default_state_is_empty() {
    let state = OpenChatState::default();

    assert_eq!(state.ui_state(), OpenChatUiState::Empty);
    assert!(!state.is_open());
    assert!(state.messages().is_empty());
    assert_eq!(state.selected_index(), None);
    assert!(!state.is_refreshing());
    assert_eq!(state.message_source(), MessageSource::None);
}

#[test]
fn set_loading_transitions_correctly() {
    let mut state = OpenChatState::default();

    state.set_loading(42, "Test Chat".to_owned(), ChatType::Private);

    assert_eq!(state.chat_id(), Some(42));
    assert_eq!(state.chat_title(), "Test Chat");
    assert_eq!(state.chat_type(), ChatType::Private);
    assert_eq!(state.ui_state(), OpenChatUiState::Loading);
    assert_eq!(state.selected_index(), None);
    assert!(!state.is_refreshing());
    assert_eq!(state.message_source(), MessageSource::None);
}

#[test]
fn set_loading_stores_chat_type() {
    let mut state = OpenChatState::default();

    state.set_loading(1, "Group".to_owned(), ChatType::Group);
    assert_eq!(state.chat_type(), ChatType::Group);

    state.set_loading(2, "Channel".to_owned(), ChatType::Channel);
    assert_eq!(state.chat_type(), ChatType::Channel);
}

#[test]
fn clear_resets_chat_type() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Group".to_owned(), ChatType::Group);

    state.clear();

    assert_eq!(state.chat_type(), ChatType::Private);
}

#[test]
fn set_loading_resets_refreshing_and_source() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);
    state.set_ready(vec![message(1, "A")]);
    state.set_refreshing(true);
    state.set_message_source(MessageSource::Cache);

    state.set_loading(2, "Other Chat".to_owned(), ChatType::Private);

    assert!(!state.is_refreshing());
    assert_eq!(state.message_source(), MessageSource::None);
}

#[test]
fn set_ready_stores_messages_and_selects_last() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);

    state.set_ready(vec![message(1, "Hello"), message(2, "World")]);

    assert_eq!(state.ui_state(), OpenChatUiState::Ready);
    assert_eq!(state.messages().len(), 2);
    assert_eq!(state.selected_index(), Some(1));
}

#[test]
fn set_ready_with_empty_messages_has_no_selection() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);

    state.set_ready(vec![]);

    assert_eq!(state.ui_state(), OpenChatUiState::Ready);
    assert!(state.messages().is_empty());
    assert_eq!(state.selected_index(), None);
    assert_eq!(state.scroll_offset(), ScrollOffset::ZERO);
}

#[test]
fn set_error_transitions_to_error() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);

    state.set_error();

    assert_eq!(state.ui_state(), OpenChatUiState::Error);
}

#[test]
fn set_error_resets_refreshing_and_source() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);
    state.set_ready(vec![message(1, "A")]);
    state.set_refreshing(true);
    state.set_message_source(MessageSource::Cache);

    state.set_error();

    assert!(!state.is_refreshing());
    assert_eq!(state.message_source(), MessageSource::None);
}

#[test]
fn clear_resets_to_empty() {
    let mut state = OpenChatState::default();
    state.set_loading(1, "Chat".to_owned(), ChatType::Private);
    state.set_ready(vec![message(1, "Hi")]);
    state.set_refreshing(true);
    state.set_message_source(MessageSource::Cache);

    state.clear();

    assert_eq!(state.ui_state(), OpenChatUiState::Empty);
    assert!(!state.is_open());
    assert!(state.messages().is_empty());
    assert_eq!(state.selected_index(), None);
    assert!(!state.is_refreshing());
    assert_eq!(state.message_source(), MessageSource::None);
}

#[test]
fn default_state_has_no_topic_id() {
    let state = OpenChatState::default();
    assert_eq!(state.topic_id(), None);
}

#[test]
fn set_loading_clears_topic_id() {
    let mut state = OpenChatState::default();
    state.set_loading_with_topic(1, Some(77), "Forum".to_owned(), ChatType::Group);

    state.set_loading(2, "Plain".to_owned(), ChatType::Private);

    assert_eq!(state.topic_id(), None);
}

#[test]
fn set_loading_with_topic_stores_topic_id() {
    let mut state = OpenChatState::default();

    state.set_loading_with_topic(1, Some(77), "Forum > Topic".to_owned(), ChatType::Group);

    assert_eq!(state.chat_id(), Some(1));
    assert_eq!(state.topic_id(), Some(77));
    assert_eq!(state.chat_title(), "Forum > Topic");
    assert_eq!(state.ui_state(), OpenChatUiState::Loading);
}

#[test]
fn renaming_the_chat_keeps_the_title_of_a_topic_whose_forum_title_is_unknown() {
    let mut state = OpenChatState::default();
    state.set_loading_with_topic(1, Some(77), "Backend".to_owned(), ChatType::Group);

    state.rename_chat("Renamed".to_owned());

    assert_eq!(state.chat_title(), "Backend");
    assert_eq!(state.forum_title(), None);
}

#[test]
fn set_topic_title_names_the_topic_and_its_forum() {
    let mut state = OpenChatState::default();
    state.set_loading_with_topic(1, Some(77), "Forum".to_owned(), ChatType::Group);
    assert_eq!(state.forum_title(), None);

    state.set_topic_title("Topic".to_owned(), "Forum".to_owned());

    assert_eq!(state.chat_title(), "Topic");
    assert_eq!(state.forum_title(), Some("Forum"));
}

#[test]
fn switching_to_another_chat_forgets_the_forum_title() {
    let mut state = OpenChatState::default();
    state.set_loading_with_topic(1, Some(77), "Forum".to_owned(), ChatType::Group);
    state.set_topic_title("Topic".to_owned(), "Forum".to_owned());

    state.set_loading(2, "Plain".to_owned(), ChatType::Private);
    assert_eq!(state.forum_title(), None);

    state.set_topic_title("Topic".to_owned(), "Forum".to_owned());
    state.clear();
    assert_eq!(state.forum_title(), None);
}

#[test]
fn clear_resets_topic_id() {
    let mut state = OpenChatState::default();
    state.set_loading_with_topic(1, Some(77), "Forum".to_owned(), ChatType::Group);

    state.clear();

    assert_eq!(state.topic_id(), None);
}

#[test]
fn set_chat_identity_switches_chat_without_ui_transition() {
    let mut state = OpenChatState::default();
    state.set_loading_with_topic(1, Some(77), "Forum > Topic".to_owned(), ChatType::Group);
    state.set_ready(vec![message(1, "A")]);
    state.set_chat_subtitle(ChatSubtitle::Online);
    state
        .typing_state_mut()
        .add_action(5, "Bob".to_owned(), "typing".to_owned());
    state.set_all_messages_loaded(true);

    state.set_chat_identity(2, "Other".to_owned(), ChatType::Private);

    assert_eq!(state.chat_id(), Some(2));
    assert_eq!(state.topic_id(), None);
    assert_eq!(state.chat_title(), "Other");
    assert_eq!(state.chat_type(), ChatType::Private);
    assert_eq!(state.chat_subtitle(), &ChatSubtitle::None);
    assert!(state
        .typing_state()
        .format_label(ChatType::Private)
        .is_empty());
    assert!(!state.all_messages_loaded());
    assert_eq!(state.ui_state(), OpenChatUiState::Ready);
}

// ── the remembered in-chat search ──

fn search_of(chat_id: i64, topic_id: Option<i32>) -> GlobalSearchState {
    GlobalSearchState::in_chat(SearchedChat { chat_id, topic_id }, "Chat".to_owned())
}

fn chat_open_on_topic(topic_id: Option<i32>) -> OpenChatState {
    let mut state = OpenChatState::default();
    state.set_loading_with_topic(1, topic_id, "Chat".to_owned(), ChatType::Group);
    state.set_ready(vec![message(1, "a"), message(2, "b")]);
    state
}

#[test]
fn the_search_of_the_open_chat_is_remembered_until_it_is_taken() {
    let mut state = chat_open_on_topic(None);

    state.remember_search(search_of(1, None));

    assert_eq!(state.take_remembered_search(), Some(search_of(1, None)));
    assert_eq!(state.take_remembered_search(), None);
}

#[test]
fn a_search_of_another_chat_or_topic_or_a_global_one_is_not_remembered() {
    let mut state = chat_open_on_topic(Some(7));

    for search in [
        search_of(2, Some(7)),
        search_of(1, None),
        search_of(1, Some(8)),
        GlobalSearchState::default(),
    ] {
        state.remember_search(search);
        assert_eq!(state.take_remembered_search(), None);
    }
}

#[test]
fn the_search_outlives_a_jump_a_reload_and_a_sent_message() {
    let mut state = chat_open_on_topic(None);
    state.remember_search(search_of(1, None));

    state.start_jump(1);
    state.finish_jump(vec![message(1, "a")]);
    state.start_reload();
    state.set_ready(vec![message(1, "a")]);
    state.add_pending_message("hi".to_owned(), MessageMedia::None, None);

    assert!(state.take_remembered_search().is_some());
}

#[test]
fn opening_another_chat_or_topic_forgets_the_search() {
    let mut state = chat_open_on_topic(None);

    state.remember_search(search_of(1, None));
    state.set_loading(2, "Other".to_owned(), ChatType::Private);
    assert_eq!(state.take_remembered_search(), None);

    state.set_loading(1, "Chat".to_owned(), ChatType::Group);
    state.remember_search(search_of(1, None));
    state.set_loading_with_topic(1, Some(7), "Topic".to_owned(), ChatType::Group);
    assert_eq!(state.take_remembered_search(), None);
}
