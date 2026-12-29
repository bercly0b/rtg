use std::sync::{mpsc::Sender, Arc};

use crate::usecases::message_buttons::{CallbackQuery, CallbackQuerySource};

use super::{BackgroundError, BackgroundTaskResult};

pub(super) fn dispatch_callback_query<S: CallbackQuerySource + 'static>(
    source: &Arc<S>,
    tx: &Sender<BackgroundTaskResult>,
    query: CallbackQuery,
) {
    let source = Arc::clone(source);
    let tx_fallback = tx.clone();
    let tx = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-callback-query".into())
        .spawn(move || {
            tracing::debug!(
                chat_id = query.chat_id,
                message_id = query.message_id,
                "background: sending callback query"
            );
            let result = source
                .get_callback_query_answer(&query)
                .map_err(|_| BackgroundError::new("CALLBACK_QUERY_FAILED"));
            let _ = tx.send(BackgroundTaskResult::CallbackQueryAnswered { result });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn callback query background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::CallbackQueryAnswered {
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        });
    }
}
