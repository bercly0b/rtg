use tdlib_rs::enums::ChatList as TdChatList;
use tdlib_rs::types::Chat;

use crate::domain::chat::{ChatSummary, WarningMark};
use crate::domain::chat_folder::ChatListKind;
use crate::telegram::tdlib_cache::TdLibCache;
use crate::telegram::tdlib_client::TdLibError;
use crate::usecases::list_chats::ListChatsSourceError;
use crate::usecases::resolve_mention::MentionSourceError;

use super::error_mapping::{is_unknown_username, map_list_chats_error};
use super::TdLibAuthBackend;

/// Abstraction over TDLib data access for chat list resolution.
///
/// Separates cache reads from TDLib API calls, enabling unit tests
/// with a fake implementation that never touches real TDLib.
///
/// Every method here sits on the chat-list build path, which runs before the
/// first paint of the chat list. Methods must be answerable locally (TDLib
/// SQLite at worst, and only as a cache-miss fallback) — never add a method
/// that performs a server round-trip. Data that requires the server must be
/// derived from the update-driven `TdLibCache` or resolved by a background
/// task after the list is delivered (see the unread-topic badge warm-up).
/// `warm_cache_first_load_makes_no_tdlib_calls` enforces this invariant.
pub(super) trait ChatDataResolver {
    fn cache(&self) -> &TdLibCache;
    fn get_chat(&self, chat_id: i64) -> Result<Chat, TdLibError>;
    fn get_user(&self, user_id: i64) -> Result<tdlib_rs::types::User, TdLibError>;
}

impl ChatDataResolver for crate::telegram::tdlib_client::TdLibClient {
    fn cache(&self) -> &TdLibCache {
        self.cache()
    }

    fn get_chat(&self, chat_id: i64) -> Result<Chat, TdLibError> {
        self.get_chat(chat_id)
    }

    fn get_user(&self, user_id: i64) -> Result<tdlib_rs::types::User, TdLibError> {
        self.get_user(user_id)
    }
}

impl TdLibAuthBackend {
    /// Lists chat summaries from TDLib.
    ///
    /// Fetches chats from `list` and maps them to domain `ChatSummary`.
    /// When `force` is `true`, bypasses the in-memory cache and reads every chat
    /// directly from TDLib's SQLite via `get_chat()` — guarantees fresh data at
    /// the cost of ~1-2ms per chat.
    ///
    /// # Errors
    ///
    /// - [`ListChatsSourceError::Unauthorized`] — TDLib rejected `getChats`
    ///   because the session is not authorized (code 401 or an `unauthorized`
    ///   message).
    /// - [`ListChatsSourceError::Unavailable`] — `getChats` failed for any other
    ///   reason; TDLib returned chat IDs but none of them resolved; or it
    ///   returned no IDs without reporting that the whole list is loaded.
    ///
    /// A failed `loadChats` is not an error: the list falls back to the chats
    /// TDLib already has locally. Chats that fail to resolve individually are
    /// skipped.
    pub fn list_chat_summaries(
        &self,
        list: ChatListKind,
        limit: usize,
        force: bool,
    ) -> Result<(Vec<ChatSummary>, bool), ListChatsSourceError> {
        let limit_i32 = i32::try_from(limit).unwrap_or(i32::MAX);
        let td_list = crate::telegram::tdlib_mappers::map_chat_list_kind(list);

        let result = self
            .client
            .get_chats(td_list.clone(), limit_i32)
            .map_err(map_list_chats_error)?;

        tracing::debug!(
            ?list,
            count = result.chat_ids.len(),
            all_loaded = result.all_loaded,
            force,
            "Fetched chat IDs from TDLib"
        );

        resolve_chat_list(
            &*self.client,
            &td_list,
            result.chat_ids,
            result.all_loaded,
            force,
        )
    }

    /// Finds the chat behind a mention via `searchPublicChat`; `Ok(None)` when
    /// nobody holds `username`.
    pub fn resolve_mention(
        &self,
        username: &str,
    ) -> Result<Option<ChatSummary>, MentionSourceError> {
        summarize_public_chat(&*self.client, self.client.search_public_chat(username))
    }

