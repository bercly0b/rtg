use tdlib_rs::enums::CallbackQueryPayload;
use tdlib_rs::types::CallbackQueryPayloadData;

use crate::usecases::message_buttons::{CallbackQuery, CallbackQueryError};

use super::TdLibAuthBackend;

impl TdLibAuthBackend {
    pub fn get_callback_query_answer(
        &self,
        query: &CallbackQuery,
    ) -> Result<String, CallbackQueryError> {
        let payload = CallbackQueryPayload::Data(CallbackQueryPayloadData {
            data: query.data.clone(),
        });
        self.client
            .get_callback_query_answer(query.chat_id, query.message_id, payload)
            .map(|answer| answer.text)
            .map_err(|e| {
                tracing::debug!(error = ?e, "get_callback_query_answer failed");
                CallbackQueryError::Unavailable
            })
    }
}
