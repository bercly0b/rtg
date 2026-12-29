mod jump;
mod messages;
mod navigation;
mod pagination;
mod scroll_offset;

use super::chat::ChatType;
use super::chat_subtitle::ChatSubtitle;
use super::global_search_state::{GlobalSearchState, SearchedChat};
use super::message::Message;
use super::typing_state::TypingState;

pub use scroll_offset::ScrollOffset;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenChatUiState {
    Empty,
    Loading,
    Ready,
    Error,
}

/// Scroll margin — number of items to keep visible above/below cursor before scrolling.
/// Used by the UI layer via `ChatMessageList::scroll_padding()`.
pub const SCROLL_MARGIN: usize = 5;

/// Source of the currently displayed messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageSource {
    /// No data loaded yet (initial state).
    None,
    /// Messages were served from the in-memory app cache.
    Cache,
    /// Messages were fetched from the network (TDLib remote).
    Live,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenChatState {
    chat_id: Option<i64>,
    /// Optional forum topic id. When set, this state represents an open
    /// forum-topic conversation (messages, sends, mark-as-read, history
    /// pagination must all be scoped to this topic).
    topic_id: Option<i32>,
    chat_title: String,
    /// Title of the forum the open topic belongs to, once the topic's own
    /// name is known and `chat_title` holds it.
    forum_title: Option<String>,
    chat_subtitle: ChatSubtitle,
    chat_type: ChatType,
    messages: Vec<Message>,
    ui_state: OpenChatUiState,
    selected_index: Option<usize>,
    scroll_offset: ScrollOffset,
    /// Whether a background refresh is in-flight while cached messages are shown.
    refreshing: bool,
    /// How the currently displayed messages were obtained.
    message_source: MessageSource,
    typing_state: TypingState,
    /// Whether all older messages have been loaded (no more history to fetch).
    all_messages_loaded: bool,
    /// Id of the most recent pending message. Pending ids count down from -1,
    /// so they never collide with TDLib message ids (always positive), and are
    /// not reset on chat switch, so a late send failure from another chat
    /// cannot remove a pending message of the current one.
    last_pending_id: i64,
    /// Newest message id already sent to mark-as-read. TDLib message ids are
    /// positive, so 0 means none yet and pending ids never qualify.
    last_acked_max_id: i64,
    /// Whether the loaded messages reach the latest message of the chat.
    /// False after a message jump, until newer pages bring them there.
    at_latest: bool,
    /// The jump target whose surroundings are being loaded.
    pending_jump: Option<i64>,
    /// The in-chat search of this chat whose popup is closed: opening the
    /// popup again shows it as it was.
    remembered_search: Option<GlobalSearchState>,
    /// How many pinned messages the chat, or the open topic, has; `None`
    /// until Telegram has said.
    pinned_message_count: Option<u32>,
}

impl Default for OpenChatState {
    fn default() -> Self {
        Self {
            chat_id: None,
            topic_id: None,
            chat_title: String::new(),
            forum_title: None,
            chat_subtitle: ChatSubtitle::None,
            chat_type: ChatType::Private,
            messages: Vec::new(),
            ui_state: OpenChatUiState::Empty,
            selected_index: None,
            scroll_offset: ScrollOffset::ZERO,
            refreshing: false,
            message_source: MessageSource::None,
            typing_state: TypingState::default(),
            all_messages_loaded: false,
            last_pending_id: 0,
            last_acked_max_id: 0,
            at_latest: true,
            pending_jump: None,
            remembered_search: None,
            pinned_message_count: None,
        }
    }
}

impl OpenChatState {
    pub fn chat_id(&self) -> Option<i64> {
        self.chat_id
    }

    /// Returns the active forum topic id, if this state represents an open
    /// forum topic conversation.
    pub fn topic_id(&self) -> Option<i32> {
        self.topic_id
    }

    pub fn chat_title(&self) -> &str {
        &self.chat_title
    }

    pub fn forum_title(&self) -> Option<&str> {
        self.forum_title.as_deref()
    }

