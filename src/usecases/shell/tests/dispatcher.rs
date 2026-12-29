use super::*;
use crate::domain::global_search_state::SearchedChat;
use crate::domain::message::MessageLocation;
use crate::domain::message_input_state::OutgoingForward;
use crate::usecases::chat_subtitle::ChatInfoQuery;

// ── Recording task dispatcher for tests ──

type SendRecord = (i64, Option<i32>, OutgoingMessage);
type VoiceSendRecord = (i64, Option<i32>, String, i64);
type AttachmentSendRecord = (
    i64,
    Option<i32>,
    crate::domain::attachment::OutgoingAttachment,
);
type FileListingRecord = (u64, Option<String>, Vec<String>);
type MarkAsReadRecord = (i64, Option<i32>, Vec<i64>);
type ChatScopeRecord = (String, crate::domain::global_search_state::ChatScope);
type ChatMessageSearchRecord = (SearchedChat, String, String);
type ForwardRecord = (i64, Option<i32>, OutgoingForward);

/// Records what the orchestrator dispatched and allows inspection.
pub(super) struct RecordingDispatcher {
    dispatched_chat_list_count: RefCell<usize>,
    dispatched_chat_list_force: RefCell<Vec<bool>>,
    dispatched_chat_lists: RefCell<Vec<ChatListKind>>,
    dispatched_messages: RefCell<Vec<(i64, Option<i32>)>>,
    dispatched_older_messages: RefCell<Vec<(i64, Option<i32>, i64)>>,
    dispatched_newer_messages: RefCell<Vec<(i64, Option<i32>, i64)>>,
    dispatched_messages_around: RefCell<Vec<(i64, Option<i32>, i64)>>,
    dispatched_sends: RefCell<Vec<SendRecord>>,
    dispatched_open_chats: RefCell<Vec<i64>>,
    dispatched_close_chats: RefCell<Vec<i64>>,
    dispatched_mark_as_read: RefCell<Vec<MarkAsReadRecord>>,
    dispatched_mark_chat_as_read: RefCell<Vec<(i64, i64)>>,
    dispatched_prefetches: RefCell<Vec<(i64, Option<i32>)>>,
    dispatched_forum_topics: RefCell<Vec<i64>>,
    dispatched_forum_unread_counts: RefCell<Vec<Vec<i64>>>,
    dispatched_deletes: RefCell<Vec<(i64, i64)>>,
    dispatched_add_chat_to_list: RefCell<Vec<(i64, ChatListKind)>>,
    dispatched_voice_sends: RefCell<Vec<VoiceSendRecord>>,
    dispatched_attachment_sends: RefCell<Vec<AttachmentSendRecord>>,
    dispatched_file_listings: RefCell<Vec<FileListingRecord>>,
    stopped_file_listings: RefCell<usize>,
    dispatched_dir_reads: RefCell<Vec<String>>,
    dispatched_file_opens: RefCell<Vec<(String, String)>>,
    dispatched_subtitles: RefCell<Vec<ChatSubtitleQuery>>,
    dispatched_chat_infos: RefCell<Vec<ChatInfoQuery>>,
    dispatched_add_reactions: RefCell<Vec<(i64, i64, String)>>,
    dispatched_remove_reactions: RefCell<Vec<(i64, i64, String)>>,
    dispatched_callback_queries: RefCell<Vec<crate::usecases::message_buttons::CallbackQuery>>,
    dispatched_mentions: RefCell<Vec<String>>,
    dispatched_message_lookups: RefCell<Vec<crate::domain::message::MessageLocation>>,
    dispatched_chat_searches: RefCell<Vec<ChatScopeRecord>>,
    dispatched_username_lookups: RefCell<Vec<String>>,
    dispatched_message_searches: RefCell<Vec<(String, String)>>,
    dispatched_chat_message_searches: RefCell<Vec<ChatMessageSearchRecord>>,
    dispatched_forward_checks: RefCell<Vec<MessageLocation>>,
    dispatched_forwards: RefCell<Vec<ForwardRecord>>,
    dispatched_pinned_counts: RefCell<Vec<SearchedChat>>,
    dispatched_pinned_messages: RefCell<Vec<(SearchedChat, String)>>,
    dispatched_self_updates: RefCell<usize>,
}

