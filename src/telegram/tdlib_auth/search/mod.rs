use tdlib_rs::enums::{
    ChatList, ChatType as TdChatType, InternalLinkType, MessageSender, MessageTopic,
    SearchMessagesFilter,
};
use tdlib_rs::types::{Chat, FoundChatMessages, Message, Usernames};

use crate::domain::chat::ChatSummary;
use crate::domain::global_search_state::{
    ChatScope, FoundChat, FoundMessage, FoundMessagesPage, SearchedChat, CHATS_LIMIT,
    MESSAGES_PAGE_SIZE,
};
use crate::domain::message::MessageLocation;
use crate::telegram::tdlib_cache::CachedChat;
use crate::telegram::tdlib_client::TdLibError;
use crate::telegram::tdlib_mappers;
use crate::usecases::global_search::GlobalSearchError;
use crate::usecases::locate_message::LocateMessageError;
use crate::usecases::pinned_messages::PinnedMessagesError;

use super::chat_list::{build_summaries_from_ids, resolve_user, ChatDataResolver};
use super::error_mapping::is_unknown_username;
use super::TdLibAuthBackend;

impl TdLibAuthBackend {
    /// Finds the chats of `scope` matching `query`: `searchChats`,
    /// `searchChatsOnServer`, `searchContacts` or `searchPublicChats`.
    pub fn search_chats(
        &self,
        query: &str,
        scope: ChatScope,
    ) -> Result<Vec<FoundChat>, GlobalSearchError> {
        let limit = i32::try_from(CHATS_LIMIT).unwrap_or(i32::MAX);
        let chat_ids = match scope {
            ChatScope::Known => self.client.search_chats(query, limit),
            ChatScope::Server => self.client.search_chats_on_server(query, limit),
            ChatScope::Public => self.client.search_public_chats(query),
            ChatScope::Contacts => self
                .client
                .search_contacts(query, limit)
                .map(|user_ids| self.private_chat_ids(user_ids)),
        }
        .map_err(|error| unavailable(&error))?;

        Ok(chat_ids
            .into_iter()
            .filter_map(|chat_id| found_chat(&*self.client, chat_id))
            .collect())
    }

