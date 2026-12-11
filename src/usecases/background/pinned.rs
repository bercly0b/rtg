use std::sync::{mpsc::Sender, Arc};

use crate::{
    domain::global_search_state::SearchedChat, usecases::pinned_messages::PinnedMessagesSource,
};

use super::{BackgroundError, BackgroundTaskResult};

const PINNED_MESSAGES_UNAVAILABLE: &str = "PINNED_MESSAGES_UNAVAILABLE";
const THREAD_SPAWN_FAILED: &str = "THREAD_SPAWN_FAILED";

pub(super) fn dispatch_pinned_message_count<C: PinnedMessagesSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    chat: SearchedChat,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-pinned-count".into())
        .spawn(move || {
            tracing::debug!("background: counting pinned messages");
            let result = source
                .pinned_message_count(chat)
                .map_err(|_| BackgroundError::new(PINNED_MESSAGES_UNAVAILABLE));

            let _ = tx.send(BackgroundTaskResult::PinnedMessageCountLoaded { chat, result });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn pinned message count background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::PinnedMessageCountLoaded {
            chat,
            result: Err(BackgroundError::new(THREAD_SPAWN_FAILED)),
        });
    }
}

pub(super) fn dispatch_pinned_messages<C: PinnedMessagesSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    chat: SearchedChat,
    offset: String,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();
    let offset_fallback = offset.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-pinned-messages".into())
        .spawn(move || {
            tracing::debug!("background: loading pinned messages");
            let result = source
                .pinned_messages(chat, &offset)
                .map_err(|_| BackgroundError::new(PINNED_MESSAGES_UNAVAILABLE));

            let _ = tx.send(BackgroundTaskResult::PinnedMessagesLoaded {
                chat,
                offset,
                result,
            });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn pinned messages background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::PinnedMessagesLoaded {
            chat,
            offset: offset_fallback,
            result: Err(BackgroundError::new(THREAD_SPAWN_FAILED)),
        });
    }
}