    /// Moves a chat into `list` via `addChatToList`.
    pub fn add_chat_to_list(&self, chat_id: i64, list: ChatListKind) -> Result<(), TdLibError> {
        self.client.add_chat_to_list(
            chat_id,
            crate::telegram::tdlib_mappers::map_chat_list_kind(list),
        )
    }
}

/// Turns the outcome of `searchPublicChat` into the summary of the found chat.
///
/// The summary is built as for the main list: the found chat may be in no
/// chat list at all, and the caller only opens it.
pub(super) fn summarize_public_chat(
    resolver: &dyn ChatDataResolver,
    found: Result<Chat, TdLibError>,
) -> Result<Option<ChatSummary>, MentionSourceError> {
    let chat = match found {
        Ok(chat) => chat,
        Err(error) if is_unknown_username(&error) => return Ok(None),
        Err(error) => {
            tracing::warn!(error = %error, "searchPublicChat failed");
            return Err(MentionSourceError::Unavailable);
        }
    };
    let chat_id = chat.id;
    resolver.cache().upsert_chat(chat);
    build_summaries_from_ids(resolver, &TdChatList::Main, vec![chat_id], false)
        .pop()
        .map(Some)
        .ok_or(MentionSourceError::Unavailable)
}

/// Resolves the chat IDs returned by `getChats` for `list` into summaries.
///
/// Reports `Unavailable` when TDLib returned IDs but none of them resolved,
/// or returned no IDs without signalling that the whole list is loaded.
pub(super) fn resolve_chat_list(
    resolver: &dyn ChatDataResolver,
    list: &TdChatList,
    chat_ids: Vec<i64>,
    all_loaded: bool,
    force: bool,
) -> Result<(Vec<ChatSummary>, bool), ListChatsSourceError> {
    let requested_count = chat_ids.len();
    let summaries = build_summaries_from_ids(resolver, list, chat_ids, force);

    if requested_count > 0 && summaries.is_empty() {
        tracing::warn!(
            requested_count,
            "all chats failed to resolve from TDLib and cache"
        );
        return Err(ListChatsSourceError::Unavailable);
    }

    if requested_count == 0 && !all_loaded {
        tracing::warn!("TDLib returned zero chat IDs without all-loaded signal");
        return Err(ListChatsSourceError::Unavailable);
    }

    Ok((summaries, all_loaded))
}

/// Builds domain `ChatSummary` list from raw TDLib chat IDs of `list`.
///
/// `is_pinned` is taken from each chat's position in `list`, so a folder
/// shows the chats pinned in that folder rather than in the main list.
///
/// When `force` is `false` (default), uses the update-driven cache for
/// lookups — fast in-memory reads. Falls back to `get_chat` (TDLib SQLite)
/// on cache miss and populates the cache from the result.
///
/// When `force` is `true`, bypasses the cache entirely and calls `get_chat`
/// for every chat. This guarantees fresh data from TDLib's SQLite, which is
/// always up-to-date after `loadChats()`. Used for user-initiated refreshes
/// where stale data is unacceptable.
pub(super) fn build_summaries_from_ids(
    resolver: &dyn ChatDataResolver,
    list: &TdChatList,
    chat_ids: Vec<i64>,
    force: bool,
) -> Vec<ChatSummary> {
    let cache = resolver.cache();
    let requested = chat_ids.len();
    let mut summaries = Vec::with_capacity(requested);

    for chat_id in chat_ids {
        let chat = if force {
            match resolver.get_chat(chat_id) {
                Ok(c) => {
                    cache.upsert_chat(c.clone());
                    c
                }
                Err(e) => {
                    tracing::debug!(chat_id, error = %e, "chat missing from TDLib (force refresh)");
                    continue;
                }
            }
        } else {
            match cache.get_chat(chat_id) {
                Some(c) => c,
                None => match resolver.get_chat(chat_id) {
                    Ok(c) => {
                        cache.upsert_chat(c.clone());
                        c
                    }
                    Err(e) => {
                        tracing::debug!(chat_id, error = %e, "chat missing from cache and TDLib");
                        continue;
                    }
                },
            }
        };

        let (sender_name, is_online, is_bot, is_forum, warning_mark) =
            resolve_chat_metadata(resolver, &chat, cache);
        let mut summary = crate::telegram::tdlib_mappers::map_chat_to_summary(
            &chat,
            list,
            sender_name,
            is_online,
            is_bot,
            is_forum,
            warning_mark,
        );
        // TDLib's chat-level `unread_count` is unreliable for forums, so the
        // badge instead shows the number of topics with unread messages,
        // derived from the update-driven topic cache — no server round-trip
        // on the chat-list path. `None` (chat not seeded yet) hides the badge
        // until the background warm-up delivers the count.
        if is_forum {
            summary.unread_topic_count = cache.unread_forum_topic_count(chat_id);
        }
        summaries.push(summary);
    }

    let unresolved = requested - summaries.len();
    if unresolved > 0 {
        tracing::warn!(
            unresolved,
            requested,
            force,
            "chats skipped: missing from cache and TDLib"
        );
    }

    summaries
}

