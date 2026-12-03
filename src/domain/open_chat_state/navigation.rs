use super::OpenChatState;
use crate::domain::message::Message;

impl OpenChatState {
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
}
