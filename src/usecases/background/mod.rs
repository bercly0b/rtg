//! Background task dispatcher for non-blocking API operations.
//!
//! Provides the [`TaskDispatcher`] trait and a thread-based implementation
//! that moves blocking Telegram API calls off the UI thread.

mod error_mapping;
mod file_ops;
mod lifecycle;
mod messaging;
mod search;
mod task_result;

use std::sync::{mpsc::Sender, Arc, Mutex, PoisonError};

use crate::domain::{
    attachment::OutgoingAttachment,
    chat_folder::ChatListKind,
    global_search_state::{ChatScope, SearchedChat},
    message::MessageLocation,
    message_input_state::OutgoingMessage,
};

pub use lifecycle::{CHAT_INFO_NOT_FOUND, MESSAGE_NOT_FOUND};
pub use messaging::ATTACHMENT_TOO_LARGE;
pub use task_result::{BackgroundError, BackgroundTaskResult};

use super::{
    chat_lifecycle::{
        ChatLifecycle, ChatListMover, ChatReadMarker, FileDownloader, MessageDeleter,
    },
    chat_subtitle::{ChatInfoQuery, ChatSubtitleQuery, ChatSubtitleSource},
    edit_message::MessageEditor,
    external_command::{self, FileListEvent, FileListHandle},
    global_search::GlobalSearchSource,
    list_chats::ListChatsSource,
    list_forum_topics::ForumTopicsSource,
    load_messages::{HistoryPart, MessagesSource},
    locate_message::MessageLocator,
    message_info::{MessageInfoQuery, MessageInfoSource},
    message_reactions::{AvailableReactionsQuery, ReactionSource},
    resolve_mention::MentionSource,
    self_update::{self, UpdateRtg},
    send_attachment::AttachmentSender,
    send_message::MessageSender,
    send_voice::VoiceNoteSender,
};