impl RecordingDispatcher {
    pub(super) fn new() -> Self {
        Self {
            dispatched_chat_list_count: RefCell::new(0),
            dispatched_chat_list_force: RefCell::new(Vec::new()),
            dispatched_chat_lists: RefCell::new(Vec::new()),
            dispatched_messages: RefCell::new(Vec::new()),
            dispatched_older_messages: RefCell::new(Vec::new()),
            dispatched_newer_messages: RefCell::new(Vec::new()),
            dispatched_messages_around: RefCell::new(Vec::new()),
            dispatched_sends: RefCell::new(Vec::new()),
            dispatched_open_chats: RefCell::new(Vec::new()),
            dispatched_close_chats: RefCell::new(Vec::new()),
            dispatched_mark_as_read: RefCell::new(Vec::new()),
            dispatched_mark_chat_as_read: RefCell::new(Vec::new()),
            dispatched_prefetches: RefCell::new(Vec::new()),
            dispatched_forum_topics: RefCell::new(Vec::new()),
            dispatched_forum_unread_counts: RefCell::new(Vec::new()),
            dispatched_deletes: RefCell::new(Vec::new()),
            dispatched_add_chat_to_list: RefCell::new(Vec::new()),
            dispatched_voice_sends: RefCell::new(Vec::new()),
            dispatched_attachment_sends: RefCell::new(Vec::new()),
            dispatched_file_listings: RefCell::new(Vec::new()),
            stopped_file_listings: RefCell::new(0),
            dispatched_dir_reads: RefCell::new(Vec::new()),
            dispatched_file_opens: RefCell::new(Vec::new()),
            dispatched_subtitles: RefCell::new(Vec::new()),
            dispatched_chat_infos: RefCell::new(Vec::new()),
            dispatched_add_reactions: RefCell::new(Vec::new()),
            dispatched_remove_reactions: RefCell::new(Vec::new()),
            dispatched_callback_queries: RefCell::new(Vec::new()),
            dispatched_mentions: RefCell::new(Vec::new()),
            dispatched_message_lookups: RefCell::new(Vec::new()),
            dispatched_chat_searches: RefCell::new(Vec::new()),
            dispatched_username_lookups: RefCell::new(Vec::new()),
            dispatched_message_searches: RefCell::new(Vec::new()),
            dispatched_chat_message_searches: RefCell::new(Vec::new()),
            dispatched_forward_checks: RefCell::new(Vec::new()),
            dispatched_forwards: RefCell::new(Vec::new()),
            dispatched_pinned_counts: RefCell::new(Vec::new()),
            dispatched_pinned_messages: RefCell::new(Vec::new()),
            dispatched_self_updates: RefCell::new(0),
        }
    }

    pub(super) fn chat_list_dispatch_count(&self) -> usize {
        *self.dispatched_chat_list_count.borrow()
    }

    pub(super) fn last_chat_list_force(&self) -> Option<bool> {
        self.dispatched_chat_list_force.borrow().last().copied()
    }

    pub(super) fn last_chat_list(&self) -> Option<ChatListKind> {
        self.dispatched_chat_lists.borrow().last().copied()
    }

    pub(super) fn messages_dispatch_count(&self) -> usize {
        self.dispatched_messages.borrow().len()
    }

    pub(super) fn older_messages_dispatch_count(&self) -> usize {
        self.dispatched_older_messages.borrow().len()
    }

    pub(super) fn last_older_messages(&self) -> Option<(i64, i64)> {
        self.dispatched_older_messages
            .borrow()
            .last()
            .map(|(chat_id, _, from)| (*chat_id, *from))
    }

    pub(super) fn newer_messages_dispatches(&self) -> Vec<(i64, Option<i32>, i64)> {
        self.dispatched_newer_messages.borrow().clone()
    }