    /// Finds known chats by title and username via `searchChats` and
    /// contacts by name via `searchContacts`, both offline, and summarizes
    /// them as the main chat list would.
    pub fn find_chat_summaries(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ChatSummary>, GlobalSearchError> {
        let td_limit = i32::try_from(limit).unwrap_or(i32::MAX);
        // `searchChats` knows only the chats TDLib has loaded in this run,
        // and a fresh process has loaded none.
        for list in [ChatList::Main, ChatList::Archive] {
            if let Err(error) = self.client.get_chats(list, td_limit) {
                tracing::debug!(error = %error, "a chat list did not load before the chat search");
            }
        }
        let chat_ids = self
            .client
            .search_chats(query, td_limit)
            .map_err(|error| unavailable(&error))?;
        let contact_chat_ids = self
            .client
            .search_contacts(query, td_limit)
            .map(|user_ids| self.private_chat_ids(user_ids))
            .map_err(|error| unavailable(&error))?;

        Ok(build_summaries_from_ids(
            &*self.client,
            &ChatList::Main,
            merged_chat_ids(chat_ids, contact_chat_ids, limit),
            false,
        ))
    }

    /// Describes the chat with this ID; `None` when TDLib does not know it.
    pub fn found_chat(&self, chat_id: i64) -> Option<FoundChat> {
        found_chat(&*self.client, chat_id)
    }

    /// The username of a message sender; `None` when there is none or TDLib
    /// does not know the sender.
    pub fn sender_username(&self, sender: crate::domain::message::MessageSender) -> Option<String> {
        use crate::domain::message::MessageSender as Sender;

        match sender {
            Sender::User(user_id) => resolve_user(&*self.client, self.client.cache(), user_id)?
                .usernames
                .and_then(first_active_username),
            Sender::Chat(chat_id) => self.found_chat(chat_id)?.username,
        }
    }

    /// Reads the username out of a link to a public chat via
    /// `getInternalLinkType`, which needs no server.
    pub fn public_chat_username(&self, link: &str) -> Option<String> {
        public_chat_username(self.client.get_internal_link_type(link))
    }

    /// Finds the chat that holds exactly `username` via `searchPublicChat`;
    /// `Ok(None)` when nobody holds it.
    pub fn look_up_username(&self, username: &str) -> Result<Option<FoundChat>, GlobalSearchError> {
        looked_up_chat(&*self.client, self.client.search_public_chat(username))
    }

    /// Finds a page of messages matching `query` via `searchMessages`.
    pub fn search_messages(
        &self,
        query: &str,
        offset: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        let limit = i32::try_from(MESSAGES_PAGE_SIZE).unwrap_or(i32::MAX);
        let found = self
            .client
            .search_messages(query, offset, limit)
            .map_err(|error| unavailable(&error))?;

        Ok(FoundMessagesPage {
            messages: found
                .messages
                .iter()
                .filter_map(|message| found_message(&*self.client, message))
                .collect(),
            next_offset: Some(found.next_offset).filter(|offset| !offset.is_empty()),
        })
    }

    /// Finds a page of messages of `chat` matching `query` via
    /// `searchChatMessages`. The offset of a page is the
    /// `next_from_message_id` of the page before.
    pub fn search_chat_messages(
        &self,
        chat: SearchedChat,
        query: &str,
        offset: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        let limit = i32::try_from(MESSAGES_PAGE_SIZE).unwrap_or(i32::MAX);
        let from_message_id = offset.parse().unwrap_or(0);
        let found = self
            .client
            .search_chat_messages(
                chat.chat_id,
                chat.topic_id,
                query,
                None,
                from_message_id,
                limit,
            )
            .map_err(|error| unavailable(&error))?;

        Ok(chat_messages_page(&*self.client, &found))
    }

    /// Counts the pinned messages of `chat` via `getChatMessageCount` with
    /// `searchMessagesFilterPinned`.
    pub fn pinned_message_count(&self, chat: SearchedChat) -> Result<u32, PinnedMessagesError> {
        let count = self
            .client
            .get_chat_message_count(chat.chat_id, chat.topic_id, SearchMessagesFilter::Pinned)
            .map_err(|error| pinned_unavailable(&error))?;

        u32::try_from(count).map_err(|_| {
            tracing::warn!(count, "TDLib does not know the number of pinned messages");
            PinnedMessagesError::Unavailable
        })
    }

    /// Returns a page of the pinned messages of `chat` via
    /// `searchChatMessages` with an empty query and
    /// `searchMessagesFilterPinned`; pages as in
    /// [`Self::search_chat_messages`].
    pub fn pinned_messages(
        &self,
        chat: SearchedChat,
        offset: &str,
    ) -> Result<FoundMessagesPage, PinnedMessagesError> {
        let limit = i32::try_from(MESSAGES_PAGE_SIZE).unwrap_or(i32::MAX);
        let from_message_id = offset.parse().unwrap_or(0);
        let found = self
            .client
            .search_chat_messages(
                chat.chat_id,
                chat.topic_id,
                "",
                Some(SearchMessagesFilter::Pinned),
                from_message_id,
                limit,
            )
            .map_err(|error| pinned_unavailable(&error))?;

        Ok(chat_messages_page(&*self.client, &found))
    }

    /// Looks up the message at `location` via `getMessage`, which asks the
    /// server when TDLib does not hold the message.
    pub fn locate_message(
        &self,
        location: MessageLocation,
    ) -> Result<FoundMessage, LocateMessageError> {
        let message = self
            .client
            .get_message(location.chat_id, location.message_id);
        located_message(&*self.client, message)
    }

    /// A contact is a user, and a user is opened as a private chat; a
    /// contact whose chat TDLib cannot make is skipped.
    fn private_chat_ids(&self, user_ids: Vec<i64>) -> Vec<i64> {
        user_ids
            .into_iter()
            .filter_map(|user_id| match self.client.create_private_chat_offline(user_id) {
                Ok(chat) => Some(chat.id),
                Err(error) => {
                    tracing::debug!(user_id, error = %error, "no private chat for a found contact");
                    None
                }
            })
            .collect()
    }
}

/// The found chats, then the chats of the found contacts that are not among
/// them.
fn merged_chat_ids(chat_ids: Vec<i64>, contact_chat_ids: Vec<i64>, limit: usize) -> Vec<i64> {
    let mut merged = chat_ids;
    for chat_id in contact_chat_ids {
        if !merged.contains(&chat_id) {
            merged.push(chat_id);
        }
    }
    merged.truncate(limit);
    merged
}

/// `next_from_message_id` is 0 on the last page.
fn chat_messages_page(
    resolver: &dyn ChatDataResolver,
    found: &FoundChatMessages,
) -> FoundMessagesPage {
    FoundMessagesPage {
        messages: found
            .messages
            .iter()
            .filter_map(|message| found_message(resolver, message))
            .collect(),
        next_offset: Some(found.next_from_message_id)
            .filter(|&id| id != 0)
            .map(|id| id.to_string()),
    }
}

/// Only `internalLinkTypePublicChat` names a username. `getInternalLinkType`
/// fails for text that is no internal link.
fn public_chat_username(link_type: Result<InternalLinkType, TdLibError>) -> Option<String> {
    match link_type {
        Ok(InternalLinkType::PublicChat(link)) => Some(link.chat_username),
        _ => None,
    }
}

/// Turns the outcome of `searchPublicChat` into the found chat. TDLib may
/// have learnt of the chat with this very answer, so it goes to the cache
/// first.
fn looked_up_chat(
    resolver: &dyn ChatDataResolver,
    found: Result<Chat, TdLibError>,
) -> Result<Option<FoundChat>, GlobalSearchError> {
    let chat = match found {
        Ok(chat) => chat,
        Err(error) if is_unknown_username(&error) => return Ok(None),
        Err(error) => return Err(unavailable(&error)),
    };
    let chat_id = chat.id;
    resolver.cache().upsert_chat(chat);
    found_chat(resolver, chat_id)
        .map(Some)
        .ok_or(GlobalSearchError::Unavailable)
}

fn pinned_unavailable(error: &TdLibError) -> PinnedMessagesError {
    tracing::warn!(error = %error, "pinned messages request failed");
    PinnedMessagesError::Unavailable
}

fn unavailable(error: &TdLibError) -> GlobalSearchError {
    tracing::warn!(error = %error, "search request failed");
    GlobalSearchError::Unavailable
}

/// Describes a found chat; `None` when TDLib does not know the chat.
fn found_chat(resolver: &dyn ChatDataResolver, chat_id: i64) -> Option<FoundChat> {
    let chat = resolve_chat(resolver, chat_id)?;
    let cache = resolver.cache();
    let (usernames, is_forum) = match &chat.r#type {
        TdChatType::Supergroup(supergroup) => cache
            .get_supergroup(supergroup.supergroup_id)
            .map_or((None, false), |sg| (sg.usernames, sg.is_forum)),
        other => (
            tdlib_mappers::get_private_chat_user_id(other)
                .and_then(|user_id| resolve_user(resolver, cache, user_id))
                .and_then(|user| user.usernames),
            false,
        ),
    };

