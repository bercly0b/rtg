//! State management for the message input field.

/// Maximum allowed input length (Telegram message limit).
const MAX_INPUT_LENGTH: usize = 4096;

/// Context for a reply-to-message action.
///
/// Stored while the user is composing a reply and consumed when the message is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyContext {
    /// ID of the message being replied to (used for the TDLib API call).
    pub message_id: i64,
    /// Display name of the original message sender.
    pub sender_name: String,
    /// Text preview of the original message.
    pub text: String,
}

/// A text message sent from the input and shown as the pending message
/// `pending_id` until Telegram accepts it; on failure it is put back
/// into the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingMessage {
    pub pending_id: i64,
    pub text: String,
    pub reply_to: Option<ReplyContext>,
}

/// Context for an in-progress message edit.
///
/// Stored while the user is editing a message and consumed when Enter is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditContext {
    pub chat_id: i64,
    pub message_id: i64,
    /// Original text before editing — used to detect "unchanged" submissions.
    pub original_text: String,
}

/// State for the message composition input field.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MessageInputState {
    /// The current text being composed.
    text: String,
    /// Cursor position (character index, not byte).
    cursor_position: usize,
    /// Active reply context (set when user presses `r` on a message).
    reply_to: Option<ReplyContext>,
    /// Active edit context (set when user presses `e` on a message).
    editing: Option<EditContext>,
}

impl MessageInputState {
    /// Returns the current text content.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the cursor position (character index).
    pub fn cursor_position(&self) -> usize {
        self.cursor_position
    }

    /// Returns true if the input is empty.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Inserts a character at the current cursor position.
    /// Returns false if the input would exceed the maximum length.
    pub fn insert_char(&mut self, ch: char) -> bool {
        if self.text.chars().count() >= MAX_INPUT_LENGTH {
            return false;
        }
        let byte_idx = self.char_to_byte_index(self.cursor_position);
        self.text.insert(byte_idx, ch);
        self.cursor_position += 1;
        true
    }

    /// Deletes the character before the cursor (backspace).
    pub fn delete_char_before(&mut self) {
        if self.cursor_position > 0 {
            self.cursor_position -= 1;
            let byte_idx = self.char_to_byte_index(self.cursor_position);
            let next_byte_idx = self.char_to_byte_index(self.cursor_position + 1);
            self.text.drain(byte_idx..next_byte_idx);
        }
    }

    /// Deletes the character at the cursor position (delete key).
    pub fn delete_char_at(&mut self) {
        let char_count = self.text.chars().count();
        if self.cursor_position < char_count {
            let byte_idx = self.char_to_byte_index(self.cursor_position);
            let next_byte_idx = self.char_to_byte_index(self.cursor_position + 1);
            self.text.drain(byte_idx..next_byte_idx);
        }
    }

    /// Moves the cursor one position to the left.
    pub fn move_cursor_left(&mut self) {
        if self.cursor_position > 0 {
            self.cursor_position -= 1;
        }
    }

    /// Moves the cursor one position to the right.
    pub fn move_cursor_right(&mut self) {
        let char_count = self.text.chars().count();
        if self.cursor_position < char_count {
            self.cursor_position += 1;
        }
    }

    /// Moves the cursor to the beginning of the text.
    pub fn move_cursor_home(&mut self) {
        self.cursor_position = 0;
    }

    /// Moves the cursor to the end of the text.
    pub fn move_cursor_end(&mut self) {
        self.cursor_position = self.text.chars().count();
    }

    /// Clears all text, reply context, edit context, and resets cursor.
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor_position = 0;
        self.reply_to = None;
        self.editing = None;
    }

    /// Replaces the current text and moves cursor to the end.
    ///
    /// Used to restore input text when a background send operation fails.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_owned();
        self.cursor_position = self.text.chars().count();
    }

    /// Returns the active reply context, if any.
    pub fn reply_to(&self) -> Option<&ReplyContext> {
        self.reply_to.as_ref()
    }

    /// Sets the reply context (user pressed `r` on a message).
    pub fn set_reply_to(&mut self, reply: ReplyContext) {
        self.reply_to = Some(reply);
    }

    /// Clears the reply context without clearing the text.
    pub fn clear_reply_to(&mut self) {
        self.reply_to = None;
    }

    /// Takes the reply context out, leaving `None` in its place.
    ///
    /// Used by the send flow to extract reply_to before clearing input.
    pub fn take_reply_to(&mut self) -> Option<ReplyContext> {
        self.reply_to.take()
    }

    /// Puts a failed send back into the input, so that Enter retries it as it was:
    /// same text and reply target, not an edit of another message.
    pub fn restore_failed_send(&mut self, text: &str, reply_to: Option<ReplyContext>) {
        self.set_text(text);
        self.reply_to = reply_to;
        self.editing = None;
    }

    pub fn editing(&self) -> Option<&EditContext> {
        self.editing.as_ref()
    }

    pub fn set_editing(&mut self, ctx: EditContext) {
        self.reply_to = None;
        self.set_text(&ctx.original_text);
        self.editing = Some(ctx);
    }

    pub fn clear_editing(&mut self) {
        self.editing = None;
    }

    pub fn take_editing(&mut self) -> Option<EditContext> {
        self.editing.take()
    }

    /// Converts character index to byte index.
    fn char_to_byte_index(&self, char_idx: usize) -> usize {
        self.text
            .char_indices()
            .nth(char_idx)
            .map(|(byte_idx, _)| byte_idx)
            .unwrap_or(self.text.len())
    }
}

#[cfg(test)]
mod tests;
