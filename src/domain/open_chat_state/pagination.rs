use super::{OpenChatState, SCROLL_MARGIN};
use crate::domain::message::Message;

impl OpenChatState {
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
}
