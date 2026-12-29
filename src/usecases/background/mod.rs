//! Background task dispatcher for non-blocking API operations.
//!
//! Provides the [`TaskDispatcher`] trait and a thread-based implementation
//! that moves blocking Telegram API calls off the UI thread.

mod buttons;
mod chat_list;
mod error_mapping;
mod file_ops;
mod forwarding;
mod history;
mod lifecycle;
mod lookups;
mod messaging;
mod pinned;
mod reactions;
mod search;
mod task_result;
mod thread_dispatcher;

use crate::domain::{
    attachment::OutgoingAttachment,
    chat_folder::ChatListKind,
    global_search_state::{ChatScope, SearchedChat},
    message::MessageLocation,
    message_input_state::{OutgoingForward, OutgoingMessage},
};

pub use forwarding::MESSAGE_NOT_FORWARDABLE;
pub use lookups::{CHAT_INFO_NOT_FOUND, MESSAGE_NOT_FOUND};
pub use messaging::ATTACHMENT_TOO_LARGE;
pub use task_result::{BackgroundError, BackgroundTaskResult};
pub use thread_dispatcher::ThreadTaskDispatcher;

use super::{
    chat_subtitle::{ChatInfoQuery, ChatSubtitleQuery},
    message_buttons::CallbackQuery,
    message_info::MessageInfoQuery,
    message_reactions::AvailableReactionsQuery,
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
    /// Asks whether Telegram lets `message` be forwarded; the answer arrives
    /// as `ForwardabilityChecked`.
    fn dispatch_check_forwardable(&self, message: MessageLocation);
    /// Sends the comment of `forward`, if it has one, and then forwards its
    /// message into the chat or forum topic; `MessageForwarded` echoes
    /// `forward` back so that a failed forwarding can be rolled back and
    /// retried.
    fn dispatch_forward_message(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        forward: OutgoingForward,
    );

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
    fn dispatch_list_files(&self, listing_id: u64, list_cmd: Option<String>, dirs: Vec<String>);

    /// Stops what the file picker has running, if anything
    /// (fire-and-forget).
    fn dispatch_stop_file_listing(&self);

    /// Reads what is directly in `dir`, a directory typed into the file
    /// picker, dropping the previous such read if it is still going. The
    /// outcome arrives as `DirRead`.
    fn dispatch_read_dir(&self, dir: String);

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

    /// Presses a callback message button; the bot's answer arrives as
    /// `CallbackQueryAnswered`.
    fn dispatch_callback_query(&self, query: CallbackQuery);

    /// Looks up the chat behind the mention of `username` (no leading `@`);
    /// the outcome arrives as `MentionResolved`.
    fn dispatch_resolve_mention(&self, username: String);

    /// Looks up the message at `location` before a message jump to it; the
    /// outcome arrives as `MessageLocated`.
    fn dispatch_locate_message(&self, location: MessageLocation);

    /// Asks one scope of global search for the chats matching `query`; the
    /// answer arrives as `ChatsFound`.
    fn dispatch_search_chats(&self, query: String, scope: ChatScope);

    /// Looks up the chat that holds exactly the username `query` asks for;
    /// the answer arrives as `UsernameLookedUp`.
    fn dispatch_look_up_username(&self, query: String);

    /// Asks for the page of messages matching `query` that starts at
    /// `offset` (empty for the first page): in `chat` for in-chat search,
    /// everywhere for global search. The answer arrives as `MessagesFound`.
    fn dispatch_search_messages(&self, chat: Option<SearchedChat>, query: String, offset: String);

    /// Counts the pinned messages of `chat`; the answer arrives as
    /// `PinnedMessageCountLoaded`.
    fn dispatch_pinned_message_count(&self, chat: SearchedChat);

    /// Asks for the page of pinned messages of `chat` that starts at `offset`
    /// (empty for the first page); the answer arrives as
    /// `PinnedMessagesLoaded`.
    fn dispatch_pinned_messages(&self, chat: SearchedChat, offset: String);

    /// Runs `rtg update` in the background; how it ended arrives as
    /// `SelfUpdateFinished`.
    fn dispatch_self_update(&self);
}

#[cfg(test)]
pub mod tests;
