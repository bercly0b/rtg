use std::sync::{mpsc::Sender, Arc};

use crate::domain::message::MessageLocation;
use crate::usecases::{
    chat_subtitle::{ChatInfoQuery, ChatSubtitleError, ChatSubtitleQuery, ChatSubtitleSource},
    locate_message::{LocateMessageError, MessageLocator},
    message_info::{MessageInfoQuery, MessageInfoSource},
    resolve_mention::MentionSource,
};

use super::{BackgroundError, BackgroundTaskResult};

/// Error code of a chat info lookup by a username nobody holds.
pub const CHAT_INFO_NOT_FOUND: &str = "CHAT_INFO_NOT_FOUND";
/// Error code of a lookup of a message that does not exist.
pub const MESSAGE_NOT_FOUND: &str = "MESSAGE_NOT_FOUND";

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
