//! Thread-safe cache for TDLib chats and users.
//!
//! Populated by the TDLib update loop from `updateNewChat` and `updateUser`
//! events. Read by `build_summaries_from_ids` and `MessageMapper` to avoid
//! per-item `get_chat`/`get_user` TDLib calls.
//!
//! TDLib guarantees that `updateNewChat`/`updateUser` arrive before the
//! corresponding ID is returned to the application, so cache lookups
//! should always succeed for IDs obtained from TDLib responses.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, RwLock};

use tdlib_rs::types::{Chat, ChatPosition, ForumTopic, Supergroup, User};

mod cached_chat;
mod cached_user;

pub use cached_chat::{CachedChat, CachedLastMessage};
pub use cached_user::{CachedSupergroup, CachedUser};

/// Thread-safe cache for TDLib objects populated by the update loop.
///
/// Uses `RwLock` for concurrent read access from background threads
/// with exclusive write access from the update loop thread.
#[derive(Debug, Clone)]
pub struct TdLibCache {
    inner: Arc<RwLock<CacheInner>>,
    /// Current user's TDLib user ID, set from `updateOption("my_id")`.
    /// 0 means not yet known.
    my_user_id: Arc<AtomicI64>,
}

#[derive(Debug, Default)]
struct CacheInner {
    chats: HashMap<i64, CachedChat>,
    users: HashMap<i64, CachedUser>,
    supergroups: HashMap<i64, CachedSupergroup>,
    /// Per-forum topic read state, keyed by chat id then topic id. A chat is
    /// present only after a `getForumTopics` snapshot seeded it — updates for
    /// unseeded chats are dropped, since a partial picture would produce a
    /// wrong unread-topic count.
    forum_topics: HashMap<i64, HashMap<i32, TopicReadState>>,
}

/// Read state of a single forum topic, sufficient to derive "has unread".
///
/// `unread_count` is not tracked: `updateForumTopic` does not carry it, so the
/// verdict is derived from the watermark of incoming message ids vs the last
/// read position — both of which TDLib does push.
#[derive(Debug, Clone, Copy)]
struct TopicReadState {
    max_incoming_message_id: i64,
    last_read_inbox_message_id: i64,
}

impl TopicReadState {
    fn is_unread(&self) -> bool {
        self.max_incoming_message_id > self.last_read_inbox_message_id
    }
}