/// Contract for dispatching background work from the orchestrator.
///
/// Implementations must be non-blocking: they enqueue work and return immediately.
/// Results are delivered asynchronously via the background result channel.
///
/// Lifecycle operations (`dispatch_open_chat`, `dispatch_close_chat`,
/// `dispatch_mark_as_read`) are fire-and-forget: errors are logged
/// but do not produce `BackgroundTaskResult`.
pub trait TaskDispatcher {
    fn dispatch_chat_list(&self, list: ChatListKind, force: bool, limit: usize);
    /// Fetches the topic list for a forum supergroup chat in the background.
    fn dispatch_load_forum_topics(&self, chat_id: i64);
    /// Resolves unread-topic counts for forum chats whose chat-list badge is
    /// unknown (topic cache not seeded yet). Results arrive as
    /// `ForumUnreadCountsLoaded`.
    fn dispatch_forum_unread_counts(&self, chat_ids: Vec<i64>);
    /// Loads messages for a chat, or for a specific forum topic when
    /// `topic_id` is `Some`.
    fn dispatch_load_messages(&self, chat_id: i64, topic_id: Option<i32>);
    fn dispatch_load_older_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
    );
    /// Loads a page of messages newer than `from_message_id`. Results arrive
    /// as `NewerMessagesLoaded`.
    fn dispatch_load_newer_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
    );
    /// Loads `message_id` with its neighbours on both sides. Results arrive
    /// as `MessagesAroundLoaded`.
    fn dispatch_load_messages_around(&self, chat_id: i64, topic_id: Option<i32>, message_id: i64);
    /// Sends a text message; `MessageSent` echoes `message` back so that a
    /// failed send can be rolled back and retried.
    fn dispatch_send_message(&self, chat_id: i64, topic_id: Option<i32>, message: OutgoingMessage);
    fn dispatch_edit_message(&self, chat_id: i64, message_id: i64, text: String);

    /// Informs TDLib that the user has opened a chat (fire-and-forget).
    ///
    /// Runs on its own thread, so TDLib may get `openChat` after the
    /// `getChatHistory` of a `dispatch_load_messages` issued right after it.
    /// That is fine: history does not depend on the chat being open — only
    /// update delivery for supergroups/channels and `viewMessages` without
    /// `force_read` do — while chaining both calls on one thread would delay
    /// every history load by an `openChat` round trip.
    fn dispatch_open_chat(&self, chat_id: i64);

    /// Informs TDLib that the user has closed a chat (fire-and-forget).
    fn dispatch_close_chat(&self, chat_id: i64);

    /// Marks messages as read in a chat or forum topic (fire-and-forget).
    fn dispatch_mark_as_read(&self, chat_id: i64, topic_id: Option<i32>, message_ids: Vec<i64>);

    /// Marks a chat as read from the chat list (fire-and-forget).
    ///
    /// Performs openChat -> viewMessages(force_read) -> closeChat sequence
    /// to mark the chat as read without loading its messages.
    fn dispatch_mark_chat_as_read(&self, chat_id: i64, last_message_id: i64);

    /// Prefetches messages for a chat the user is hovering in the chat list.
    /// Results go into `MessageCache` only (not `OpenChatState`).
    /// `topic_id` scopes the prefetch to a forum topic when `Some`.
    fn dispatch_prefetch_messages(&self, chat_id: i64, topic_id: Option<i32>);

    /// Moves a chat into `list` (the archive or the main list). Only a
    /// failure is reported, as `AddChatToListFailed`; on success TDLib's
    /// position updates reload the chat list.
    fn dispatch_add_chat_to_list(&self, chat_id: i64, list: ChatListKind);

    /// Deletes a message from a chat (fire-and-forget).
    ///
    /// Tries `revoke=true` first (delete for everyone), falls back to
    /// `revoke=false` (delete for self only) if that fails.
    fn dispatch_delete_message(&self, chat_id: i64, message_id: i64);

    /// Resolves the chat subtitle (user status, member count, etc.) in the background.
    fn dispatch_chat_subtitle(&self, query: ChatSubtitleQuery);

    /// Sends a recorded voice note to a chat or forum topic.
    ///
    /// Extracts audio duration via ffprobe, generates a waveform stub,
    /// and calls the Telegram API. On failure `VoiceSendFailed` carries
    /// `pending_id` of the optimistic message to roll back.
    fn dispatch_send_voice(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        file_path: String,
        pending_id: i64,
    );

    /// Sends an attachment to a chat or forum topic; `AttachmentSent` echoes
    /// `attachment` back so that a failed send can be rolled back.
    fn dispatch_send_attachment(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        attachment: OutgoingAttachment,
    );

    /// Runs the file list command `list_cmd` over `dirs` for the file picker,
    /// killing the previous run if it is still going. Files arrive as
    /// `FilesListed` and the end as `FileListingFinished`, both carrying
    /// `listing_id`.
    fn dispatch_list_files(&self, listing_id: u64, list_cmd: String, dirs: Vec<String>);

    /// Kills the running file list command, if any (fire-and-forget).
    fn dispatch_stop_file_listing(&self);

    /// Triggers a file download in TDLib (fire-and-forget).
    ///
    /// Progress is delivered asynchronously via `updateFile` events.
    fn dispatch_download_file(&self, file_id: i32);

    /// Resolves full chat info (title, status, description) in the background.
    fn dispatch_chat_info(&self, query: ChatInfoQuery);

    /// Opens a file with the platform default opener in the background.
    ///
    /// Waits for the process to finish; if it exits with a non-zero code,
    /// sends `BackgroundTaskResult::OpenFileFailed` with the captured stderr.
    fn dispatch_open_file(&self, cmd_template: String, file_path: String);

    /// Copies a file to the OS downloads directory in the background.
    fn dispatch_save_file(&self, file_id: i32, local_path: String, file_name: Option<String>);

    /// Resolves message info (reactions, viewers, read/edit dates) in the background.
    fn dispatch_message_info(&self, query: MessageInfoQuery);

    /// Loads available reactions for a message in the background.
    fn dispatch_available_reactions(&self, query: AvailableReactionsQuery);

    /// Adds a reaction to a message (fire-and-forget).
    fn dispatch_add_reaction(&self, chat_id: i64, message_id: i64, emoji: String);

    /// Removes a reaction from a message (fire-and-forget).
    fn dispatch_remove_reaction(&self, chat_id: i64, message_id: i64, emoji: String);

    /// Looks up the chat behind the mention of `username` (no leading `@`);
    /// the outcome arrives as `MentionResolved`.
    fn dispatch_resolve_mention(&self, username: String);

    /// Looks up the message at `location` before a message jump to it; the
    /// outcome arrives as `MessageLocated`.
    fn dispatch_locate_message(&self, location: MessageLocation);

    /// Asks one scope of global search for the chats matching `query`; the
    /// answer arrives as `ChatsFound`.
    fn dispatch_search_chats(&self, query: String, scope: ChatScope);

    /// Asks for the page of messages matching `query` that starts at
    /// `offset` (empty for the first page): in `chat` for in-chat search,
    /// everywhere for global search. The answer arrives as `MessagesFound`.
    fn dispatch_search_messages(&self, chat: Option<SearchedChat>, query: String, offset: String);

    /// Runs `rtg update` in the background; how it ended arrives as
    /// `SelfUpdateFinished`.
    fn dispatch_self_update(&self);
}

