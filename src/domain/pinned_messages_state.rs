use super::global_search_state::{FoundMessage, FoundMessagesPage, SearchedChat};

/// The popup of the pinned messages of a chat, or of a forum topic of it:
/// the pages loaded so far, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedMessagesState {
    chat: SearchedChat,
    /// The name of the topic whose pinned messages are shown; `None` for a
    /// whole chat.
    topic_name: Option<String>,
    messages: Vec<FoundMessage>,
    /// Offset of the page after the loaded ones.
    next_offset: Option<String>,
    /// Offset of the page that has not arrived yet.
    awaited: Option<String>,
    selected: usize,
}

impl PinnedMessagesState {
    /// The popup of `chat` waiting for its first page.
    pub fn loading(chat: SearchedChat, topic_name: Option<String>) -> Self {
        Self {
            chat,
            topic_name,
            messages: Vec::new(),
            next_offset: None,
            awaited: Some(String::new()),
            selected: 0,
        }
    }

    pub fn chat(&self) -> SearchedChat {
        self.chat
    }

    pub fn topic_name(&self) -> Option<&str> {
        self.topic_name.as_deref()
    }

    pub fn messages(&self) -> &[FoundMessage] {
        &self.messages
    }

    pub fn is_loading(&self) -> bool {
        self.awaited.is_some()
    }

    /// Whether the page from `offset` is the one the popup waits for.
    pub fn awaits(&self, offset: &str) -> bool {
        self.awaited.as_deref() == Some(offset)
    }

    /// Takes the awaited page.
    pub fn apply_page(&mut self, page: FoundMessagesPage) {
        self.awaited = None;
        self.messages.extend(page.messages);
        self.next_offset = page.next_offset;
    }

    pub fn selected_index(&self) -> Option<usize> {
        (!self.messages.is_empty()).then_some(self.selected)
    }

    pub fn selected(&self) -> Option<&FoundMessage> {
        self.messages.get(self.selected)
    }

    pub fn select_next(&mut self) {
        let last = self.messages.len().saturating_sub(1);
        self.selected = (self.selected + 1).min(last);
    }

    pub fn select_previous(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    /// The offset of the next page, when it is time to load it: the
    /// selection is on the last row, more messages exist and no page is on
    /// its way. The page then counts as awaited.
    pub fn request_more(&mut self) -> Option<String> {
        if self.awaited.is_some() || self.selected + 1 < self.messages.len() {
            return None;
        }
        let offset = self.next_offset.take()?;
        self.awaited = Some(offset.clone());
        Some(offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{chat::ChatType, global_search_state::FoundChat};

    const CHAT: SearchedChat = SearchedChat {
        chat_id: 1,
        topic_id: None,
    };

    fn message(message_id: i64) -> FoundMessage {
        FoundMessage {
            chat: FoundChat {
                chat_id: 1,
                title: "Alice".to_owned(),
                username: None,
                chat_type: ChatType::Private,
                is_forum: false,
            },
            message_id,
            topic_id: None,
            sender_name: "Alice".to_owned(),
            timestamp_ms: 0,
            preview: "text".to_owned(),
        }
    }

    fn page(ids: &[i64], next_offset: Option<&str>) -> FoundMessagesPage {
        FoundMessagesPage {
            messages: ids.iter().copied().map(message).collect(),
            next_offset: next_offset.map(str::to_owned),
        }
    }

    fn ids(state: &PinnedMessagesState) -> Vec<i64> {
        state.messages().iter().map(|m| m.message_id).collect()
    }

    #[test]
    fn a_new_popup_waits_for_the_first_page_and_selects_nothing() {
        let state = PinnedMessagesState::loading(CHAT, None);

        assert!(state.is_loading());
        assert!(state.awaits(""));
        assert_eq!(state.selected_index(), None);
        assert_eq!(state.selected(), None);
    }

    #[test]
    fn the_first_page_puts_the_selection_on_the_newest_message() {
        let mut state = PinnedMessagesState::loading(CHAT, None);

        state.apply_page(page(&[30, 20], None));

        assert!(!state.is_loading());
        assert_eq!(state.selected().map(|m| m.message_id), Some(30));
    }

    #[test]
    fn the_selection_stops_at_both_ends() {
        let mut state = PinnedMessagesState::loading(CHAT, None);
        state.apply_page(page(&[30, 20], None));

        state.select_previous();
        assert_eq!(state.selected_index(), Some(0));

        state.select_next();
        state.select_next();
        assert_eq!(state.selected_index(), Some(1));
    }

    #[test]
    fn the_next_page_is_asked_for_once_when_the_selection_reaches_the_last_row() {
        let mut state = PinnedMessagesState::loading(CHAT, None);
        state.apply_page(page(&[30, 20], Some("20")));

        assert_eq!(state.request_more(), None);

        state.select_next();
        assert_eq!(state.request_more(), Some("20".to_owned()));
        assert!(state.awaits("20"));
        assert_eq!(state.request_more(), None);
    }

    #[test]
    fn a_later_page_goes_under_the_loaded_ones_and_keeps_the_selection() {
        let mut state = PinnedMessagesState::loading(CHAT, None);
        state.apply_page(page(&[30, 20], Some("20")));
        state.select_next();
        state.request_more();

        state.apply_page(page(&[10], None));

        assert_eq!(ids(&state), vec![30, 20, 10]);
        assert_eq!(state.selected_index(), Some(1));
        assert_eq!(state.request_more(), None);
    }

    #[test]
    fn the_last_page_leaves_nothing_to_ask_for() {
        let mut state = PinnedMessagesState::loading(CHAT, None);
        state.apply_page(page(&[30], None));

        assert_eq!(state.request_more(), None);
    }
}
