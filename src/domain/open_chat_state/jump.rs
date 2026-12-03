use super::{MessageSource, OpenChatState, OpenChatUiState, ScrollOffset};
use crate::domain::message::Message;

impl OpenChatState {
    pub fn pending_jump(&self) -> Option<i64> {
        self.pending_jump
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
}
