use crate::{
    domain::{
        attach_path::{DirContents, DirReadError},
        attachment::OutgoingAttachment,
        chat::ChatSummary,
        chat_folder::ChatListKind,
        chat_info_state::{ChatInfo, ChatInfoSubject},
        chat_subtitle::ChatSubtitle,
        file_picker_state::FileEntry,
        forum_topic::ForumTopicSummary,
        global_search_state::{
            ChatScope, FoundChat, FoundMessage, FoundMessagesPage, SearchedChat,
        },
        message::{Message, MessageLocation},
        message_info_state::MessageInfo,
        message_input_state::{OutgoingForward, OutgoingMessage},
        reaction_picker_state::AvailableReaction,
        update_check::AvailableUpdate,
    },
    usecases::self_update::SelfUpdated,
};

/// Result of an asynchronous background operation dispatched from the UI thread.
///
/// These variants carry the outcome of Telegram API calls that were executed
/// on a background thread to avoid blocking the TUI event loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackgroundTaskResult {
    /// Chat list fetch completed. `list` mirrors the request scope so the
    /// handler can drop results for a list the user has switched away from.
    ChatListLoaded {
        list: ChatListKind,
        result: Result<Vec<ChatSummary>, BackgroundError>,
        all_loaded: bool,
    },
    /// Forum topic list fetch completed for a specific forum chat.
    ForumTopicsLoaded {
        chat_id: i64,
        result: Result<Vec<ForumTopicSummary>, BackgroundError>,
    },
    /// Unread-topic counts resolved for forum chats whose chat-list badge was
    /// unknown. Chats whose fetch failed are absent; the next chat-list load
    /// re-dispatches the warm-up for them.
    ForumUnreadCountsLoaded { counts: Vec<(i64, u32)> },
    /// Messages fetch for a specific chat completed. `topic_id` mirrors the
    /// request scope so handlers can drop results from a topic the user is
    /// no longer viewing.
    MessagesLoaded {
        chat_id: i64,
        topic_id: Option<i32>,
        result: Result<Vec<Message>, BackgroundError>,
    },
    /// Message send operation completed; `chat_id` and `topic_id` identify the
    /// target conversation, `message` is kept to roll back the pending message
    /// and re-populate the input on failure.
    MessageSent {
        chat_id: i64,
        topic_id: Option<i32>,
        message: OutgoingMessage,
        result: Result<(), BackgroundError>,
    },
    /// Messages refresh after a successful send completed.
    MessageSentRefreshCompleted {
        chat_id: i64,
        topic_id: Option<i32>,
        result: Result<Vec<Message>, BackgroundError>,
    },
    /// Background prefetch of messages for a chat the user is hovering.
    /// Results go only into `MessageCache`, not `OpenChatState`.
    MessagesPrefetched {
        chat_id: i64,
        result: Result<Vec<Message>, BackgroundError>,
    },
    /// Older messages loaded for scroll-up pagination. `from_message_id` is
    /// the message the page was asked from: a page asked from a history that
    /// has been replaced since must not be joined to the new one.
    OlderMessagesLoaded {
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
        result: Result<Vec<Message>, BackgroundError>,
    },
    /// Newer messages loaded below a history that does not reach the latest
    /// messages; `from_message_id` as in `OlderMessagesLoaded`.
    NewerMessagesLoaded {
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
        result: Result<Vec<Message>, BackgroundError>,
    },
    /// The history around `message_id` loaded, for a message jump or for a
    /// refresh of a history that does not reach the latest messages.
    MessagesAroundLoaded {
        chat_id: i64,
        topic_id: Option<i32>,
        message_id: i64,
        result: Result<Vec<Message>, BackgroundError>,
    },
    /// Message edit operation completed.
    MessageEdited {
        chat_id: i64,
        message_id: i64,
        original_text: String,
        result: Result<(), BackgroundError>,
    },
    /// `addChatToList` failed, so the chat stayed where it was; the chat list
    /// should be reloaded to undo the optimistic change.
    AddChatToListFailed { chat_id: i64, list: ChatListKind },
    /// Voice note send failed; the optimistic message `pending_id` should be removed.
    VoiceSendFailed { chat_id: i64, pending_id: i64 },
    /// Attachment send operation completed; `attachment` is kept to roll back
    /// the pending message and put the caption back into the input on failure.
    /// `probe_tool_missing` says the attachment went without its metadata
    /// because the tool that reads it is not installed.
    AttachmentSent {
        chat_id: i64,
        topic_id: Option<i32>,
        attachment: OutgoingAttachment,
        probe_tool_missing: bool,
        result: Result<(), BackgroundError>,
    },
    /// The file list command of the file picker named more files.
    /// `listing_id` tells the picker the command was started for.
    FilesListed {
        listing_id: u64,
        entries: Vec<FileEntry>,
    },
    /// The file list command ended; `error` says why it listed nothing.
    FileListingFinished {
        listing_id: u64,
        error: Option<String>,
    },
    /// The directory `dir`, typed into the file picker as a path, was read.
    DirRead {
        dir: String,
        result: Result<DirContents, DirReadError>,
    },
    /// Chat subtitle (user status / member count) resolved.
    ChatSubtitleLoaded {
        chat_id: i64,
        result: Result<ChatSubtitle, BackgroundError>,
    },
    /// Chat info (title, status, description) resolved for the info popup.
    ChatInfoLoaded {
        subject: ChatInfoSubject,
        result: Result<ChatInfo, BackgroundError>,
    },
    /// Message info (reactions, viewers, read/edit dates) resolved for the info popup.
    MessageInfoLoaded {
        chat_id: i64,
        message_id: i64,
        result: Result<MessageInfo, BackgroundError>,
    },
    /// Available reactions loaded for the reaction picker popup.
    AvailableReactionsLoaded {
        chat_id: i64,
        message_id: i64,
        result: Result<Vec<AvailableReaction>, BackgroundError>,
    },
    /// The bot answered a pressed callback message button; the text is empty
    /// when the answer has none.
    CallbackQueryAnswered {
        result: Result<String, BackgroundError>,
    },
    /// The chat behind a mention was looked up; `Ok(None)` means nobody holds
    /// `username`.
    MentionResolved {
        username: String,
        result: Result<Option<ChatSummary>, BackgroundError>,
    },
    /// Telegram said whether `message` can be forwarded.
    ForwardabilityChecked {
        message: MessageLocation,
        result: Result<bool, BackgroundError>,
    },
    /// A forwarding into a chat or forum topic ended. `comment_sent` tells
    /// whether its comment went out before a failure.
    MessageForwarded {
        chat_id: i64,
        topic_id: Option<i32>,
        forward: Box<OutgoingForward>,
        comment_sent: bool,
        result: Result<(), BackgroundError>,
    },
    /// The message at `location` was looked up for a message jump to it.
    MessageLocated {
        location: MessageLocation,
        result: Result<FoundMessage, BackgroundError>,
    },
    /// One scope of global search answered `query` with the chats it found.
    ChatsFound {
        query: String,
        scope: ChatScope,
        result: Result<Vec<FoundChat>, BackgroundError>,
    },
    /// The username lookup of global search answered `query`. `username` is
    /// the one the query asks for, without the leading `@`: `None` when it
    /// asks for none, and then nothing was looked up. The chat is `None`
    /// when nobody holds the username.
    UsernameLookedUp {
        query: String,
        username: Option<String>,
        result: Result<Option<FoundChat>, BackgroundError>,
    },
    /// A page of messages was found for `query`, starting at `offset` (empty
    /// for the first page): by the in-chat search of `chat`, or by global
    /// search when `chat` is `None`.
    MessagesFound {
        chat: Option<SearchedChat>,
        query: String,
        offset: String,
        result: Result<FoundMessagesPage, BackgroundError>,
    },
    /// The pinned messages of `chat` were counted.
    PinnedMessageCountLoaded {
        chat: SearchedChat,
        result: Result<u32, BackgroundError>,
    },
    /// A page of the pinned messages of `chat` loaded, starting at `offset`
    /// (empty for the first page).
    PinnedMessagesLoaded {
        chat: SearchedChat,
        offset: String,
        result: Result<FoundMessagesPage, BackgroundError>,
    },
    /// Platform default file opener failed (non-zero exit code).
    /// The orchestrator should display the error as a notification.
    OpenFileFailed { stderr: String },
    /// File was successfully saved to the downloads directory.
    FileSaved { file_id: i32, file_name: String },
    /// File save to downloads directory failed.
    FileSaveFailed { file_id: i32, error: String },
    /// The update check found a release newer than the running RTG.
    UpdateAvailable(AvailableUpdate),
    /// `rtg update` started from the TUI found a newer release and runs its
    /// installer.
    SelfUpdateInstalling { version: String },
    /// `rtg update` started from the TUI ended; an error is the status bar
    /// text that says why nothing was installed.
    SelfUpdateFinished(Result<SelfUpdated, String>),
}

/// Lightweight error type for background task failures.
///
/// Carries only a non-secret error code: the dispatcher maps usecase-level
/// errors into it, so results can be cloned and compared freely.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}")]
pub struct BackgroundError {
    pub code: &'static str,
}

impl BackgroundError {
    pub fn new(code: &'static str) -> Self {
        Self { code }
    }
}
