use std::sync::{mpsc::Sender, Arc};

use crate::domain::{chat_folder::ChatListKind, message::MessageLocation};
use crate::usecases::{
    chat_lifecycle::{
        ChatLifecycle, ChatListMover, ChatReadMarker, FileDownloader, MessageDeleter,
    },
    chat_subtitle::{ChatInfoQuery, ChatSubtitleError, ChatSubtitleQuery, ChatSubtitleSource},
    list_chats::{list_chats, ListChatsQuery, ListChatsSource},
    list_forum_topics::{list_forum_topics, ForumTopicsSource, ListForumTopicsQuery},
    locate_message::{LocateMessageError, MessageLocator},
    message_info::{MessageInfoQuery, MessageInfoSource},
    message_reactions::{AddReactionQuery, AvailableReactionsQuery, ReactionSource},
    resolve_mention::MentionSource,
};

use super::{
    error_mapping::{map_list_chats_error, map_list_forum_topics_error},
    BackgroundError, BackgroundTaskResult,
};

/// Error code of a chat info lookup by a username nobody holds.
pub const CHAT_INFO_NOT_FOUND: &str = "CHAT_INFO_NOT_FOUND";
/// Error code of a lookup of a message that does not exist.
pub const MESSAGE_NOT_FOUND: &str = "MESSAGE_NOT_FOUND";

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

pub(super) fn dispatch_chat_subtitle<S: ChatSubtitleSource + Send + Sync + 'static>(
    source: &Arc<S>,
    tx: &Sender<BackgroundTaskResult>,
    query: ChatSubtitleQuery,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let chat_id = query.chat_id;

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-subtitle".into())
        .spawn(move || {
            tracing::debug!(chat_id, "background: resolving chat subtitle");
            let result = source
                .resolve_chat_subtitle(&query)
                .map_err(|_| BackgroundError::new("SUBTITLE_UNAVAILABLE"));

            let _ = tx.send(BackgroundTaskResult::ChatSubtitleLoaded { chat_id, result });
        })
    {
        tracing::error!(error = %error, "failed to spawn subtitle background thread");
    }
}

pub(super) fn dispatch_chat_info<S: ChatSubtitleSource + Send + Sync + 'static>(
    source: &Arc<S>,
    tx: &Sender<BackgroundTaskResult>,
    query: ChatInfoQuery,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();
    let subject_fallback = query.subject.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-chat-info".into())
        .spawn(move || {
            tracing::debug!("background: resolving chat info");
            let result = source.resolve_chat_info(&query).map_err(|error| {
                BackgroundError::new(match error {
                    ChatSubtitleError::NotFound => CHAT_INFO_NOT_FOUND,
                    ChatSubtitleError::Unavailable => "CHAT_INFO_UNAVAILABLE",
                })
            });

            let _ = tx.send(BackgroundTaskResult::ChatInfoLoaded {
                subject: query.subject,
                result,
            });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn chat info background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::ChatInfoLoaded {
            subject: subject_fallback,
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        });
    }
}

pub(super) fn dispatch_resolve_mention<C: MentionSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    username: String,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();
    let username_fallback = username.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-mention".into())
        .spawn(move || {
            tracing::debug!("background: resolving mention");
            let result = source
                .resolve_mention(&username)
                .map_err(|_| BackgroundError::new("MENTION_UNAVAILABLE"));

            let _ = tx.send(BackgroundTaskResult::MentionResolved { username, result });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn mention background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::MentionResolved {
            username: username_fallback,
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        });
    }
}

pub(super) fn dispatch_locate_message<C: MessageLocator + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    location: MessageLocation,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-locate-message".into())
        .spawn(move || {
            tracing::debug!("background: locating a message");
            let result = source.locate_message(location).map_err(|error| {
                BackgroundError::new(match error {
                    LocateMessageError::NotFound => MESSAGE_NOT_FOUND,
                    LocateMessageError::Unavailable => "MESSAGE_UNAVAILABLE",
                })
            });

            let _ = tx.send(BackgroundTaskResult::MessageLocated { location, result });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn message lookup background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::MessageLocated {
            location,
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        });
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

pub(super) fn dispatch_message_info<S: MessageInfoSource + Send + Sync + 'static>(
    source: &Arc<S>,
    tx: &Sender<BackgroundTaskResult>,
    query: MessageInfoQuery,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();
    let chat_id = query.chat_id;
    let message_id = query.message_id;

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-msg-info".into())
        .spawn(move || {
            tracing::debug!(chat_id, message_id, "background: resolving message info");
            let result = source
                .resolve_message_info(&query)
                .map_err(|_| BackgroundError::new("MESSAGE_INFO_UNAVAILABLE"));

            let _ = tx.send(BackgroundTaskResult::MessageInfoLoaded {
                chat_id,
                message_id,
                result,
            });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn message info background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::MessageInfoLoaded {
            chat_id,
            message_id,
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        });
    }
}

pub(super) fn dispatch_available_reactions<S: ReactionSource + Send + Sync + 'static>(
    source: &Arc<S>,
    tx: &Sender<BackgroundTaskResult>,
    query: AvailableReactionsQuery,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();
    let chat_id = query.chat_id;
    let message_id = query.message_id;

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-reactions".into())
        .spawn(move || {
            tracing::debug!(
                chat_id,
                message_id,
                "background: loading available reactions"
            );
            let result = source
                .get_available_reactions(&query)
                .map_err(|_| BackgroundError::new("REACTIONS_UNAVAILABLE"));

            let _ = tx.send(BackgroundTaskResult::AvailableReactionsLoaded {
                chat_id,
                message_id,
                result,
            });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn reactions background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::AvailableReactionsLoaded {
            chat_id,
            message_id,
            result: Err(BackgroundError::new("THREAD_SPAWN_FAILED")),
        });
    }
}

pub(super) fn dispatch_add_reaction<S: ReactionSource + Send + Sync + 'static>(
    source: &Arc<S>,
    chat_id: i64,
    message_id: i64,
    emoji: String,
) {
    let source = Arc::clone(source);

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-add-reaction".into())
        .spawn(move || {
            tracing::debug!(chat_id, message_id, ?emoji, "background: adding reaction");
            let query = AddReactionQuery {
                chat_id,
                message_id,
                emoji,
            };
            if let Err(e) = source.add_reaction(&query) {
                tracing::warn!(chat_id, message_id, error = ?e, "background: add reaction failed");
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn add reaction background thread");
    }
}

pub(super) fn dispatch_remove_reaction<S: ReactionSource + Send + Sync + 'static>(
    source: &Arc<S>,
    chat_id: i64,
    message_id: i64,
    emoji: String,
) {
    let source = Arc::clone(source);

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-remove-reaction".into())
        .spawn(move || {
            tracing::debug!(chat_id, message_id, ?emoji, "background: removing reaction");
            let query = AddReactionQuery {
                chat_id,
                message_id,
                emoji,
            };
            if let Err(e) = source.remove_reaction(&query) {
                tracing::warn!(chat_id, message_id, error = ?e, "background: remove reaction failed");
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn remove reaction background thread");
    }
}