/// Thread-based dispatcher that runs blocking API calls on background OS threads.
///
/// Each dispatched operation spawns a short-lived thread that calls the
/// synchronous source trait method (which internally does `rt.block_on()`),
/// then sends the result through the shared channel.
pub struct ThreadTaskDispatcher<C, M, MS, L, S>
where
    C: ListChatsSource
        + ForumTopicsSource
        + MentionSource
        + GlobalSearchSource
        + MessageLocator
        + Send
        + Sync
        + 'static,
    M: MessagesSource + Send + Sync + 'static,
    MS: MessageSender + MessageEditor + VoiceNoteSender + AttachmentSender + Send + Sync + 'static,
    L: ChatLifecycle
        + ChatReadMarker
        + ChatListMover
        + MessageDeleter
        + FileDownloader
        + Send
        + Sync
        + 'static,
    S: ChatSubtitleSource + MessageInfoSource + ReactionSource + Send + Sync + 'static,
{
    chats_source: Arc<C>,
    messages_source: Arc<M>,
    message_sender: Arc<MS>,
    lifecycle: Arc<L>,
    subtitle_source: Arc<S>,
    update_rtg: UpdateRtg,
    result_tx: Sender<BackgroundTaskResult>,
    /// The running file list command; replacing or clearing it kills the run.
    file_listing: Mutex<Option<FileListHandle>>,
}

impl<C, M, MS, L, S> ThreadTaskDispatcher<C, M, MS, L, S>
where
    C: ListChatsSource
        + ForumTopicsSource
        + MentionSource
        + GlobalSearchSource
        + MessageLocator
        + Send
        + Sync
        + 'static,
    M: MessagesSource + Send + Sync + 'static,
    MS: MessageSender + MessageEditor + VoiceNoteSender + AttachmentSender + Send + Sync + 'static,
    L: ChatLifecycle
        + ChatReadMarker
        + ChatListMover
        + MessageDeleter
        + FileDownloader
        + Send
        + Sync
        + 'static,
    S: ChatSubtitleSource + MessageInfoSource + ReactionSource + Send + Sync + 'static,
{
    pub fn new(
        chats_source: Arc<C>,
        messages_source: Arc<M>,
        message_sender: Arc<MS>,
        lifecycle: Arc<L>,
        subtitle_source: Arc<S>,
        update_rtg: UpdateRtg,
        result_tx: Sender<BackgroundTaskResult>,
    ) -> Self {
        Self {
            chats_source,
            messages_source,
            message_sender,
            lifecycle,
            subtitle_source,
            update_rtg,
            result_tx,
            file_listing: Mutex::new(None),
        }
    }
}