    pub(super) fn messages_around_dispatches(&self) -> Vec<(i64, Option<i32>, i64)> {
        self.dispatched_messages_around.borrow().clone()
    }

    pub(super) fn last_load_messages(&self) -> Option<(i64, Option<i32>)> {
        self.dispatched_messages.borrow().last().copied()
    }

    pub(super) fn last_forum_topics_chat_id(&self) -> Option<i64> {
        self.dispatched_forum_topics.borrow().last().copied()
    }

    pub(super) fn forum_topics_dispatch_count(&self) -> usize {
        self.dispatched_forum_topics.borrow().len()
    }

    pub(super) fn forum_unread_counts_dispatch_count(&self) -> usize {
        self.dispatched_forum_unread_counts.borrow().len()
    }

    pub(super) fn last_forum_unread_counts_chat_ids(&self) -> Option<Vec<i64>> {
        self.dispatched_forum_unread_counts.borrow().last().cloned()
    }

    pub(super) fn send_dispatch_count(&self) -> usize {
        self.dispatched_sends.borrow().len()
    }

    pub(super) fn last_send(&self) -> Option<(i64, String, Option<i64>)> {
        self.dispatched_sends.borrow().last().map(|(c, _, m)| {
            (
                *c,
                m.text.clone(),
                m.reply_to.as_ref().map(|r| r.message_id),
            )
        })
    }

    pub(super) fn last_send_full(&self) -> Option<(i64, Option<i32>, String, Option<i64>)> {
        self.dispatched_sends.borrow().last().map(|(c, tid, m)| {
            (
                *c,
                *tid,
                m.text.clone(),
                m.reply_to.as_ref().map(|r| r.message_id),
            )
        })
    }

    /// The last dispatched send as `MessageSent` would echo it back.
    pub(super) fn last_send_message(&self) -> Option<(i64, Option<i32>, OutgoingMessage)> {
        self.dispatched_sends.borrow().last().cloned()
    }

    pub(super) fn open_chat_dispatch_count(&self) -> usize {
        self.dispatched_open_chats.borrow().len()
    }

    pub(super) fn last_open_chat(&self) -> Option<i64> {
        self.dispatched_open_chats.borrow().last().copied()
    }

    pub(super) fn last_close_chat(&self) -> Option<i64> {
        self.dispatched_close_chats.borrow().last().copied()
    }

    pub(super) fn close_chat_dispatch_count(&self) -> usize {
        self.dispatched_close_chats.borrow().len()
    }

    pub(super) fn mark_as_read_dispatch_count(&self) -> usize {
        self.dispatched_mark_as_read.borrow().len()
    }

    pub(super) fn last_mark_as_read(&self) -> Option<(i64, Vec<i64>)> {
        self.dispatched_mark_as_read
            .borrow()
            .last()
            .map(|(c, _, ids)| (*c, ids.clone()))
    }

    pub(super) fn last_mark_as_read_full(&self) -> Option<(i64, Option<i32>, Vec<i64>)> {
        self.dispatched_mark_as_read.borrow().last().cloned()
    }

    pub(super) fn mark_chat_as_read_dispatch_count(&self) -> usize {
        self.dispatched_mark_chat_as_read.borrow().len()
    }

    pub(super) fn last_mark_chat_as_read(&self) -> Option<(i64, i64)> {
        self.dispatched_mark_chat_as_read.borrow().last().cloned()
    }

    pub(super) fn prefetch_dispatch_count(&self) -> usize {
        self.dispatched_prefetches.borrow().len()
    }

    pub(super) fn last_prefetch_chat_id(&self) -> Option<i64> {
        self.dispatched_prefetches
            .borrow()
            .last()
            .map(|(chat_id, _)| *chat_id)
    }

    pub(super) fn delete_dispatch_count(&self) -> usize {
        self.dispatched_deletes.borrow().len()
    }

    pub(super) fn last_delete(&self) -> Option<(i64, i64)> {
        self.dispatched_deletes.borrow().last().copied()
    }

