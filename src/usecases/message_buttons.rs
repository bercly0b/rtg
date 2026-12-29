/// A press of a callback message button: `data` goes to the bot that
/// attached the button to the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackQuery {
    pub chat_id: i64,
    pub message_id: i64,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallbackQueryError {
    Unavailable,
}

pub trait CallbackQuerySource: Send + Sync {
    /// Sends the callback query to the bot and returns the text of its
    /// answer, which is empty when the bot answers without one.
    fn get_callback_query_answer(
        &self,
        query: &CallbackQuery,
    ) -> Result<String, CallbackQueryError>;
}

impl<T: CallbackQuerySource> CallbackQuerySource for std::sync::Arc<T> {
    fn get_callback_query_answer(
        &self,
        query: &CallbackQuery,
    ) -> Result<String, CallbackQueryError> {
        (**self).get_callback_query_answer(query)
    }
}
