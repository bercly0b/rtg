use std::sync::{mpsc::Sender, Arc};

use crate::{
    domain::message::Message,
    usecases::load_messages::{load_messages, HistoryPart, LoadMessagesQuery, MessagesSource},
};

use super::{error_mapping::map_load_messages_error, BackgroundError, BackgroundTaskResult};

/// Loads one part of a history; the result variant mirrors the part.
pub(super) fn dispatch_load_history_part<M: MessagesSource + Send + Sync + 'static>(
    source: &Arc<M>,
    tx: &Sender<BackgroundTaskResult>,
    chat_id: i64,
    topic_id: Option<i32>,
    part: HistoryPart,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-messages".into())
        .spawn(move || {
            tracing::debug!(chat_id, ?topic_id, ?part, "background: fetching messages");
            let query = LoadMessagesQuery::part(chat_id, topic_id, part);
            let result = load_messages(source.as_ref(), query)
                .map(|output| output.messages)
                .map_err(|error| {
                    tracing::warn!(chat_id, ?part, error = ?error, "background: messages fetch failed");
                    BackgroundError::new(map_load_messages_error(&error))
                });

            let _ = tx.send(history_part_result(chat_id, topic_id, part, result));
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn messages background thread");
        let _ = tx_fallback.send(history_part_result(
            chat_id,
            topic_id,
            part,
            Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        ));
    }
}

fn history_part_result(
    chat_id: i64,
    topic_id: Option<i32>,
    part: HistoryPart,
    result: Result<Vec<Message>, BackgroundError>,
) -> BackgroundTaskResult {
    match part {
        HistoryPart::Latest => BackgroundTaskResult::MessagesLoaded {
            chat_id,
            topic_id,
            result,
        },
        HistoryPart::OlderThan(from_message_id) => BackgroundTaskResult::OlderMessagesLoaded {
            chat_id,
            topic_id,
            from_message_id,
            result,
        },
        HistoryPart::NewerThan(from_message_id) => BackgroundTaskResult::NewerMessagesLoaded {
            chat_id,
            topic_id,
            from_message_id,
            result,
        },
        HistoryPart::Around(message_id) => BackgroundTaskResult::MessagesAroundLoaded {
            chat_id,
            topic_id,
            message_id,
            result,
        },
    }
}

pub(super) fn dispatch_prefetch_messages<M: MessagesSource + Send + Sync + 'static>(
    source: &Arc<M>,
    tx: &Sender<BackgroundTaskResult>,
    chat_id: i64,
    topic_id: Option<i32>,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-prefetch".into())
        .spawn(move || {
            tracing::debug!(chat_id, ?topic_id, "background: prefetching messages");
            let query = match topic_id {
                Some(tid) => LoadMessagesQuery::for_topic(chat_id, tid),
                None => LoadMessagesQuery::new(chat_id),
            };
            let result = load_messages(source.as_ref(), query)
                .map(|output| output.messages)
                .map_err(|error| {
                    tracing::warn!(chat_id, error = ?error, "background: prefetch failed");
                    BackgroundError::new(map_load_messages_error(&error))
                });

            let _ = tx.send(BackgroundTaskResult::MessagesPrefetched { chat_id, result });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn prefetch background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::MessagesPrefetched {
            chat_id,
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        });
    }
}