impl<C, M, MS, L, S> ThreadTaskDispatcher<C, M, MS, L, S>
where
    C: ListChatsSource
        + ForumTopicsSource
        + MentionSource
        + GlobalSearchSource
        + MessageLocator
        + Send
        + Sync
        + 'static,
    M: MessagesSource + Send + Sync + 'static,
    MS: MessageSender + MessageEditor + VoiceNoteSender + AttachmentSender + Send + Sync + 'static,
    L: ChatLifecycle
        + ChatReadMarker
        + ChatListMover
        + MessageDeleter
        + FileDownloader
        + Send
        + Sync
        + 'static,
    S: ChatSubtitleSource + MessageInfoSource + ReactionSource + Send + Sync + 'static,
{
    fn lock_file_listing(&self) -> std::sync::MutexGuard<'_, Option<FileListHandle>> {
        self.file_listing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl<C, M, MS, L, S> TaskDispatcher for ThreadTaskDispatcher<C, M, MS, L, S>
where
    C: ListChatsSource
        + ForumTopicsSource
        + MentionSource
        + GlobalSearchSource
        + MessageLocator
        + Send
        + Sync
        + 'static,
    M: MessagesSource + Send + Sync + 'static,
    MS: MessageSender + MessageEditor + VoiceNoteSender + AttachmentSender + Send + Sync + 'static,
    L: ChatLifecycle
        + ChatReadMarker
        + ChatListMover
        + MessageDeleter
        + FileDownloader
        + Send
        + Sync
        + 'static,
    S: ChatSubtitleSource + MessageInfoSource + ReactionSource + Send + Sync + 'static,
{
    fn dispatch_chat_list(&self, list: ChatListKind, force: bool, limit: usize) {
        lifecycle::dispatch_chat_list(&self.chats_source, &self.result_tx, list, force, limit);
    }

    fn dispatch_load_forum_topics(&self, chat_id: i64) {
        lifecycle::dispatch_load_forum_topics(&self.chats_source, &self.result_tx, chat_id);
    }

    fn dispatch_forum_unread_counts(&self, chat_ids: Vec<i64>) {
        lifecycle::dispatch_forum_unread_counts(&self.chats_source, &self.result_tx, chat_ids);
    }

    fn dispatch_load_messages(&self, chat_id: i64, topic_id: Option<i32>) {
        messaging::dispatch_load_history_part(
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            HistoryPart::Latest,
        );
    }

    fn dispatch_load_older_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
    ) {
        messaging::dispatch_load_history_part(
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            HistoryPart::OlderThan(from_message_id),
        );
    }

    fn dispatch_load_newer_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
    ) {
        messaging::dispatch_load_history_part(
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            HistoryPart::NewerThan(from_message_id),
        );
    }

    fn dispatch_load_messages_around(&self, chat_id: i64, topic_id: Option<i32>, message_id: i64) {
        messaging::dispatch_load_history_part(
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            HistoryPart::Around(message_id),
        );
    }

    fn dispatch_send_message(&self, chat_id: i64, topic_id: Option<i32>, message: OutgoingMessage) {
        messaging::dispatch_send_message(
            &self.message_sender,
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            message,
        );
    }

    fn dispatch_edit_message(&self, chat_id: i64, message_id: i64, text: String) {
        messaging::dispatch_edit_message(
            &self.message_sender,
            &self.result_tx,
            chat_id,
            message_id,
            text,
        );
    }

    fn dispatch_open_chat(&self, chat_id: i64) {
        lifecycle::dispatch_open_chat(&self.lifecycle, chat_id);
    }

    fn dispatch_close_chat(&self, chat_id: i64) {
        lifecycle::dispatch_close_chat(&self.lifecycle, chat_id);
    }

    fn dispatch_mark_as_read(&self, chat_id: i64, topic_id: Option<i32>, message_ids: Vec<i64>) {
        lifecycle::dispatch_mark_as_read(&self.lifecycle, chat_id, topic_id, message_ids);
    }

    fn dispatch_mark_chat_as_read(&self, chat_id: i64, last_message_id: i64) {
        lifecycle::dispatch_mark_chat_as_read(&self.lifecycle, chat_id, last_message_id);
    }

    fn dispatch_prefetch_messages(&self, chat_id: i64, topic_id: Option<i32>) {
        messaging::dispatch_prefetch_messages(
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
        );
    }

    fn dispatch_add_chat_to_list(&self, chat_id: i64, list: ChatListKind) {
        lifecycle::dispatch_add_chat_to_list(&self.lifecycle, &self.result_tx, chat_id, list);
    }

    fn dispatch_delete_message(&self, chat_id: i64, message_id: i64) {
        lifecycle::dispatch_delete_message(&self.lifecycle, chat_id, message_id);
    }

    fn dispatch_chat_subtitle(&self, query: ChatSubtitleQuery) {
        lifecycle::dispatch_chat_subtitle(&self.subtitle_source, &self.result_tx, query);
    }

    fn dispatch_send_voice(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        file_path: String,
        pending_id: i64,
    ) {
        messaging::dispatch_send_voice(
            &self.message_sender,
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            file_path,
            pending_id,
        );
    }

    fn dispatch_send_attachment(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        attachment: OutgoingAttachment,
    ) {
        messaging::dispatch_send_attachment(
            &self.message_sender,
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            attachment,
            crate::usecases::media_probe::probe_media,
        );
    }

    fn dispatch_list_files(&self, listing_id: u64, list_cmd: String, dirs: Vec<String>) {
        let tx = self.result_tx.clone();
        let handle = external_command::start_file_list(&list_cmd, &dirs, move |event| {
            let _ = tx.send(match event {
                FileListEvent::Entries(entries) => BackgroundTaskResult::FilesListed {
                    listing_id,
                    entries,
                },
                FileListEvent::Finished { error } => {
                    BackgroundTaskResult::FileListingFinished { listing_id, error }
                }
            });
        });
        *self.lock_file_listing() = handle;
    }

    fn dispatch_stop_file_listing(&self) {
        *self.lock_file_listing() = None;
    }

    fn dispatch_download_file(&self, file_id: i32) {
        lifecycle::dispatch_download_file(&self.lifecycle, file_id);
    }

    fn dispatch_chat_info(&self, query: ChatInfoQuery) {
        lifecycle::dispatch_chat_info(&self.subtitle_source, &self.result_tx, query);
    }

    fn dispatch_open_file(&self, cmd_template: String, file_path: String) {
        file_ops::dispatch_open_file(&self.result_tx, cmd_template, file_path);
    }

    fn dispatch_save_file(&self, file_id: i32, local_path: String, file_name: Option<String>) {
        file_ops::dispatch_save_file(&self.result_tx, file_id, local_path, file_name);
    }

    fn dispatch_message_info(&self, query: MessageInfoQuery) {
        lifecycle::dispatch_message_info(&self.subtitle_source, &self.result_tx, query);
    }

    fn dispatch_available_reactions(&self, query: AvailableReactionsQuery) {
        lifecycle::dispatch_available_reactions(&self.subtitle_source, &self.result_tx, query);
    }

    fn dispatch_add_reaction(&self, chat_id: i64, message_id: i64, emoji: String) {
        lifecycle::dispatch_add_reaction(&self.subtitle_source, chat_id, message_id, emoji);
    }

    fn dispatch_remove_reaction(&self, chat_id: i64, message_id: i64, emoji: String) {
        lifecycle::dispatch_remove_reaction(&self.subtitle_source, chat_id, message_id, emoji);
    }

    fn dispatch_resolve_mention(&self, username: String) {
        lifecycle::dispatch_resolve_mention(&self.chats_source, &self.result_tx, username);
    }

    fn dispatch_locate_message(&self, location: MessageLocation) {
        lifecycle::dispatch_locate_message(&self.chats_source, &self.result_tx, location);
    }

    fn dispatch_search_chats(&self, query: String, scope: ChatScope) {
        search::dispatch_search_chats(&self.chats_source, &self.result_tx, query, scope);
    }

    fn dispatch_search_messages(&self, chat: Option<SearchedChat>, query: String, offset: String) {
        search::dispatch_search_messages(&self.chats_source, &self.result_tx, chat, query, offset);
    }

    fn dispatch_self_update(&self) {
        self_update::spawn_self_update(self.update_rtg, self.result_tx.clone());
    }
}

#[cfg(test)]
pub mod tests;
