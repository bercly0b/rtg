use super::{MessageSource, OpenChatState, OpenChatUiState, ScrollOffset};
use crate::domain::message::{
    set_upload_progress, ForwardInfo, Message, MessageButton, MessageStatus, ReplyInfo,
};

impl OpenChatState {
    /// Updates the `FileInfo` of a specific message by ID.
    ///
    /// If the message is found and has `file_info`, the closure is called
    /// to mutate it in-place (e.g., to update download status/progress).
    pub fn update_message_file_info(
        &mut self,
        message_id: i64,
        updater: impl FnOnce(&mut crate::domain::message::FileInfo),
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

    pub fn update_message_buttons(&mut self, message_id: i64, buttons: Vec<Vec<MessageButton>>) {
        if let Some(msg) = self.messages.iter_mut().find(|m| m.id == message_id) {
            msg.buttons = buttons;
        }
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
        media: crate::domain::message::MessageMedia,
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
        let now_ms = crate::domain::local_time::LocalTime::now().unix_millis();
        let pending = Message {
            buttons: Vec::new(),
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

    /// Shows the pending message `pending_id` as forwarded from `sender_name`.
    pub fn set_pending_forwarded_from(&mut self, pending_id: i64, sender_name: String) {
        if let Some(msg) = self.messages.iter_mut().find(|m| m.id == pending_id) {
            msg.forward_info = Some(ForwardInfo {
                sender_name,
                sender: None,
                origin: None,
            });
        }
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
}
