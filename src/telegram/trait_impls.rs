use crate::{
    domain::{
        attachment::{MediaMetadata, OutgoingAttachment},
        global_search_state::{FoundMessagesPage, SearchedChat},
        message::Message,
    },
    infra::error::AppError,
    usecases::{
        chat_lifecycle::{
            ChatLifecycle, ChatLifecycleError, ChatListMover, ChatReadMarker, FileDownloader,
            MessageDeleter,
        },
        chat_subtitle::{ChatInfoQuery, ChatSubtitleError, ChatSubtitleQuery, ChatSubtitleSource},
        edit_message::{EditMessageSourceError, MessageEditor},
        global_search::{GlobalSearchError, GlobalSearchSource},
        list_chats::{ListChatsSource, ListChatsSourceError},
        list_forum_topics::{ForumTopicsSource, ListForumTopicsSourceError},
        load_messages::{CachedMessagesSource, HistoryPart, MessagesSource, MessagesSourceError},
        locate_message::{LocateMessageError, MessageLocator},
        logout::LogoutSession,
        message_info::{MessageInfoError, MessageInfoQuery, MessageInfoSource},
        message_reactions::{
            AddReactionQuery, AvailableReactionsQuery, ReactionError, ReactionSource,
        },
        pinned_messages::{PinnedMessagesError, PinnedMessagesSource},
        resolve_mention::{MentionSource, MentionSourceError},
        send_attachment::{AttachmentSender, SendAttachmentError},
        send_message::{MessageSender, SendMessageSourceError},
        send_voice::VoiceNoteSender,
    },
};

use super::TelegramAdapter;

impl ListChatsSource for TelegramAdapter {
    fn list_chats(
        &self,
        list: crate::domain::chat_folder::ChatListKind,
        limit: usize,
        force: bool,
    ) -> Result<(Vec<crate::domain::chat::ChatSummary>, bool), ListChatsSourceError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.list_chat_summaries(list, limit, force),
            None => Err(ListChatsSourceError::Unavailable),
        }
    }
}

impl ForumTopicsSource for TelegramAdapter {
    fn list_forum_topics(
        &self,
        chat_id: i64,
        limit: usize,
    ) -> Result<Vec<crate::domain::forum_topic::ForumTopicSummary>, ListForumTopicsSourceError>
    {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.list_forum_topic_summaries(chat_id, limit),
            None => Err(ListForumTopicsSourceError::Unavailable),
        }
    }
}

impl MentionSource for TelegramAdapter {
    fn resolve_mention(
        &self,
        username: &str,
    ) -> Result<Option<crate::domain::chat::ChatSummary>, MentionSourceError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.resolve_mention(username),
            None => Err(MentionSourceError::Unavailable),
        }
    }
}

impl GlobalSearchSource for TelegramAdapter {
    fn search_chats(
        &self,
        query: &str,
        scope: crate::domain::global_search_state::ChatScope,
    ) -> Result<Vec<crate::domain::global_search_state::FoundChat>, GlobalSearchError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.search_chats(query, scope),
            None => Err(GlobalSearchError::Unavailable),
        }
    }

    fn search_messages(
        &self,
        query: &str,
        offset: &str,
    ) -> Result<crate::domain::global_search_state::FoundMessagesPage, GlobalSearchError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.search_messages(query, offset),
            None => Err(GlobalSearchError::Unavailable),
        }
    }

    fn search_chat_messages(
        &self,
        chat: crate::domain::global_search_state::SearchedChat,
        query: &str,
        offset: &str,
    ) -> Result<crate::domain::global_search_state::FoundMessagesPage, GlobalSearchError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.search_chat_messages(chat, query, offset),
            None => Err(GlobalSearchError::Unavailable),
        }
    }
}

impl PinnedMessagesSource for TelegramAdapter {
    fn pinned_message_count(&self, chat: SearchedChat) -> Result<u32, PinnedMessagesError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.pinned_message_count(chat),
            None => Err(PinnedMessagesError::Unavailable),
        }
    }

    fn pinned_messages(
        &self,
        chat: SearchedChat,
        offset: &str,
    ) -> Result<FoundMessagesPage, PinnedMessagesError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.pinned_messages(chat, offset),
            None => Err(PinnedMessagesError::Unavailable),
        }
    }
}

impl MessageLocator for TelegramAdapter {
    fn locate_message(
        &self,
        location: crate::domain::message::MessageLocation,
    ) -> Result<crate::domain::global_search_state::FoundMessage, LocateMessageError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.locate_message(location),
            None => Err(LocateMessageError::Unavailable),
        }
    }
}

impl MessagesSource for TelegramAdapter {
    fn list_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        limit: usize,
        part: HistoryPart,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.list_messages(chat_id, topic_id, limit, part),
            None => Err(MessagesSourceError::Unavailable),
        }
    }
}

impl CachedMessagesSource for TelegramAdapter {
    fn list_cached_messages(
        &self,
        chat_id: i64,
        limit: usize,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.list_cached_messages(chat_id, limit),
            None => Ok(Vec::new()),
        }
    }
}

impl MessageSender for TelegramAdapter {
    fn send_message(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: &str,
        reply_to_message_id: Option<i64>,
    ) -> Result<(), SendMessageSourceError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.send_message(chat_id, topic_id, text, reply_to_message_id),
            None => Err(SendMessageSourceError::Unavailable),
        }
    }
}

impl MessageEditor for TelegramAdapter {
    fn edit_message(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
    ) -> Result<(), EditMessageSourceError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.edit_message(chat_id, message_id, text),
            None => Err(EditMessageSourceError::Unauthorized),
        }
    }
}

