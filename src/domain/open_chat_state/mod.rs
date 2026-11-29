use super::chat::ChatType;
use super::chat_subtitle::ChatSubtitle;
use super::message::{set_upload_progress, Message, MessageStatus, ReplyInfo};
use super::typing_state::TypingState;

#[cfg(test)]
mod tests;

// ─── Scroll offset ──────────────────────────────────────────────────────────

/// Scroll offset with line-level precision.
///
/// `(item, line)` — the index of the first visible item and how many of its
/// top lines are clipped (hidden above the viewport).
///
/// Defined in the domain layer because it is part of `OpenChatState` and must
/// be independent of any specific UI widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollOffset {
    pub item: usize,
    pub line: usize,
}

impl ScrollOffset {
    pub const ZERO: Self = Self { item: 0, line: 0 };

    /// Sentinel value meaning "compute bottom-aligned offset on first render".
    pub const BOTTOM: Self = Self {
        item: usize::MAX,
        line: 0,
    };

    /// Sentinel value meaning "centre the selected item on first render".
    pub const CENTER_SELECTED: Self = Self {
        item: usize::MAX - 1,
        line: 0,
    };

    pub fn is_bottom_sentinel(self) -> bool {
        self.item == usize::MAX
    }

    pub fn is_center_sentinel(self) -> bool {
        self == Self::CENTER_SELECTED
    }

    fn is_sentinel(self) -> bool {
        self.is_bottom_sentinel() || self.is_center_sentinel()
    }
}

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
}

