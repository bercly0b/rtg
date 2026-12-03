use super::chat::ChatSummary;
use super::chat_folder::ChatListKind;
use super::selectable_list::SelectableList;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatListUiState {
    Loading,
    Ready,
    Empty,
    Error,
}

pub const DEFAULT_CHAT_PAGE_SIZE: usize = 50;

const LOAD_MORE_OFFSET: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatListState {
    kind: ChatListKind,
    ui_state: ChatListUiState,
    list: SelectableList<ChatSummary>,
    all_chats_loaded: bool,
    total_limit: usize,
}

impl Default for ChatListState {
    fn default() -> Self {
        Self {
            kind: ChatListKind::default(),
            ui_state: ChatListUiState::Loading,
            list: SelectableList::default(),
            all_chats_loaded: false,
            total_limit: DEFAULT_CHAT_PAGE_SIZE,
        }
    }
}

impl ChatListState {
    /// Creates a pre-populated state from cached data.
    ///
    /// If `chats` is non-empty, the state starts as `Ready` with the first
    /// chat selected. If `chats` is empty, falls back to `Loading` (same as
    /// [`Default`]).
    pub fn with_initial_chats(chats: Vec<ChatSummary>) -> Self {
        if chats.is_empty() {
            return Self::default();
        }

        let total_limit = chats.len().max(DEFAULT_CHAT_PAGE_SIZE);
        let mut list = SelectableList::default();
        list.replace(chats, None);
        Self {
            kind: ChatListKind::default(),
            ui_state: ChatListUiState::Ready,
            all_chats_loaded: false,
            total_limit,
            list,
        }
    }
}

#[cfg_attr(
    not(test),
    allow(dead_code, reason = "some methods are used only by tests")
)]
impl ChatListState {
    pub fn kind(&self) -> ChatListKind {
        self.kind
    }

    /// Switches to another TDLib chat list. The chats of the previous list
    /// are dropped, so the state is `Loading` until the new list arrives.
    pub fn switch_to(&mut self, kind: ChatListKind) {
        self.kind = kind;
        self.set_loading();
    }

    pub fn ui_state(&self) -> ChatListUiState {
        self.ui_state.clone()
    }

    pub fn chats(&self) -> &[ChatSummary] {
        self.list.items()
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.list.selected_index()
    }

    pub fn selected_chat(&self) -> Option<&ChatSummary> {
        self.list.selected()
    }

    pub fn all_chats_loaded(&self) -> bool {
        self.all_chats_loaded
    }

    pub fn total_limit(&self) -> usize {
        self.total_limit
    }

    pub fn needs_more_chats(&self) -> bool {
        if self.all_chats_loaded {
            return false;
        }
        let Some(index) = self.list.selected_index() else {
            return false;
        };
        let last = self.list.items().len().saturating_sub(1);
        last.saturating_sub(index) < LOAD_MORE_OFFSET
    }

    pub fn request_more_chats(&mut self) {
        self.total_limit += DEFAULT_CHAT_PAGE_SIZE;
    }

    pub fn set_all_chats_loaded(&mut self, all_loaded: bool) {
        self.all_chats_loaded = all_loaded;
    }

    pub fn set_loading(&mut self) {
        self.ui_state = ChatListUiState::Loading;
        self.list.clear();
        self.all_chats_loaded = false;
        self.total_limit = DEFAULT_CHAT_PAGE_SIZE;
    }

    pub fn set_ready(&mut self, chats: Vec<ChatSummary>) {
        let previous_selected_chat_id = self.selected_chat().map(|chat| chat.chat_id);
        self.set_ready_with_selection_hint(chats, previous_selected_chat_id);
    }

