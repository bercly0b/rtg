use std::sync::{mpsc::Sender, Arc};

use crate::{
    domain::global_search_state::{ChatScope, SearchedChat},
    usecases::global_search::{queried_username, GlobalSearchSource},
};

use super::{BackgroundError, BackgroundTaskResult};

const SEARCH_UNAVAILABLE: &str = "GLOBAL_SEARCH_UNAVAILABLE";
const THREAD_SPAWN_FAILED: &str = "THREAD_SPAWN_FAILED";

pub(super) fn dispatch_search_chats<C: GlobalSearchSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    query: String,
    scope: ChatScope,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();
    let query_fallback = query.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-search-chats".into())
        .spawn(move || {
            tracing::debug!(?scope, "background: searching chats");
            let result = source
                .search_chats(&searched_text(&*source, &query), scope)
                .map_err(|_| BackgroundError::new(SEARCH_UNAVAILABLE));

            let _ = tx.send(BackgroundTaskResult::ChatsFound {
                query,
                scope,
                result,
            });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn the background thread of a search for chats");
        let _ = tx_fallback.send(BackgroundTaskResult::ChatsFound {
            query: query_fallback,
            scope,
            result: Err(BackgroundError::new(THREAD_SPAWN_FAILED)),
        });
    }
}

pub(super) fn dispatch_search_messages<C: GlobalSearchSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    chat: Option<SearchedChat>,
    query: String,
    offset: String,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();
    let query_fallback = query.clone();
    let offset_fallback = offset.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-search-messages".into())
        .spawn(move || {
            tracing::debug!("background: searching messages");
            let result = match chat {
                Some(chat) => source.search_chat_messages(chat, &query, &offset),
                None => source.search_messages(&searched_text(&*source, &query), &offset),
            }
            .map_err(|_| BackgroundError::new(SEARCH_UNAVAILABLE));

            let _ = tx.send(BackgroundTaskResult::MessagesFound {
                chat,
                query,
                offset,
                result,
            });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn message search background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::MessagesFound {
            chat,
            query: query_fallback,
            offset: offset_fallback,
            result: Err(BackgroundError::new(THREAD_SPAWN_FAILED)),
        });
    }
}

pub(super) fn dispatch_look_up_username<C: GlobalSearchSource + Send + Sync + 'static>(
    source: &Arc<C>,
    tx: &Sender<BackgroundTaskResult>,
    query: String,
) {
    let source = Arc::clone(source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();
    let query_fallback = query.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-look-up-username".into())
        .spawn(move || {
            tracing::debug!("background: looking up a username");
            let username = queried_username(&*source, &query);
            let result = username.as_deref().map_or(Ok(None), |username| {
                source
                    .look_up_username(username)
                    .map_err(|_| BackgroundError::new(SEARCH_UNAVAILABLE))
            });

            let _ = tx.send(BackgroundTaskResult::UsernameLookedUp {
                query,
                username,
                result,
            });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn username lookup background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::UsernameLookedUp {
            query: query_fallback,
            username: None,
            result: Err(BackgroundError::new(THREAD_SPAWN_FAILED)),
        });
    }
}

/// What the sections of global search look for: a link to a public chat is
/// searched for as `@name`, any other query as it is.
fn searched_text(source: &impl GlobalSearchSource, query: &str) -> String {
    match source.public_chat_username(query) {
        Some(username) => format!("@{username}"),
        None => query.to_owned(),
    }
}
