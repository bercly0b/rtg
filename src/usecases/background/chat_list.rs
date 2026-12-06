use std::sync::{mpsc::Sender, Arc};

use crate::domain::chat_folder::ChatListKind;
use crate::usecases::{
    list_chats::{list_chats, ListChatsQuery, ListChatsSource},
    list_forum_topics::{list_forum_topics, ForumTopicsSource, ListForumTopicsQuery},
};

use super::{
    error_mapping::{map_list_chats_error, map_list_forum_topics_error},
    BackgroundError, BackgroundTaskResult,
};

pub(super) fn dispatch_chat_list<C: ListChatsSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    list: ChatListKind,
    force: bool,
    limit: usize,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-chat-list".into())
        .spawn(move || {
            tracing::debug!(?list, force, limit, "background: fetching chat list");
            let query = ListChatsQuery { list, force, limit };
            let result = list_chats(source.as_ref(), query);
            match result {
                Ok(output) => {
                    let _ = tx.send(BackgroundTaskResult::ChatListLoaded {
                        list,
                        result: Ok(output.chats),
                        all_loaded: output.all_loaded,
                    });
                }
                Err(error) => {
                    tracing::warn!(error = ?error, "background: chat list fetch failed");
                    let _ = tx.send(BackgroundTaskResult::ChatListLoaded {
                        list,
                        result: Err(BackgroundError::new(map_list_chats_error(&error))),
                        all_loaded: false,
                    });
                }
            }
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn chat list background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::ChatListLoaded {
            list,
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
            all_loaded: false,
        });
    }
}

pub(super) fn dispatch_load_forum_topics<C: ForumTopicsSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    chat_id: i64,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-forum-topics".into())
        .spawn(move || {
            tracing::debug!(chat_id, "background: fetching forum topics");
            let query = ListForumTopicsQuery::new(chat_id);
            let result = list_forum_topics(source.as_ref(), query);
            match result {
                Ok(output) => {
                    let _ = tx.send(BackgroundTaskResult::ForumTopicsLoaded {
                        chat_id,
                        result: Ok(output.topics),
                    });
                }
                Err(error) => {
                    tracing::warn!(chat_id, error = ?error, "background: forum topics fetch failed");
                    let _ = tx.send(BackgroundTaskResult::ForumTopicsLoaded {
                        chat_id,
                        result: Err(BackgroundError::new(map_list_forum_topics_error(&error))),
                    });
                }
            }
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn forum topics background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::ForumTopicsLoaded {
            chat_id,
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        });
    }
}

/// Resolves unread-topic counts for forums whose badge is unknown.
///
/// One thread sweeps all requested chats sequentially: each fetch also seeds
/// the TDLib-layer topic cache, so subsequent chat-list rebuilds read the
/// counts locally. A failed chat is skipped (logged); the single result is
/// always sent so the orchestrator can clear its in-flight guard.
pub(super) fn dispatch_forum_unread_counts<C: ForumTopicsSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    chat_ids: Vec<i64>,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-forum-unread".into())
        .spawn(move || {
            tracing::debug!(
                chat_count = chat_ids.len(),
                "background: resolving forum unread-topic counts"
            );
            let mut counts = Vec::with_capacity(chat_ids.len());
            for chat_id in chat_ids {
                match list_forum_topics(source.as_ref(), ListForumTopicsQuery::new(chat_id)) {
                    Ok(output) => {
                        let unread =
                            output.topics.iter().filter(|t| t.unread_count > 0).count() as u32;
                        counts.push((chat_id, unread));
                    }
                    Err(error) => {
                        tracing::warn!(
                            chat_id,
                            error = ?error,
                            "background: forum unread count fetch failed"
                        );
                    }
                }
            }
            let _ = tx.send(BackgroundTaskResult::ForumUnreadCountsLoaded { counts });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn forum unread counts background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::ForumUnreadCountsLoaded { counts: vec![] });
    }
}
