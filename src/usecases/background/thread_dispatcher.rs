use std::sync::{mpsc::Sender, Arc, Mutex, PoisonError};

use crate::domain::{
    attachment::OutgoingAttachment,
    chat_folder::ChatListKind,
    global_search_state::{ChatScope, SearchedChat},
    message::MessageLocation,
    message_input_state::{OutgoingForward, OutgoingMessage},
};
use crate::usecases::{
    chat_lifecycle::{
        ChatLifecycle, ChatListMover, ChatReadMarker, FileDownloader, MessageDeleter,
    },
    chat_subtitle::{ChatInfoQuery, ChatSubtitleQuery, ChatSubtitleSource},
    edit_message::MessageEditor,
    external_command::{self, FileListEvent, FileListHandle},
    forward_message::MessageForwarder,
    global_search::GlobalSearchSource,
    list_chats::ListChatsSource,
    list_forum_topics::ForumTopicsSource,
    load_messages::{HistoryPart, MessagesSource},
    locate_message::MessageLocator,
    message_info::{MessageInfoQuery, MessageInfoSource},
    message_reactions::{AvailableReactionsQuery, ReactionSource},
    pinned_messages::PinnedMessagesSource,
    resolve_mention::MentionSource,
    self_update::{self, UpdateRtg},
    send_attachment::AttachmentSender,
    send_message::MessageSender,
    send_voice::VoiceNoteSender,
};

use super::{
    chat_list, file_ops, forwarding, history, lifecycle, lookups, messaging, pinned, reactions,
    search, BackgroundTaskResult, TaskDispatcher,
};

/// Thread-based dispatcher that runs blocking API calls on background OS threads.
///
/// Each dispatched operation spawns a short-lived thread that calls the
/// synchronous source trait method (which internally does `rt.block_on()`),
/// then sends the result through the shared channel.
pub struct ThreadTaskDispatcher<C, M, MS, L, S> {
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
        + PinnedMessagesSource
        + MessageLocator
        + Send
        + Sync
        + 'static,
    M: MessagesSource + Send + Sync + 'static,
    MS: MessageSender
        + MessageEditor
        + MessageForwarder
        + VoiceNoteSender
        + AttachmentSender
        + Send
        + Sync
        + 'static,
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
        + PinnedMessagesSource
        + MessageLocator
        + Send
        + Sync
        + 'static,
    M: MessagesSource + Send + Sync + 'static,
    MS: MessageSender
        + MessageEditor
        + MessageForwarder
        + VoiceNoteSender
        + AttachmentSender
        + Send
        + Sync
        + 'static,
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
        chat_list::dispatch_chat_list(&self.chats_source, &self.result_tx, list, force, limit);
    }

    fn dispatch_load_forum_topics(&self, chat_id: i64) {
        chat_list::dispatch_load_forum_topics(&self.chats_source, &self.result_tx, chat_id);
    }

    fn dispatch_forum_unread_counts(&self, chat_ids: Vec<i64>) {
        chat_list::dispatch_forum_unread_counts(&self.chats_source, &self.result_tx, chat_ids);
    }

    fn dispatch_load_messages(&self, chat_id: i64, topic_id: Option<i32>) {
        history::dispatch_load_history_part(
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
        history::dispatch_load_history_part(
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
        history::dispatch_load_history_part(
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            HistoryPart::NewerThan(from_message_id),
        );
    }

    fn dispatch_load_messages_around(&self, chat_id: i64, topic_id: Option<i32>, message_id: i64) {
        history::dispatch_load_history_part(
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

    fn dispatch_check_forwardable(&self, message: MessageLocation) {
        forwarding::dispatch_check_forwardable(&self.message_sender, &self.result_tx, message);
    }

    fn dispatch_forward_message(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        forward: OutgoingForward,
    ) {
        forwarding::dispatch_forward_message(
            &self.message_sender,
            &self.messages_source,
            &self.result_tx,
            chat_id,
            topic_id,
            forward,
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
        history::dispatch_prefetch_messages(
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
        lookups::dispatch_chat_subtitle(&self.subtitle_source, &self.result_tx, query);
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
        lookups::dispatch_chat_info(&self.subtitle_source, &self.result_tx, query);
    }

    fn dispatch_open_file(&self, cmd_template: String, file_path: String) {
        file_ops::dispatch_open_file(&self.result_tx, cmd_template, file_path);
    }

    fn dispatch_save_file(&self, file_id: i32, local_path: String, file_name: Option<String>) {
        file_ops::dispatch_save_file(&self.result_tx, file_id, local_path, file_name);
    }

    fn dispatch_message_info(&self, query: MessageInfoQuery) {
        lookups::dispatch_message_info(&self.subtitle_source, &self.result_tx, query);
    }

    fn dispatch_available_reactions(&self, query: AvailableReactionsQuery) {
        reactions::dispatch_available_reactions(&self.subtitle_source, &self.result_tx, query);
    }

    fn dispatch_add_reaction(&self, chat_id: i64, message_id: i64, emoji: String) {
        reactions::dispatch_add_reaction(&self.subtitle_source, chat_id, message_id, emoji);
    }

    fn dispatch_remove_reaction(&self, chat_id: i64, message_id: i64, emoji: String) {
        reactions::dispatch_remove_reaction(&self.subtitle_source, chat_id, message_id, emoji);
    }

    fn dispatch_resolve_mention(&self, username: String) {
        lookups::dispatch_resolve_mention(&self.chats_source, &self.result_tx, username);
    }

    fn dispatch_locate_message(&self, location: MessageLocation) {
        lookups::dispatch_locate_message(&self.chats_source, &self.result_tx, location);
    }

    fn dispatch_search_chats(&self, query: String, scope: ChatScope) {
        search::dispatch_search_chats(&self.chats_source, &self.result_tx, query, scope);
    }

    fn dispatch_search_messages(&self, chat: Option<SearchedChat>, query: String, offset: String) {
        search::dispatch_search_messages(&self.chats_source, &self.result_tx, chat, query, offset);
    }

    fn dispatch_pinned_message_count(&self, chat: SearchedChat) {
        pinned::dispatch_pinned_message_count(&self.chats_source, &self.result_tx, chat);
    }

    fn dispatch_pinned_messages(&self, chat: SearchedChat, offset: String) {
        pinned::dispatch_pinned_messages(&self.chats_source, &self.result_tx, chat, offset);
    }

    fn dispatch_self_update(&self) {
        self_update::spawn_self_update(self.update_rtg, self.result_tx.clone());
    }
}
