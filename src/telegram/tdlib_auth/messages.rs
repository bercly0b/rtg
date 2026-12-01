use crate::domain::message::Message;
use crate::usecases::load_messages::{HistoryPart, MessagesSourceError};

use super::error_mapping::map_messages_error;
use super::message_resolution::enrich_same_chat_reply_info;
use super::TdLibAuthBackend;
use crate::telegram::tdlib_mappers;

impl TdLibAuthBackend {
    /// Lists messages from TDLib's local cache only.
    ///
    /// Does **not** call `openChat`/`closeChat` or trigger any network requests.
    /// Returns whatever messages TDLib has cached locally for this chat.
    /// Used for instant chat display before a full background refresh.
    ///
    /// Returns messages in chronological order (oldest first).
    pub fn list_cached_messages(
        &self,
        chat_id: i64,
        limit: usize,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        let limit_i32 = i32::try_from(limit).unwrap_or(i32::MAX);

        let td_messages = self
            .client
            .get_cached_chat_history(chat_id, 0, 0, limit_i32)
            .map_err(map_messages_error)?;

        tracing::debug!(
            chat_id,
            count = td_messages.len(),
            "fetched cached messages from TDLib"
        );

        let cache = self.client.cache();
        let resolve_user = |user_id: i64| {
            cache
                .get_user(user_id)
                .map(|u| tdlib_mappers::format_user_name(&u))
        };

        let mut messages: Vec<Message> = td_messages
            .iter()
            .map(|msg| {
                let sender_name = self.resolve_message_sender_name(msg);
                let reply_to = self.resolve_reply_info(msg);
                let forward_info = self.resolve_forward_info(msg);
                tdlib_mappers::map_tdlib_message_to_domain(
                    msg,
                    sender_name,
                    reply_to,
                    forward_info,
                    resolve_user,
                )
            })
            .collect();

        enrich_same_chat_reply_info(&td_messages, &mut messages, |chat_id, message_id| {
            self.resolve_external_reply_target(chat_id, message_id)
        });

        // TDLib returns newest-first; UI expects chronological (oldest-first)
        messages.reverse();

        Ok(messages)
    }

    /// Lists one part of the history of a chat or, when `topic_id` is
    /// `Some`, of a specific forum topic inside the chat.
    ///
    /// Returns messages in chronological order (oldest first).
    ///
    /// **Note:** The caller is responsible for the TDLib `openChat`/`closeChat`
    /// lifecycle. This method only fetches messages via `getChatHistory` /
    /// `getForumTopicHistory` calls: paginated for the latest and older
    /// messages, a single call with a negative `offset` for the parts that
    /// reach above a message.
    pub fn list_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        limit: usize,
        part: HistoryPart,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        use crate::telegram::message_pagination::{around_window, newer_window};

        let td_messages = match part {
            HistoryPart::Latest => self.fetch_history_paginated(chat_id, topic_id, limit, 0)?,
            HistoryPart::OlderThan(from_message_id) => {
                self.fetch_history_paginated(chat_id, topic_id, limit, from_message_id)?
            }
            HistoryPart::NewerThan(from_message_id) => {
                let (offset, limit) = newer_window(limit);
                let mut page =
                    self.fetch_history_page(chat_id, topic_id, from_message_id, offset, limit)?;
                page.retain(|message| message.id > from_message_id);
                page
            }
            HistoryPart::Around(message_id) => {
                let (offset, limit) = around_window(limit);
                self.fetch_history_page(chat_id, topic_id, message_id, offset, limit)?
            }
        };

        Ok(self.map_history_to_domain(&td_messages))
    }

    /// Informs TDLib that the user has opened a chat.
    pub fn open_chat(&self, chat_id: i64) -> Result<(), MessagesSourceError> {
        self.client.open_chat(chat_id).map_err(map_messages_error)
    }

    /// Informs TDLib that the user has closed a chat.
    pub fn close_chat(&self, chat_id: i64) -> Result<(), MessagesSourceError> {
        self.client.close_chat(chat_id).map_err(map_messages_error)
    }

    /// Triggers an asynchronous file download.
    pub fn download_file(&self, file_id: i32) -> Result<(), MessagesSourceError> {
        self.client
            .download_file(file_id)
            .map_err(map_messages_error)
    }

    /// Marks the given messages as viewed/read in a chat.
    ///
    /// When `topic_id` is `Some`, TDLib is told the messages were viewed
    /// from a forum topic history rather than the plain chat history.
    pub fn view_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        message_ids: Vec<i64>,
    ) -> Result<(), MessagesSourceError> {
        self.client
            .view_messages(chat_id, topic_id, message_ids)
            .map_err(map_messages_error)
    }

    pub fn delete_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
        revoke: bool,
    ) -> Result<(), MessagesSourceError> {
        self.client
            .delete_messages(chat_id, message_ids, revoke)
            .map_err(map_messages_error)
    }

    /// Fetches up to `limit` messages using paginated `getChatHistory` or
    /// `getForumTopicHistory` calls (depending on `topic_id`), newest first.
    fn fetch_history_paginated(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        limit: usize,
        from_message_id: i64,
    ) -> Result<Vec<tdlib_rs::types::Message>, MessagesSourceError> {
        use crate::telegram::message_pagination::{fetch_paginated, PageResult};

        let td_messages = fetch_paginated(
            limit,
            from_message_id,
            |from_message_id, page_limit| {
                let messages =
                    self.fetch_history_page(chat_id, topic_id, from_message_id, 0, page_limit)?;
                Ok(PageResult { messages })
            },
            |msg| msg.id,
        )?;

        tracing::debug!(
            chat_id,
            total = td_messages.len(),
            "message pagination complete"
        );

        Ok(td_messages)
    }

    /// One `getChatHistory` or `getForumTopicHistory` call (depending on
    /// `topic_id`); messages come newest first.
    fn fetch_history_page(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
        offset: i32,
        limit: i32,
    ) -> Result<Vec<tdlib_rs::types::Message>, MessagesSourceError> {
        let batch = match topic_id {
            Some(tid) => self
                .client
                .get_forum_topic_history(chat_id, tid, from_message_id, offset, limit)
                .map_err(map_messages_error)?,
            None => self
                .client
                .get_chat_history(chat_id, from_message_id, offset, limit)
                .map_err(map_messages_error)?,
        };

        tracing::debug!(
            chat_id,
            topic_id = ?topic_id,
            offset,
            batch_len = batch.len(),
            "message history page fetched"
        );

        Ok(batch)
    }

    /// Maps messages that TDLib returned newest first to domain messages in
    /// chronological order (oldest first), as the UI expects.
    fn map_history_to_domain(&self, td_messages: &[tdlib_rs::types::Message]) -> Vec<Message> {
        let cache = self.client.cache();
        let resolve_user = |user_id: i64| {
            cache
                .get_user(user_id)
                .map(|u| tdlib_mappers::format_user_name(&u))
        };

        let mut messages: Vec<Message> = td_messages
            .iter()
            .map(|msg| {
                let sender_name = self.resolve_message_sender_name(msg);
                let reply_to = self.resolve_reply_info(msg);
                let forward_info = self.resolve_forward_info(msg);
                tdlib_mappers::map_tdlib_message_to_domain(
                    msg,
                    sender_name,
                    reply_to,
                    forward_info,
                    resolve_user,
                )
            })
            .collect();

        enrich_same_chat_reply_info(td_messages, &mut messages, |chat_id, message_id| {
            self.resolve_external_reply_target(chat_id, message_id)
        });

        messages.reverse();

        messages
    }
}
