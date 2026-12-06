use std::sync::{mpsc::Sender, Arc};

use crate::domain::chat_folder::ChatListKind;
use crate::usecases::chat_lifecycle::{
    ChatLifecycle, ChatListMover, ChatReadMarker, FileDownloader, MessageDeleter,
};

use super::BackgroundTaskResult;

pub(super) fn dispatch_open_chat<L: ChatLifecycle + Send + Sync + 'static>(
    lifecycle: &Arc<L>,
    chat_id: i64,
) {
    let lifecycle = Arc::clone(lifecycle);

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-open-chat".into())
        .spawn(move || {
            tracing::debug!(chat_id, "background: opening chat in TDLib");
            // Continuing is safe: the history load does not depend on the chat
            // being open. Until the next open, TDLib only withholds
            // supergroup/channel updates and leaves viewed messages unread.
            if let Err(e) = lifecycle.open_chat(chat_id) {
                tracing::error!(chat_id, error = ?e, "background: openChat failed");
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn open chat background thread");
    }
}

pub(super) fn dispatch_close_chat<L: ChatLifecycle + Send + Sync + 'static>(
    lifecycle: &Arc<L>,
    chat_id: i64,
) {
    let lifecycle = Arc::clone(lifecycle);

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-close-chat".into())
        .spawn(move || {
            tracing::debug!(chat_id, "background: closing chat in TDLib");
            if let Err(e) = lifecycle.close_chat(chat_id) {
                tracing::warn!(chat_id, error = ?e, "background: closeChat failed");
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn close chat background thread");
    }
}

pub(super) fn dispatch_mark_as_read<L: ChatReadMarker + Send + Sync + 'static>(
    lifecycle: &Arc<L>,
    chat_id: i64,
    topic_id: Option<i32>,
    message_ids: Vec<i64>,
) {
    let lifecycle = Arc::clone(lifecycle);

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-mark-read".into())
        .spawn(move || {
            tracing::debug!(
                chat_id,
                ?topic_id,
                message_count = message_ids.len(),
                "background: marking messages as read"
            );
            if let Err(e) = lifecycle.mark_messages_read(chat_id, topic_id, message_ids) {
                tracing::warn!(chat_id, error = ?e, "background: viewMessages failed");
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn mark-as-read background thread");
    }
}

pub(super) fn dispatch_mark_chat_as_read<
    L: ChatLifecycle + ChatReadMarker + Send + Sync + 'static,
>(
    lifecycle: &Arc<L>,
    chat_id: i64,
    last_message_id: i64,
) {
    let lifecycle = Arc::clone(lifecycle);

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-mark-chat-read".into())
        .spawn(move || {
            tracing::debug!(chat_id, last_message_id, "background: marking chat as read from chat list");
            if let Err(e) = lifecycle.open_chat(chat_id) {
                tracing::warn!(chat_id, error = ?e, "background: openChat failed during mark-chat-read");
                return;
            }
            if let Err(e) = lifecycle.mark_messages_read(chat_id, None, vec![last_message_id]) {
                tracing::warn!(chat_id, error = ?e, "background: viewMessages failed during mark-chat-read");
            }
            if let Err(e) = lifecycle.close_chat(chat_id) {
                tracing::warn!(chat_id, error = ?e, "background: closeChat failed during mark-chat-read");
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn mark-chat-as-read background thread");
    }
}

pub(super) fn dispatch_add_chat_to_list<L: ChatListMover + Send + Sync + 'static>(
    lifecycle: &Arc<L>,
    tx: &Sender<BackgroundTaskResult>,
    chat_id: i64,
    list: ChatListKind,
) {
    let lifecycle = Arc::clone(lifecycle);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-add-chat-to-list".into())
        .spawn(move || {
            tracing::debug!(chat_id, ?list, "background: adding chat to chat list");
            if let Err(e) = lifecycle.add_chat_to_list(chat_id, list) {
                tracing::warn!(chat_id, ?list, error = ?e, "background: addChatToList failed");
                let _ = tx.send(BackgroundTaskResult::AddChatToListFailed { chat_id, list });
            }
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn add chat to list background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::AddChatToListFailed { chat_id, list });
    }
}

pub(super) fn dispatch_delete_message<L: MessageDeleter + Send + Sync + 'static>(
    lifecycle: &Arc<L>,
    chat_id: i64,
    message_id: i64,
) {
    let lifecycle = Arc::clone(lifecycle);

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-delete-msg".into())
        .spawn(move || {
            tracing::debug!(chat_id, message_id, "background: deleting message");
            let ids = vec![message_id];
            if let Err(e) = lifecycle.delete_messages(chat_id, ids.clone(), true) {
                tracing::debug!(chat_id, message_id, error = ?e, "revoke delete failed, trying self-only");
                if let Err(e2) = lifecycle.delete_messages(chat_id, ids, false) {
                    tracing::warn!(chat_id, message_id, error = ?e2, "self-only delete also failed");
                }
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn delete message background thread");
    }
}

pub(super) fn dispatch_download_file<L: FileDownloader + Send + Sync + 'static>(
    lifecycle: &Arc<L>,
    file_id: i32,
) {
    let lifecycle = Arc::clone(lifecycle);

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-download".into())
        .spawn(move || {
            tracing::debug!(file_id, "background: starting file download");
            if let Err(e) = lifecycle.download_file(file_id) {
                tracing::warn!(file_id, error = ?e, "background: downloadFile failed");
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn download file background thread");
    }
}