impl TdLibCache {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(CacheInner::default())),
            my_user_id: Arc::new(AtomicI64::new(0)),
        }
    }

    /// Stores the current user's ID (from TDLib `updateOption("my_id")`).
    pub fn set_my_user_id(&self, user_id: i64) {
        self.my_user_id.store(user_id, Ordering::Relaxed);
    }

    /// Returns the current user's ID, or `None` if not yet known.
    pub fn my_user_id(&self) -> Option<i64> {
        let id = self.my_user_id.load(Ordering::Relaxed);
        if id != 0 {
            Some(id)
        } else {
            None
        }
    }

    /// Inserts or replaces a chat in the cache. Returns what the cache keeps of it.
    pub fn upsert_chat(&self, chat: Chat) -> CachedChat {
        let cached = CachedChat::from(chat);
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        inner.chats.insert(cached.id, cached.clone());
        cached
    }

    /// Inserts or replaces a user in the cache. Returns the replaced user.
    pub fn upsert_user(&self, user: User) -> Option<CachedUser> {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        inner.users.insert(user.id, CachedUser::from(user))
    }

    /// Inserts or replaces a supergroup in the cache.
    ///
    /// TDLib guarantees `updateSupergroup` arrives before the supergroup ID
    /// appears in any response, so reads after the initial sync are race-free.
    pub fn upsert_supergroup(&self, supergroup: Supergroup) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        inner
            .supergroups
            .insert(supergroup.id, CachedSupergroup::from(supergroup));
    }

    /// Looks up a supergroup by ID. Returns a clone.
    pub fn get_supergroup(&self, supergroup_id: i64) -> Option<CachedSupergroup> {
        let inner = self.inner.read().expect("cache read lock poisoned");
        inner.supergroups.get(&supergroup_id).cloned()
    }

    /// Finds the chat_id of the cached chat backed by this supergroup, if any.
    ///
    /// Used to refresh chat metadata in the UI when a supergroup property
    /// (e.g. `is_forum`) toggles via `UpdateSupergroup`.
    pub fn find_chat_id_by_supergroup_id(&self, supergroup_id: i64) -> Option<i64> {
        let inner = self.inner.read().expect("cache read lock poisoned");
        inner.chats.iter().find_map(|(id, chat)| {
            if let tdlib_rs::enums::ChatType::Supergroup(sg) = &chat.r#type {
                if sg.supergroup_id == supergroup_id {
                    return Some(*id);
                }
            }
            None
        })
    }

    /// Updates the last message and positions for a cached chat.
    ///
    /// If the chat is not in the cache, this is a no-op.
    pub fn update_chat_last_message(
        &self,
        chat_id: i64,
        last_message: Option<tdlib_rs::types::Message>,
        positions: Vec<ChatPosition>,
    ) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(chat) = inner.chats.get_mut(&chat_id) {
            chat.last_message = last_message.as_ref().map(CachedLastMessage::from);
            chat.positions = positions;
        }
    }

    /// Updates the position for a cached chat in a specific chat list.
    ///
    /// Replaces the existing position for the same list, or appends if new.
    /// A position with `order == 0` means the chat should be removed from
    /// that list (per TDLib docs), so we remove it.
    pub fn update_chat_position(&self, chat_id: i64, position: ChatPosition) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(chat) = inner.chats.get_mut(&chat_id) {
            if position.order == 0 {
                chat.positions.retain(|p| p.list != position.list);
            } else {
                if let Some(existing) = chat.positions.iter_mut().find(|p| p.list == position.list)
                {
                    *existing = position;
                } else {
                    chat.positions.push(position);
                }
            }
        }
    }

    /// Updates the title of a cached chat.
    pub fn update_chat_title(&self, chat_id: i64, title: String) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(chat) = inner.chats.get_mut(&chat_id) {
            chat.title = title;
        }
    }

    /// Updates read inbox state for a cached chat.
    pub fn update_chat_read_inbox(&self, chat_id: i64, unread_count: i32) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(chat) = inner.chats.get_mut(&chat_id) {
            chat.unread_count = unread_count;
        }
    }

    /// Updates read outbox state for a cached chat.
    pub fn update_chat_read_outbox(&self, chat_id: i64, last_read_outbox_message_id: i64) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(chat) = inner.chats.get_mut(&chat_id) {
            chat.last_read_outbox_message_id = last_read_outbox_message_id;
        }
    }

    /// Updates unread reaction count for a cached chat.
    pub fn update_chat_unread_reaction_count(&self, chat_id: i64, unread_reaction_count: i32) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(chat) = inner.chats.get_mut(&chat_id) {
            chat.unread_reaction_count = unread_reaction_count;
        }
    }

    /// Updates the action bar of a cached chat.
    pub fn update_chat_action_bar(
        &self,
        chat_id: i64,
        action_bar: Option<tdlib_rs::enums::ChatActionBar>,
    ) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(chat) = inner.chats.get_mut(&chat_id) {
            chat.has_report_add_block_bar =
                cached_chat::is_report_add_block_bar(action_bar.as_ref());
        }
    }

    /// Looks up a chat by ID. Returns a clone.
    pub fn get_chat(&self, chat_id: i64) -> Option<CachedChat> {
        let inner = self.inner.read().expect("cache read lock poisoned");
        inner.chats.get(&chat_id).cloned()
    }

    /// Looks up a user by ID. Returns a clone.
    pub fn get_user(&self, user_id: i64) -> Option<CachedUser> {
        let inner = self.inner.read().expect("cache read lock poisoned");
        inner.users.get(&user_id).cloned()
    }

    /// Display name of a cached user.
    pub fn user_name(&self, user_id: i64) -> Option<String> {
        let inner = self.inner.read().expect("cache read lock poisoned");
        inner.users.get(&user_id).map(CachedUser::display_name)
    }

    /// Updates user online status.
    pub fn update_user_status(&self, user_id: i64, status: tdlib_rs::enums::UserStatus) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(user) = inner.users.get_mut(&user_id) {
            user.status = status;
        }
    }

    /// Seeds the topic read state for a forum chat from a full `getForumTopics`
    /// snapshot, replacing any previously held state for that chat.
    pub fn seed_forum_topics(&self, chat_id: i64, topics: &[ForumTopic]) {
        let snapshot = topics
            .iter()
            .map(|t| {
                let last_read = t.last_read_inbox_message_id;
                // The snapshot's `unread_count` is authoritative; the stored ids
                // only need to reproduce its read/unread verdict while staying
                // updatable by later pushes. `last_read + 1` covers an unread
                // topic whose last_message is missing or lagging.
                let max_incoming = if t.unread_count > 0 {
                    t.last_message
                        .as_ref()
                        .map(|m| m.id)
                        .unwrap_or(0)
                        .max(last_read + 1)
                } else {
                    last_read
                };
                (
                    t.info.forum_topic_id,
                    TopicReadState {
                        max_incoming_message_id: max_incoming,
                        last_read_inbox_message_id: last_read,
                    },
                )
            })
            .collect();

        let mut inner = self.inner.write().expect("cache write lock poisoned");
        inner.forum_topics.insert(chat_id, snapshot);
    }

    /// Applies a topic read-position change (from `updateForumTopic` or a local
    /// `viewMessages`). Read positions are monotonic, so the highest one wins —
    /// this also keeps an optimistic local read from being undone by a slightly
    /// older server push. No-op for unseeded chats.
    pub fn apply_forum_topic_read(
        &self,
        chat_id: i64,
        topic_id: i32,
        last_read_inbox_message_id: i64,
    ) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(topics) = inner.forum_topics.get_mut(&chat_id) {
            let entry = topics.entry(topic_id).or_insert(TopicReadState {
                max_incoming_message_id: 0,
                last_read_inbox_message_id: 0,
            });
            entry.last_read_inbox_message_id = entry
                .last_read_inbox_message_id
                .max(last_read_inbox_message_id);
        }
    }

    /// Records a new incoming message in a forum topic, raising its unread
    /// watermark. A topic unknown to the snapshot (just created) starts unread.
    /// No-op for unseeded chats.
    pub fn note_incoming_topic_message(&self, chat_id: i64, topic_id: i32, message_id: i64) {
        let mut inner = self.inner.write().expect("cache write lock poisoned");
        if let Some(topics) = inner.forum_topics.get_mut(&chat_id) {
            let entry = topics.entry(topic_id).or_insert(TopicReadState {
                max_incoming_message_id: 0,
                last_read_inbox_message_id: 0,
            });
            entry.max_incoming_message_id = entry.max_incoming_message_id.max(message_id);
        }
    }

    /// Returns the number of topics with unread messages for a forum chat, or
    /// `None` when the chat was never seeded (badge unknown).
    pub fn unread_forum_topic_count(&self, chat_id: i64) -> Option<u32> {
        let inner = self.inner.read().expect("cache read lock poisoned");
        inner
            .forum_topics
            .get(&chat_id)
            .map(|topics| topics.values().filter(|t| t.is_unread()).count() as u32)
    }

    /// Returns the number of cached chats (for diagnostics).
    #[cfg(test)]
    pub fn chat_count(&self) -> usize {
        let inner = self.inner.read().expect("cache read lock poisoned");
        inner.chats.len()
    }
}

#[cfg(test)]
pub(crate) mod tests;