    fn set_ready_with_selection_hint(
        &mut self,
        chats: Vec<ChatSummary>,
        preferred_chat_id: Option<i64>,
    ) {
        if chats.is_empty() {
            self.set_empty();
            return;
        }

        let preferred_index = preferred_chat_id
            .and_then(|chat_id| chats.iter().position(|chat| chat.chat_id == chat_id));
        self.list.replace(chats, preferred_index);
        self.ui_state = ChatListUiState::Ready;
    }

    pub fn set_empty(&mut self) {
        self.ui_state = ChatListUiState::Empty;
        self.list.clear();
        self.all_chats_loaded = true;
    }

    pub fn set_error(&mut self) {
        self.ui_state = ChatListUiState::Error;
        self.list.clear();
        self.all_chats_loaded = false;
    }

    pub fn select_next(&mut self) {
        self.list.select_next();
    }

    pub fn select_first(&mut self) {
        self.list.select_first();
    }

    pub fn select_previous(&mut self) {
        self.list.select_previous();
    }

    pub fn select_by_query(&mut self, query: &str) -> bool {
        let chats = self.list.items();
        if chats.is_empty() || query.is_empty() {
            return false;
        }
        let query_lower = query.to_lowercase();
        let start = self.list.selected_index().unwrap_or(0);
        let len = chats.len();
        for offset in 0..len {
            let idx = (start + offset) % len;
            if chats[idx].title.to_lowercase().contains(&query_lower) {
                self.list.set_selected_index(Some(idx));
                return true;
            }
        }
        false
    }

    /// Moves the selection to `chat_id`; a chat that is not in the list
    /// leaves the selection where it was.
    pub fn select_chat(&mut self, chat_id: i64) {
        if let Some(index) = self
            .list
            .items()
            .iter()
            .position(|chat| chat.chat_id == chat_id)
        {
            self.list.set_selected_index(Some(index));
        }
    }

    pub fn clear_selected_chat_unread(&mut self) {
        if let Some(chat) = self.list.selected_mut() {
            chat.unread_count = 0;
            if chat.is_forum {
                chat.unread_topic_count = Some(0);
            }
        }
    }

    /// Drops the selected chat from the list, e.g. right after it was moved
    /// to another chat list. The cursor moves to the next chat.
    pub fn remove_selected_chat(&mut self) {
        self.list.remove_selected();
        if self.list.items().is_empty() {
            self.ui_state = ChatListUiState::Empty;
        }
    }

    pub fn set_selected_chat_archived(&mut self, is_archived: bool) {
        if let Some(chat) = self.list.selected_mut() {
            chat.is_archived = is_archived;
        }
    }

    /// Sets a forum chat's unread-topic count directly.
    ///
    /// Used to reconcile the root-list badge from a topic list already held in
    /// memory (e.g. when leaving a forum) without a `getForumTopics` round-trip.
    /// No-op for non-forum chats and unknown ids.
    pub fn set_forum_unread_topic_count(&mut self, chat_id: i64, count: u32) {
        if let Some(chat) = self
            .list
            .items_mut()
            .iter_mut()
            .find(|chat| chat.chat_id == chat_id)
        {
            if chat.is_forum {
                chat.unread_topic_count = Some(count);
            }
        }
    }

    /// Optimistically decrements a forum chat's unread-topic count by one.
    ///
    /// Called when the user opens a forum topic that had unread messages: that
    /// topic is now read, so one fewer topic is unread. The forum badge shows
    /// the unread-topic count (not the message count), and TDLib does not push a
    /// chat-level read for forums, so reflecting it here keeps the badge in step
    /// until the next chat-list refresh recomputes the authoritative value from
    /// `getForumTopics`. No-op when the count is unknown (`None`).
    pub fn mark_forum_topic_read(&mut self, chat_id: i64) {
        if let Some(chat) = self
            .list
            .items_mut()
            .iter_mut()
            .find(|chat| chat.chat_id == chat_id)
        {
            if let Some(count) = chat.unread_topic_count.as_mut() {
                *count = count.saturating_sub(1);
            }
        }
    }
}

#[cfg(test)]
mod tests;