    pub(super) fn add_chat_to_list_dispatches(&self) -> Vec<(i64, ChatListKind)> {
        self.dispatched_add_chat_to_list.borrow().clone()
    }

    pub(super) fn attachment_send_count(&self) -> usize {
        self.dispatched_attachment_sends.borrow().len()
    }

    pub(super) fn last_attachment_send(&self) -> Option<AttachmentSendRecord> {
        self.dispatched_attachment_sends.borrow().last().cloned()
    }

    pub(super) fn last_file_listing(&self) -> Option<FileListingRecord> {
        self.dispatched_file_listings.borrow().last().cloned()
    }

    pub(super) fn stopped_file_listings(&self) -> usize {
        *self.stopped_file_listings.borrow()
    }

    pub(super) fn dir_reads(&self) -> Vec<String> {
        self.dispatched_dir_reads.borrow().clone()
    }

    /// The command template and the path of every file handed to the
    /// platform opener.
    pub(super) fn file_opens(&self) -> Vec<(String, String)> {
        self.dispatched_file_opens.borrow().clone()
    }

    pub(super) fn voice_send_dispatch_count(&self) -> usize {
        self.dispatched_voice_sends.borrow().len()
    }

    pub(super) fn last_voice_send(&self) -> Option<(i64, String)> {
        self.dispatched_voice_sends
            .borrow()
            .last()
            .map(|(c, _, f, _)| (*c, f.clone()))
    }

    pub(super) fn last_voice_send_pending_id(&self) -> Option<i64> {
        self.dispatched_voice_sends
            .borrow()
            .last()
            .map(|(_, _, _, pending_id)| *pending_id)
    }

    pub(super) fn subtitle_dispatch_count(&self) -> usize {
        self.dispatched_subtitles.borrow().len()
    }

    pub(super) fn last_subtitle_query(&self) -> Option<ChatSubtitleQuery> {
        self.dispatched_subtitles.borrow().last().cloned()
    }

    pub(super) fn last_chat_info_query(&self) -> Option<ChatInfoQuery> {
        self.dispatched_chat_infos.borrow().last().cloned()
    }

    pub(super) fn last_add_reaction(&self) -> Option<(i64, i64, String)> {
        self.dispatched_add_reactions.borrow().last().cloned()
    }

    pub(super) fn last_remove_reaction(&self) -> Option<(i64, i64, String)> {
        self.dispatched_remove_reactions.borrow().last().cloned()
    }

    pub(super) fn callback_queries(&self) -> Vec<crate::usecases::message_buttons::CallbackQuery> {
        self.dispatched_callback_queries.borrow().clone()
    }

    pub(super) fn dispatched_mentions(&self) -> Vec<String> {
        self.dispatched_mentions.borrow().clone()
    }

    pub(super) fn dispatched_message_lookups(
        &self,
    ) -> Vec<crate::domain::message::MessageLocation> {
        self.dispatched_message_lookups.borrow().clone()
    }

    pub(super) fn dispatched_chat_searches(&self) -> Vec<ChatScopeRecord> {
        self.dispatched_chat_searches.borrow().clone()
    }

    pub(super) fn dispatched_username_lookups(&self) -> Vec<String> {
        self.dispatched_username_lookups.borrow().clone()
    }

    /// The chat, the query and the offset of every dispatched in-chat search.
    pub(super) fn dispatched_chat_message_searches(&self) -> Vec<ChatMessageSearchRecord> {
        self.dispatched_chat_message_searches.borrow().clone()
    }

    /// The query and the offset of every dispatched global message search.
    pub(super) fn dispatched_message_searches(&self) -> Vec<(String, String)> {
        self.dispatched_message_searches.borrow().clone()
    }

    pub(super) fn dispatched_forward_checks(&self) -> Vec<MessageLocation> {
        self.dispatched_forward_checks.borrow().clone()
    }

    /// Every dispatched forwarding as `MessageForwarded` would echo it back.
    pub(super) fn dispatched_forwards(&self) -> Vec<ForwardRecord> {
        self.dispatched_forwards.borrow().clone()
    }