    Some(FoundChat {
        chat_id,
        title: tdlib_mappers::chat_display_title(&chat.title),
        username: usernames.and_then(first_active_username),
        chat_type: tdlib_mappers::map_chat_type(&chat.r#type),
        is_forum,
    })
}

fn first_active_username(usernames: Usernames) -> Option<String> {
    usernames.active_usernames.into_iter().next()
}

/// Describes a found message; `None` when TDLib does not know its chat.
fn found_message(resolver: &dyn ChatDataResolver, message: &Message) -> Option<FoundMessage> {
    let chat = found_chat(resolver, message.chat_id)?;
    let topic_id = match &message.topic_id {
        Some(MessageTopic::Forum(topic)) if chat.is_forum => Some(topic.forum_topic_id),
        _ => None,
    };

    Some(FoundMessage {
        message_id: message.id,
        topic_id,
        sender_name: sender_name(resolver, message),
        timestamp_ms: i64::from(message.date) * 1000,
        preview: tdlib_mappers::extract_message_preview(&message.content).unwrap_or_default(),
        chat,
    })
}

/// `getMessage` answers 404 for a message that does not exist. Any other
/// failure, and a chat TDLib does not know, means the user cannot see the
/// message: a private channel they are not in, say.
fn located_message(
    resolver: &dyn ChatDataResolver,
    message: Result<Message, TdLibError>,
) -> Result<FoundMessage, LocateMessageError> {
    let message = message.map_err(|error| match error {
        TdLibError::Request { code: 404, .. } => LocateMessageError::NotFound,
        error => {
            tracing::debug!(error = %error, "jump target cannot be read");
            LocateMessageError::Unavailable
        }
    })?;
    found_message(resolver, &message).ok_or(LocateMessageError::Unavailable)
}

fn sender_name(resolver: &dyn ChatDataResolver, message: &Message) -> String {
    if message.is_outgoing {
        return "You".to_owned();
    }
    match &message.sender_id {
        MessageSender::User(sender) => resolve_user(resolver, resolver.cache(), sender.user_id)
            .map_or_else(
                || "Unknown".to_owned(),
                |user| tdlib_mappers::format_user_name(&user),
            ),
        MessageSender::Chat(sender) => resolve_chat(resolver, sender.chat_id).map_or_else(
            || "Channel".to_owned(),
            |chat| tdlib_mappers::chat_display_title(&chat.title),
        ),
    }
}

/// Reads a chat from the cache, falling back to TDLib's own storage.
pub(super) fn resolve_chat(resolver: &dyn ChatDataResolver, chat_id: i64) -> Option<CachedChat> {
    let cache = resolver.cache();
    cache.get_chat(chat_id).or_else(|| {
        let chat = resolver
            .get_chat(chat_id)
            .inspect_err(
                |error| tracing::debug!(chat_id, error = %error, "chat missing from cache and TDLib"),
            )
            .ok()?;
        cache.upsert_chat(chat.clone());
        Some(chat.into())
    })
}

#[cfg(test)]
mod tests;