    pub fn set_topic_title(&mut self, topic_name: String, forum_title: String) {
        self.chat_title = topic_name;
        self.forum_title = Some(forum_title);
    }

    /// Renames the chat. An open topic keeps its name as the title: the
    /// chat's title is its forum title, once that is known.
    pub fn rename_chat(&mut self, title: String) {
        match &mut self.forum_title {
            Some(forum_title) => *forum_title = title,
            None if self.topic_id.is_none() => self.chat_title = title,
            None => {}
        }
    }

    pub fn chat_subtitle(&self) -> &ChatSubtitle {
        &self.chat_subtitle
    }

    pub fn set_chat_subtitle(&mut self, subtitle: ChatSubtitle) {
        self.chat_subtitle = subtitle;
    }

    pub fn pinned_message_count(&self) -> Option<u32> {
        self.pinned_message_count
    }

    pub fn set_pinned_message_count(&mut self, count: u32) {
        self.pinned_message_count = Some(count);
    }

    pub fn typing_state(&self) -> &TypingState {
        &self.typing_state
    }

    pub fn typing_state_mut(&mut self) -> &mut TypingState {
        &mut self.typing_state
    }

    pub fn chat_type(&self) -> ChatType {
        self.chat_type
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn ui_state(&self) -> OpenChatUiState {
        self.ui_state
    }

    /// Returns the selected message index for scroll positioning.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Returns the current scroll offset (persisted between frames).
    pub fn scroll_offset(&self) -> ScrollOffset {
        self.scroll_offset
    }

    /// Saves the scroll offset computed after rendering, so it persists across frames.
    ///
    /// Note: `set_ready()` initializes this to `ScrollOffset::BOTTOM` as a sentinel
    /// to trigger scroll-to-bottom on first render.
    pub fn set_scroll_offset(&mut self, offset: ScrollOffset) {
        self.scroll_offset = offset;
    }

    pub fn is_refreshing(&self) -> bool {
        self.refreshing
    }

    pub fn set_refreshing(&mut self, refreshing: bool) {
        self.refreshing = refreshing;
    }

    #[cfg_attr(not(test), allow(dead_code, reason = "used only by tests"))]
    pub fn message_source(&self) -> MessageSource {
        self.message_source
    }

    pub fn set_message_source(&mut self, source: MessageSource) {
        self.message_source = source;
    }

    #[cfg_attr(not(test), allow(dead_code, reason = "used only by tests"))]
    pub fn all_messages_loaded(&self) -> bool {
        self.all_messages_loaded
    }

    #[cfg_attr(not(test), allow(dead_code, reason = "used only by tests"))]
    pub fn set_all_messages_loaded(&mut self, loaded: bool) {
        self.all_messages_loaded = loaded;
    }

    pub fn set_loading(&mut self, chat_id: i64, chat_title: String, chat_type: ChatType) {
        self.set_loading_with_topic(chat_id, None, chat_title, chat_type);
    }

    /// Transitions to `Loading` for a specific forum topic inside a chat.
    ///
    /// When `topic_id` is `Some`, follow-up actions (mark-as-read, sends,
    /// pagination) are expected to be scoped to that topic. Passing `None`
    /// behaves identically to [`set_loading`].
    pub fn set_loading_with_topic(
        &mut self,
        chat_id: i64,
        topic_id: Option<i32>,
        chat_title: String,
        chat_type: ChatType,
    ) {
        self.set_chat_identity(chat_id, chat_title, chat_type);
        self.topic_id = topic_id;
        self.messages.clear();
        self.ui_state = OpenChatUiState::Loading;
        self.selected_index = None;
        self.scroll_offset = ScrollOffset::ZERO;
        self.refreshing = false;
        self.message_source = MessageSource::None;
    }

    /// Switches to another chat and resets its per-chat data, leaving
    /// `ui_state` and messages to the caller — e.g. `set_ready()` with
    /// cached messages, without passing through `Loading`.
    pub fn set_chat_identity(&mut self, chat_id: i64, chat_title: String, chat_type: ChatType) {
        self.chat_id = Some(chat_id);
        self.topic_id = None;
        self.chat_title = chat_title;
        self.forum_title = None;
        self.chat_subtitle = ChatSubtitle::None;
        self.chat_type = chat_type;
        self.typing_state.clear();
        self.all_messages_loaded = false;
        self.last_acked_max_id = 0;
        self.at_latest = true;
        self.pending_jump = None;
        self.remembered_search = None;
        self.pinned_message_count = None;
    }

    /// Keeps `search` for the next time its popup is opened, unless it is
    /// not a search of the chat, or of the topic, that is open.
    pub fn remember_search(&mut self, search: GlobalSearchState) {
        let open = self.chat_id.map(|chat_id| SearchedChat {
            chat_id,
            topic_id: self.topic_id,
        });
        self.remembered_search =
            (open.is_some() && search.searched_chat() == open).then_some(search);
    }

    pub fn take_remembered_search(&mut self) -> Option<GlobalSearchState> {
        self.remembered_search.take()
    }

    pub fn remembered_search_mut(&mut self) -> Option<&mut GlobalSearchState> {
        self.remembered_search.as_mut()
    }

    pub fn forget_search(&mut self) {
        self.remembered_search = None;
    }

    /// Returns ids of loaded messages newer than the last ones returned here
    /// and records them as acknowledged.
    ///
    /// Telegram reads a chat up to a message id, so older messages never
    /// need to be marked as read again.
    pub fn take_unacked_message_ids(&mut self) -> Vec<i64> {
        let ids: Vec<i64> = self
            .messages
            .iter()
            .map(|m| m.id)
            .filter(|&id| id > self.last_acked_max_id)
            .collect();
        if let Some(&max_id) = ids.iter().max() {
            self.last_acked_max_id = max_id;
        }
        ids
    }

    /// Transitions to `Ready` with the latest messages of the chat.
    ///
    /// Does NOT modify `refreshing` or `message_source` — callers must
    /// set these explicitly after calling `set_ready()` to indicate
    /// whether the data is cached/live and if a refresh is in-flight.
    pub fn set_ready(&mut self, messages: Vec<Message>) {
        self.selected_index = if messages.is_empty() {
            None
        } else {
            Some(messages.len() - 1)
        };
        // When there are messages, use the BOTTOM sentinel so the custom
        // ChatMessageList widget computes a bottom-aligned offset on first render.
        self.scroll_offset = if messages.is_empty() {
            ScrollOffset::ZERO
        } else {
            ScrollOffset::BOTTOM
        };
        self.messages = messages;
        self.ui_state = OpenChatUiState::Ready;
        self.at_latest = true;
        self.pending_jump = None;
    }

    pub fn set_error(&mut self) {
        self.ui_state = OpenChatUiState::Error;
        self.refreshing = false;
        self.message_source = MessageSource::None;
        self.pending_jump = None;
    }

    #[allow(dead_code, reason = "used only by tests")]
    pub fn clear(&mut self) {
        self.chat_id = None;
        self.topic_id = None;
        self.chat_title.clear();
        self.forum_title = None;
        self.chat_subtitle = ChatSubtitle::None;
        self.chat_type = ChatType::Private;
        self.messages.clear();
        self.ui_state = OpenChatUiState::Empty;
        self.selected_index = None;
        self.scroll_offset = ScrollOffset::ZERO;
        self.refreshing = false;
        self.message_source = MessageSource::None;
        self.typing_state.clear();
        self.all_messages_loaded = false;
        self.last_acked_max_id = 0;
        self.at_latest = true;
        self.pending_jump = None;
        self.remembered_search = None;
        self.pinned_message_count = None;
    }

    pub fn is_open(&self) -> bool {
        self.chat_id.is_some()
    }

    #[cfg(test)]
    pub fn set_selected_index_for_test(&mut self, idx: Option<usize>) {
        self.selected_index = idx;
    }

    #[cfg(test)]
    pub fn set_scroll_offset_for_test(&mut self, offset: ScrollOffset) {
        self.scroll_offset = offset;
    }
}