    pub(super) fn dispatched_pinned_counts(&self) -> Vec<SearchedChat> {
        self.dispatched_pinned_counts.borrow().clone()
    }

    /// The chat and the offset of every dispatched page of pinned messages.
    pub(super) fn dispatched_pinned_messages(&self) -> Vec<(SearchedChat, String)> {
        self.dispatched_pinned_messages.borrow().clone()
    }

    pub(super) fn self_update_dispatch_count(&self) -> usize {
        *self.dispatched_self_updates.borrow()
    }
}

impl TaskDispatcher for RecordingDispatcher {
    fn dispatch_chat_list(&self, list: ChatListKind, force: bool, _limit: usize) {
        *self.dispatched_chat_list_count.borrow_mut() += 1;
        self.dispatched_chat_list_force.borrow_mut().push(force);
        self.dispatched_chat_lists.borrow_mut().push(list);
    }

    fn dispatch_load_forum_topics(&self, chat_id: i64) {
        self.dispatched_forum_topics.borrow_mut().push(chat_id);
    }

    fn dispatch_forum_unread_counts(&self, chat_ids: Vec<i64>) {
        self.dispatched_forum_unread_counts
            .borrow_mut()
            .push(chat_ids);
    }

    fn dispatch_load_messages(&self, chat_id: i64, topic_id: Option<i32>) {
        self.dispatched_messages
            .borrow_mut()
            .push((chat_id, topic_id));
    }