impl Default for OpenChatState {
    fn default() -> Self {
        Self {
            chat_id: None,
            topic_id: None,
            chat_title: String::new(),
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

    pub fn set_chat_title(&mut self, chat_title: String) {
        self.chat_title = chat_title;
    }

    pub fn chat_subtitle(&self) -> &ChatSubtitle {
        &self.chat_subtitle
    }

    pub fn set_chat_subtitle(&mut self, subtitle: ChatSubtitle) {
        self.chat_subtitle = subtitle;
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

    /// Updates the `FileInfo` of a specific message by ID.
    ///
    /// If the message is found and has `file_info`, the closure is called
    /// to mutate it in-place (e.g., to update download status/progress).
    pub fn update_message_file_info(
        &mut self,
        message_id: i64,
        updater: impl FnOnce(&mut super::message::FileInfo),
    ) {
        if let Some(msg) = self.messages.iter_mut().find(|m| m.id == message_id) {
            if let Some(ref mut fi) = msg.file_info {
                updater(fi);
            }
        }
    }

    pub fn set_upload_progress(&mut self, file_id: i32, progress_percent: Option<u8>) {
        set_upload_progress(&mut self.messages, file_id, progress_percent);
    }

    pub fn update_message_text(&mut self, message_id: i64, new_text: String) {
        if let Some(msg) = self.messages.iter_mut().find(|m| m.id == message_id) {
            msg.text = new_text;
            msg.is_edited = true;
        }
    }

    /// Updates the `reaction_count` of a specific message by ID.
    pub fn update_message_reaction_count(&mut self, message_id: i64, reaction_count: u32) {
        if let Some(msg) = self.messages.iter_mut().find(|m| m.id == message_id) {
            msg.reaction_count = reaction_count;
        }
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

    pub fn needs_more_messages(&self) -> bool {
        if self.all_messages_loaded || self.messages.is_empty() {
            return false;
        }
        match self.selected_index {
            Some(idx) => idx < SCROLL_MARGIN,
            None => false,
        }
    }

    pub fn oldest_message_id(&self) -> Option<i64> {
        self.messages.first().map(|m| m.id)
    }

    pub fn prepend_older_messages(&mut self, older: Vec<Message>) {
        if older.is_empty() {
            self.all_messages_loaded = true;
            return;
        }
        let prepend_count = older.len();
        let mut combined = older;
        combined.append(&mut self.messages);
        self.messages = combined;

        if let Some(idx) = self.selected_index {
            self.selected_index = Some(idx + prepend_count);
        }
        if !self.scroll_offset.is_sentinel() {
            self.scroll_offset.item += prepend_count;
        }
    }

    pub fn at_latest(&self) -> bool {
        self.at_latest
    }

    pub fn pending_jump(&self) -> Option<i64> {
        self.pending_jump
    }

    pub fn newest_message_id(&self) -> Option<i64> {
        self.messages.last().map(|m| m.id)
    }

    pub fn needs_newer_messages(&self) -> bool {
        if self.at_latest {
            return false;
        }
        match self.selected_index {
            Some(idx) => idx + SCROLL_MARGIN >= self.messages.len(),
            None => false,
        }
    }

    /// Adds a page of messages newer than the loaded ones. A page that brings
    /// nothing newer means the loaded messages reach the latest one.
    pub fn append_newer_messages(&mut self, newer: Vec<Message>) {
        let newest_id = self.newest_message_id().unwrap_or(0);
        let before = self.messages.len();
        self.messages
            .extend(newer.into_iter().filter(|m| m.id > newest_id));
        if self.messages.len() == before {
            self.at_latest = true;
        }
    }

    /// Starts a message jump to a message that is not loaded: the panel
    /// shows loading until [`finish_jump`](Self::finish_jump) brings the
    /// history around the target.
    pub fn start_jump(&mut self, target_id: i64) {
        self.reset_history();
        self.pending_jump = Some(target_id);
    }

    /// Completes the pending message jump with the history loaded around its
    /// target. Returns `false` and changes nothing when no jump is pending
    /// or `window` does not hold the target.
    pub fn finish_jump(&mut self, window: Vec<Message>) -> bool {
        let Some(target_id) = self.pending_jump else {
            return false;
        };
        let Some(target_index) = window.iter().position(|m| m.id == target_id) else {
            return false;
        };
        self.pending_jump = None;
        self.messages = window;
        self.ui_state = OpenChatUiState::Ready;
        self.selected_index = Some(target_index);
        self.scroll_offset = ScrollOffset::CENTER_SELECTED;
        self.message_source = MessageSource::Live;
        self.at_latest = false;
        true
    }

    /// Moves the selection to a loaded message and centres it. Returns
    /// `false` when the message is not loaded.
    pub fn select_message(&mut self, message_id: i64) -> bool {
        let Some(index) = self.messages.iter().position(|m| m.id == message_id) else {
            return false;
        };
        self.selected_index = Some(index);
        self.scroll_offset = ScrollOffset::CENTER_SELECTED;
        true
    }

    /// Drops the loaded history to load the latest messages of the same chat
    /// anew; the panel shows loading until `set_ready()`.
    pub fn start_reload(&mut self) {
        self.reset_history();
    }

    fn reset_history(&mut self) {
        self.messages.clear();
        self.ui_state = OpenChatUiState::Loading;
        self.selected_index = None;
        self.scroll_offset = ScrollOffset::ZERO;
        self.refreshing = false;
        self.message_source = MessageSource::None;
        self.all_messages_loaded = false;
        self.at_latest = true;
        self.pending_jump = None;
    }

    /// Replaces the part of the loaded history that `window` covers, keeping
    /// what is loaded above and below it. A window apart from the loaded
    /// history is ignored: joining them would leave a gap.
    ///
    /// The selection stays on its message, or moves to the next one when
    /// that message is gone.
    pub fn refresh_window(&mut self, window: Vec<Message>) {
        let (Some(first_id), Some(last_id)) =
            (window.first().map(|m| m.id), window.last().map(|m| m.id))
        else {
            return;
        };
        if !self
            .messages
            .iter()
            .any(|m| (first_id..=last_id).contains(&m.id))
        {
            return;
        }
        let selected = self
            .selected_index
            .and_then(|idx| self.messages.get(idx).map(|m| (idx, m.id)));

        let mut merged = Vec::with_capacity(self.messages.len() + window.len());
        let mut newer = Vec::new();
        for message in self.messages.drain(..) {
            if message.id < first_id {
                merged.push(message);
            } else if message.id > last_id {
                newer.push(message);
            }
        }
        merged.extend(window);
        merged.extend(newer);
        self.messages = merged;

        if let Some((old_index, selected_id)) = selected {
            let new_index = self
                .messages
                .iter()
                .position(|m| m.id >= selected_id)
                .unwrap_or(self.messages.len() - 1);
            self.selected_index = Some(new_index);
            if !self.scroll_offset.is_sentinel() {
                self.scroll_offset.item =
                    (self.scroll_offset.item + new_index).saturating_sub(old_index);
            }
        }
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
        self.chat_subtitle = ChatSubtitle::None;
        self.chat_type = chat_type;
        self.typing_state.clear();
        self.all_messages_loaded = false;
        self.last_acked_max_id = 0;
        self.at_latest = true;
        self.pending_jump = None;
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

    /// Brings an already-`Ready` chat up to date with its freshly loaded
    /// latest messages, without resetting scroll.
    ///
    /// Older pages loaded above them are kept. Two cases replace the whole
    /// list instead: a cached preview, which may have gaps, and latest
    /// messages that do not reach the loaded ones, where joining the two
    /// would leave a gap.
    ///
    /// If the previously selected message (by ID) still exists in the new
    /// list, the selection stays on it. Otherwise, the selection moves to
    /// the last (newest) message and scroll resets to bottom.
    pub fn update_messages(&mut self, messages: Vec<Message>) {
        let previous_message_id = self
            .selected_index
            .and_then(|idx| self.messages.get(idx))
            .map(|m| m.id);

        let oldest_latest_id = messages.first().map(|m| m.id);
        let joins_loaded = self.message_source == MessageSource::Live
            && oldest_latest_id.is_some_and(|oldest| self.messages.iter().any(|m| m.id >= oldest));
        match oldest_latest_id.filter(|_| joins_loaded) {
            Some(oldest) => {
                // Pending messages have negative ids and are not older pages.
                self.messages.retain(|m| m.id > 0 && m.id < oldest);
                self.messages.extend(messages);
            }
            None => {
                self.messages = messages;
                self.all_messages_loaded = false;
            }
        }
        self.ui_state = OpenChatUiState::Ready;
        self.refreshing = false;
        self.message_source = MessageSource::Live;

        // Try to preserve selection by message ID
        if let Some(prev_id) = previous_message_id {
            if let Some(new_idx) = self.messages.iter().position(|m| m.id == prev_id) {
                self.selected_index = Some(new_idx);
                // Keep current scroll_offset — the UI will adjust
                return;
            }
        }

        // Fallback: select last message and scroll to bottom
        self.selected_index = if self.messages.is_empty() {
            None
        } else {
            Some(self.messages.len() - 1)
        };
        self.scroll_offset = if self.messages.is_empty() {
            ScrollOffset::ZERO
        } else {
            ScrollOffset::BOTTOM
        };
    }

    /// Adds a pending (optimistically displayed) message at the end of the list
    /// and returns its unique pending id.
    ///
    /// The message is shown immediately with `MessageStatus::Sending`.
    /// It will be replaced by real messages when `set_ready()` is called
    /// after the server confirms delivery; if the send fails, pass the
    /// returned id to `remove_message()` to roll back only this message.
    pub fn add_pending_message(
        &mut self,
        text: String,
        media: super::message::MessageMedia,
        reply_to: Option<ReplyInfo>,
    ) -> i64 {
        // The sent message belongs after the latest ones; a jump window that
        // does not reach them gives way to it.
        if !self.at_latest {
            self.messages.clear();
            self.at_latest = true;
            self.all_messages_loaded = false;
        }
        self.last_pending_id -= 1;
        let now_ms = super::local_time::LocalTime::now().unix_millis();
        let pending = Message {
            id: self.last_pending_id,
            sender_name: String::new(),
            text,
            timestamp_ms: now_ms,
            is_outgoing: true,
            media,
            status: MessageStatus::Sending,
            file_info: None,
            call_info: None,
            reply_to,
            forward_info: None,
            reaction_count: 0,
            links: Vec::new(),
            is_edited: false,
            sender: None,
            is_service: false,
        };
        self.messages.push(pending);
        self.selected_index = Some(self.messages.len() - 1);
        self.scroll_offset = ScrollOffset::BOTTOM;
        self.last_pending_id
    }

    /// Removes a message by ID from the current list (optimistic deletion or
    /// rollback of a failed pending send).
    ///
    /// Adjusts `selected_index` so the cursor stays on a valid message.
    pub fn remove_message(&mut self, message_id: i64) {
        let Some(pos) = self.messages.iter().position(|m| m.id == message_id) else {
            return;
        };
        self.messages.remove(pos);

        if self.messages.is_empty() {
            self.selected_index = None;
        } else if let Some(idx) = self.selected_index {
            if idx >= self.messages.len() {
                self.selected_index = Some(self.messages.len() - 1);
            }
        }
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
    }

    pub fn is_open(&self) -> bool {
        self.chat_id.is_some()
    }

    /// Returns the currently selected message, if any.
    pub fn selected_message(&self) -> Option<&Message> {
        self.selected_index.and_then(|idx| self.messages.get(idx))
    }

    /// Selects the next message (moves down in the list).
    ///
    /// Returns `true` if the selection changed, `false` if the cursor was
    /// already at the last message or the list is empty.
    pub fn select_next(&mut self) -> bool {
        if self.messages.is_empty() {
            return false;
        }

        let (next, moved) = match self.selected_index {
            None => (Some(0), true),
            Some(idx) if idx + 1 < self.messages.len() => (Some(idx + 1), true),
            Some(idx) => (Some(idx), false),
        };
        self.selected_index = next;
        moved
    }

    /// Selects the previous message (moves up in the list).
    ///
    /// Returns `true` if the selection changed, `false` if the cursor was
    /// already at the first message or the list is empty.
    pub fn select_last(&mut self) -> bool {
        if self.messages.is_empty() {
            return false;
        }

        let last = self.messages.len() - 1;
        let moved = self.selected_index != Some(last);
        self.selected_index = Some(last);
        moved
    }

    pub fn select_previous(&mut self) -> bool {
        if self.messages.is_empty() {
            return false;
        }

        let (next, moved) = match self.selected_index {
            None => (Some(self.messages.len() - 1), true),
            Some(0) => (Some(0), false),
            Some(idx) => (Some(idx - 1), true),
        };
        self.selected_index = next;
        moved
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