/// Resolves additional metadata for a chat (sender name, online status, forum
/// flag, warning mark).
///
/// Uses the cache for user lookups. Falls back to `get_user` on miss.
/// `is_forum` is read from the cached `Supergroup` — TDLib guarantees that
/// `updateSupergroup` arrives before the supergroup ID surfaces in any
/// response, so for supergroup chats the cache lookup is race-free. Missing
/// supergroup data defaults to `false`.
fn resolve_chat_metadata(
    resolver: &dyn ChatDataResolver,
    chat: &Chat,
    cache: &TdLibCache,
) -> (
    Option<String>,
    Option<bool>,
    bool,
    bool,
    Option<WarningMark>,
) {
    use crate::domain::chat::ChatType;
    use crate::telegram::tdlib_mappers;

    let chat_type = tdlib_mappers::map_chat_type(&chat.r#type);

    let supergroup = match &chat.r#type {
        tdlib_rs::enums::ChatType::Supergroup(sg) => cache.get_supergroup(sg.supergroup_id),
        _ => None,
    };
    let is_forum = supergroup.as_ref().is_some_and(|s| s.is_forum);

    let user = tdlib_mappers::get_private_chat_user_id(&chat.r#type)
        .and_then(|user_id| resolve_user(resolver, cache, user_id));
    let (is_online, is_bot) = match &user {
        Some(u) => (
            Some(tdlib_mappers::is_user_online(&u.status)),
            matches!(u.r#type, tdlib_rs::enums::UserType::Bot(_)),
        ),
        None => (None, false),
    };

    let verification = match (&user, &supergroup) {
        (Some(u), _) => u.verification_status.as_ref(),
        (None, Some(s)) => s.verification_status.as_ref(),
        (None, None) => None,
    };
    let warning_mark = tdlib_mappers::map_warning_mark(chat, verification);

    let sender_name = if matches!(chat_type, ChatType::Group | ChatType::Channel) {
        chat.last_message.as_ref().and_then(|msg| {
            let user_id = tdlib_mappers::get_sender_user_id(&msg.sender_id)?;
            let user = resolve_user(resolver, cache, user_id)?;
            Some(tdlib_mappers::format_user_name(&user))
        })
    } else {
        None
    };

    (sender_name, is_online, is_bot, is_forum, warning_mark)
}

/// Resolves a user from cache, falling back to TDLib on miss.
///
/// Populates the cache on successful TDLib fetch. Logs a warning
/// when the user cannot be resolved from either source.
pub(super) fn resolve_user(
    resolver: &dyn ChatDataResolver,
    cache: &TdLibCache,
    user_id: i64,
) -> Option<tdlib_rs::types::User> {
    if let Some(u) = cache.get_user(user_id) {
        return Some(u);
    }
    match resolver.get_user(user_id) {
        Ok(u) => {
            cache.upsert_user(u.clone());
            Some(u)
        }
        Err(e) => {
            tracing::debug!(user_id, error = %e, "user missing from cache and TDLib");
            None
        }
    }
}

#[cfg(test)]
mod tests;