    fn dispatch_load_older_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
    ) {
        self.dispatched_older_messages
            .borrow_mut()
            .push((chat_id, topic_id, from_message_id));
    }

    fn dispatch_load_newer_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
    ) {
        self.dispatched_newer_messages
            .borrow_mut()
            .push((chat_id, topic_id, from_message_id));
    }

    fn dispatch_load_messages_around(&self, chat_id: i64, topic_id: Option<i32>, message_id: i64) {
        self.dispatched_messages_around
            .borrow_mut()
            .push((chat_id, topic_id, message_id));
    }

    fn dispatch_send_message(&self, chat_id: i64, topic_id: Option<i32>, message: OutgoingMessage) {
        self.dispatched_sends
            .borrow_mut()
            .push((chat_id, topic_id, message));
    }

    fn dispatch_open_chat(&self, chat_id: i64) {
        self.dispatched_open_chats.borrow_mut().push(chat_id);
    }

    fn dispatch_close_chat(&self, chat_id: i64) {
        self.dispatched_close_chats.borrow_mut().push(chat_id);
    }

    fn dispatch_mark_as_read(&self, chat_id: i64, topic_id: Option<i32>, message_ids: Vec<i64>) {
        self.dispatched_mark_as_read
            .borrow_mut()
            .push((chat_id, topic_id, message_ids));
    }

    fn dispatch_mark_chat_as_read(&self, chat_id: i64, last_message_id: i64) {
        self.dispatched_mark_chat_as_read
            .borrow_mut()
            .push((chat_id, last_message_id));
    }

    fn dispatch_prefetch_messages(&self, chat_id: i64, topic_id: Option<i32>) {
        self.dispatched_prefetches
            .borrow_mut()
            .push((chat_id, topic_id));
    }

    fn dispatch_add_chat_to_list(&self, chat_id: i64, list: ChatListKind) {
        self.dispatched_add_chat_to_list
            .borrow_mut()
            .push((chat_id, list));
    }

    fn dispatch_delete_message(&self, chat_id: i64, message_id: i64) {
        self.dispatched_deletes
            .borrow_mut()
            .push((chat_id, message_id));
    }

    fn dispatch_chat_subtitle(&self, query: ChatSubtitleQuery) {
        self.dispatched_subtitles.borrow_mut().push(query);
    }

    fn dispatch_send_voice(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        file_path: String,
        pending_id: i64,
    ) {
        self.dispatched_voice_sends
            .borrow_mut()
            .push((chat_id, topic_id, file_path, pending_id));
    }

    fn dispatch_send_attachment(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        attachment: crate::domain::attachment::OutgoingAttachment,
    ) {
        self.dispatched_attachment_sends
            .borrow_mut()
            .push((chat_id, topic_id, attachment));
    }

    fn dispatch_list_files(&self, listing_id: u64, list_cmd: Option<String>, dirs: Vec<String>) {
        self.dispatched_file_listings
            .borrow_mut()
            .push((listing_id, list_cmd, dirs));
    }

    fn dispatch_stop_file_listing(&self) {
        *self.stopped_file_listings.borrow_mut() += 1;
    }

    fn dispatch_read_dir(&self, dir: String) {
        self.dispatched_dir_reads.borrow_mut().push(dir);
    }

    fn dispatch_download_file(&self, _file_id: i32) {
        // Recording: no-op for now
    }

    fn dispatch_chat_info(&self, query: ChatInfoQuery) {
        self.dispatched_chat_infos.borrow_mut().push(query);
    }

    fn dispatch_open_file(&self, cmd_template: String, file_path: String) {
        self.dispatched_file_opens
            .borrow_mut()
            .push((cmd_template, file_path));
    }

    fn dispatch_save_file(&self, _file_id: i32, _local_path: String, _file_name: Option<String>) {
        // Recording: no-op for now
    }

    fn dispatch_message_info(&self, _query: crate::usecases::message_info::MessageInfoQuery) {
        // Recording: no-op for now
    }

    fn dispatch_edit_message(&self, _chat_id: i64, _message_id: i64, _text: String) {}

    fn dispatch_available_reactions(
        &self,
        _query: crate::usecases::message_reactions::AvailableReactionsQuery,
    ) {
    }

    fn dispatch_add_reaction(&self, chat_id: i64, message_id: i64, emoji: String) {
        self.dispatched_add_reactions
            .borrow_mut()
            .push((chat_id, message_id, emoji));
    }

    fn dispatch_remove_reaction(&self, chat_id: i64, message_id: i64, emoji: String) {
        self.dispatched_remove_reactions
            .borrow_mut()
            .push((chat_id, message_id, emoji));
    }

    fn dispatch_callback_query(&self, query: crate::usecases::message_buttons::CallbackQuery) {
        self.dispatched_callback_queries.borrow_mut().push(query);
    }

    fn dispatch_resolve_mention(&self, username: String) {
        self.dispatched_mentions.borrow_mut().push(username);
    }

    fn dispatch_locate_message(&self, location: crate::domain::message::MessageLocation) {
        self.dispatched_message_lookups.borrow_mut().push(location);
    }

    fn dispatch_search_chats(
        &self,
        query: String,
        scope: crate::domain::global_search_state::ChatScope,
    ) {
        self.dispatched_chat_searches
            .borrow_mut()
            .push((query, scope));
    }

    fn dispatch_look_up_username(&self, query: String) {
        self.dispatched_username_lookups.borrow_mut().push(query);
    }

    fn dispatch_search_messages(&self, chat: Option<SearchedChat>, query: String, offset: String) {
        match chat {
            Some(chat) => self
                .dispatched_chat_message_searches
                .borrow_mut()
                .push((chat, query, offset)),
            None => self
                .dispatched_message_searches
                .borrow_mut()
                .push((query, offset)),
        }
    }

    fn dispatch_check_forwardable(&self, message: MessageLocation) {
        self.dispatched_forward_checks.borrow_mut().push(message);
    }

    fn dispatch_forward_message(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        forward: OutgoingForward,
    ) {
        self.dispatched_forwards
            .borrow_mut()
            .push((chat_id, topic_id, forward));
    }

    fn dispatch_pinned_message_count(&self, chat: SearchedChat) {
        self.dispatched_pinned_counts.borrow_mut().push(chat);
    }

    fn dispatch_pinned_messages(&self, chat: SearchedChat, offset: String) {
        self.dispatched_pinned_messages
            .borrow_mut()
            .push((chat, offset));
    }

    fn dispatch_self_update(&self) {
        *self.dispatched_self_updates.borrow_mut() += 1;
    }
}