impl VoiceNoteSender for TelegramAdapter {
    fn send_voice_note(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        file_path: &str,
        duration: i32,
        waveform: &str,
    ) -> Result<(), SendMessageSourceError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => {
                backend.send_voice_note(chat_id, topic_id, file_path, duration, waveform)
            }
            None => Err(SendMessageSourceError::Unauthorized),
        }
    }
}

impl AttachmentSender for TelegramAdapter {
    fn send_attachment(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        attachment: &OutgoingAttachment,
        metadata: &MediaMetadata,
    ) -> Result<(), SendAttachmentError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.send_attachment(chat_id, topic_id, attachment, metadata),
            None => Err(SendAttachmentError::Source(
                SendMessageSourceError::Unauthorized,
            )),
        }
    }
}

impl ChatLifecycle for TelegramAdapter {
    fn open_chat(&self, chat_id: i64) -> Result<(), ChatLifecycleError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.open_chat(chat_id).map_err(|e| {
                tracing::debug!(chat_id, error = ?e, "open_chat mapped to lifecycle error");
                ChatLifecycleError::Unavailable
            }),
            None => Err(ChatLifecycleError::Unavailable),
        }
    }

    fn close_chat(&self, chat_id: i64) -> Result<(), ChatLifecycleError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.close_chat(chat_id).map_err(|e| {
                tracing::debug!(chat_id, error = ?e, "close_chat mapped to lifecycle error");
                ChatLifecycleError::Unavailable
            }),
            None => Err(ChatLifecycleError::Unavailable),
        }
    }
}

impl ChatListMover for TelegramAdapter {
    fn add_chat_to_list(
        &self,
        chat_id: i64,
        list: crate::domain::chat_folder::ChatListKind,
    ) -> Result<(), ChatLifecycleError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.add_chat_to_list(chat_id, list).map_err(|e| {
                tracing::debug!(chat_id, ?list, error = ?e, "add_chat_to_list mapped to lifecycle error");
                ChatLifecycleError::Unavailable
            }),
            None => Err(ChatLifecycleError::Unavailable),
        }
    }
}

impl FileDownloader for TelegramAdapter {
    fn download_file(&self, file_id: i32) -> Result<(), ChatLifecycleError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.download_file(file_id).map_err(|e| {
                tracing::debug!(file_id, error = ?e, "download_file mapped to lifecycle error");
                ChatLifecycleError::Unavailable
            }),
            None => Err(ChatLifecycleError::Unavailable),
        }
    }
}

impl ChatReadMarker for TelegramAdapter {
    fn mark_messages_read(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        message_ids: Vec<i64>,
    ) -> Result<(), ChatLifecycleError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend
                .view_messages(chat_id, topic_id, message_ids)
                .map_err(|e| {
                    tracing::debug!(chat_id, error = ?e, "view_messages mapped to lifecycle error");
                    ChatLifecycleError::Unavailable
                }),
            None => Err(ChatLifecycleError::Unavailable),
        }
    }
}

impl MessageDeleter for TelegramAdapter {
    fn delete_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
        revoke: bool,
    ) -> Result<(), ChatLifecycleError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.delete_messages(chat_id, message_ids, revoke).map_err(|e| {
                tracing::debug!(chat_id, error = ?e, "delete_messages mapped to lifecycle error");
                ChatLifecycleError::Unavailable
            }),
            None => Err(ChatLifecycleError::Unavailable),
        }
    }
}

impl ChatSubtitleSource for TelegramAdapter {
    fn resolve_chat_subtitle(
        &self,
        query: &ChatSubtitleQuery,
    ) -> Result<crate::domain::chat_subtitle::ChatSubtitle, ChatSubtitleError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => Ok(backend.resolve_subtitle(query.chat_id)),
            None => Err(ChatSubtitleError::Unavailable),
        }
    }

    fn resolve_chat_info(
        &self,
        query: &ChatInfoQuery,
    ) -> Result<crate::domain::chat_info_state::ChatInfo, ChatSubtitleError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.resolve_chat_info(query),
            None => Err(ChatSubtitleError::Unavailable),
        }
    }
}

impl MessageInfoSource for TelegramAdapter {
    fn resolve_message_info(
        &self,
        query: &MessageInfoQuery,
    ) -> Result<crate::domain::message_info_state::MessageInfo, MessageInfoError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => Ok(backend.resolve_message_info(query)),
            None => Err(MessageInfoError::Unavailable),
        }
    }
}

impl ReactionSource for TelegramAdapter {
    fn get_available_reactions(
        &self,
        query: &AvailableReactionsQuery,
    ) -> Result<Vec<crate::domain::reaction_picker_state::AvailableReaction>, ReactionError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.get_available_reactions(query),
            None => Err(ReactionError::Unavailable),
        }
    }

    fn add_reaction(&self, query: &AddReactionQuery) -> Result<(), ReactionError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.add_reaction(query),
            None => Err(ReactionError::Unavailable),
        }
    }

    fn remove_reaction(&self, query: &AddReactionQuery) -> Result<(), ReactionError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.remove_reaction(query),
            None => Err(ReactionError::Unavailable),
        }
    }
}

impl LogoutSession for TelegramAdapter {
    fn disconnect_and_reset(&mut self) -> Result<(), AppError> {
        if let Some(backend) = self.tdlib_backend.as_mut() {
            backend
                .disconnect_and_reset()
                .map_err(|error| AppError::TdlibClose {
                    details: error.to_string(),
                })?;
        }
        self.status_tracker.on_logout_reset();
        Ok(())
    }
}
