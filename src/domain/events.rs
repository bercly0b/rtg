/// Generic over the background task result `B`: those results belong to
/// `usecases` (see `usecases::contracts::AppEvent`), which the domain must
/// not depend on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEvent<B> {
    Tick,
    QuitRequested,
    InputKey(KeyInput),
    ConnectivityChanged(ConnectivityStatus),
    ChatUpdateReceived {
        updates: Vec<ChatUpdate>,
    },
    /// All background task results that accumulated since the last event,
    /// in completion order.
    BackgroundTasksCompleted(Vec<B>),
    /// A line of output from a running external command (e.g. ffmpeg).
    ///
    /// `replace_last=true` means the line came from a carriage-return update
    /// and should replace the previously displayed line (progress-style output).
    CommandOutputLine {
        text: String,
        replace_last: bool,
    },
    /// The external command process has exited.
    CommandExited {
        success: bool,
    },
    /// The external editor opened from the message input has closed.
    ExternalEditorFinished(ExternalEditorOutcome),
}

/// How a session in the external editor ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExternalEditorOutcome {
    /// The editor exited successfully; carries the text of the file it edited.
    Saved(String),
    /// The editor exited with a failure status (`:cq` in vim): the user
    /// backed out.
    Cancelled,
    /// The editor `command` could not be started.
    FailedToStart { command: String },
}

/// A granular update from Telegram about a specific chat.
///
/// Produced by the chat updates monitor from TDLib push updates.
/// Carries enough data for the orchestrator to warm the message cache
/// without dispatching additional TDLib calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatUpdate {
    /// A new message arrived in a chat.
    NewMessage {
        chat_id: i64,
        message: Box<super::message::Message>,
    },
    /// Messages were deleted from a chat.
    MessagesDeleted { chat_id: i64, message_ids: Vec<i64> },
    /// Chat metadata changed (last message, position, read state, etc.).
    /// The orchestrator should refresh the chat list.
    ChatMetadataChanged { chat_id: i64 },
    /// `title` is the title the chat is now shown under.
    ChatTitleChanged { chat_id: i64, title: String },
    /// Telegram refused a message of the chat that TDLib had queued;
    /// `reason` is Telegram's error message.
    MessageSendFailed { chat_id: i64, reason: String },
    /// Reaction count changed on a specific message.
    MessageReactionsChanged {
        chat_id: i64,
        message_id: i64,
        reaction_count: u32,
    },
    /// The bot replaced the message buttons of a message; none are left when
    /// `buttons` is empty.
    MessageButtonsChanged {
        chat_id: i64,
        message_id: i64,
        buttons: Vec<Vec<super::message::MessageButton>>,
    },
    /// A message of the chat was pinned or unpinned.
    PinnedMessagesChanged { chat_id: i64 },
    /// User online/offline status changed.
    /// The orchestrator should update the open chat subtitle if it belongs to this user.
    UserStatusChanged { user_id: i64 },
    /// The warning mark of some chat may have changed.
    /// The orchestrator should refresh the chat list.
    WarningMarkChanged,
    /// A user started or stopped a chat action (typing, recording, etc.).
    ChatActionChanged {
        chat_id: i64,
        sender_user_id: i64,
        sender_name: String,
        action_label: String,
        is_cancel: bool,
    },
    /// File download or upload progress, or completion update from TDLib.
    /// `local_path` is set only once the download has completed.
    /// `downloaded_size` is the running byte count used for the download speed.
    FileUpdated {
        file_id: i32,
        size: u64,
        downloaded_size: u64,
        local_path: Option<String>,
        download_status: super::message::DownloadStatus,
        /// How much of the file is uploaded; `None` unless an upload is running.
        upload_progress_percent: Option<u8>,
    },
    /// A forum topic's metadata or unread state changed. The orchestrator
    /// should refresh the topic list when this matches the open forum.
    /// `unread_topic_count` carries the chat's recomputed unread-topic count
    /// for the chat-list badge (`None` when unknown — e.g. metadata-only
    /// updates or a not-yet-seeded topic cache).
    ForumTopicChanged {
        chat_id: i64,
        topic_id: i32,
        unread_topic_count: Option<u32>,
    },
    /// The list of the user's chat folders changed (TDLib also pushes it once
    /// at startup).
    ChatFoldersChanged {
        folders: super::chat_folder::ChatFolders,
    },
    /// The number of chats with unread messages in a chat list changed (TDLib
    /// also pushes it at startup).
    UnreadChatCountChanged {
        list: super::chat_folder::ChatListKind,
        unread_count: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectivityStatus {
    Connected,
    Connecting,
    Updating,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInput {
    pub key: String,
    pub ctrl: bool,
}

impl KeyInput {
    pub fn new(key: impl Into<String>, ctrl: bool) -> Self {
        Self {
            key: key.into(),
            ctrl,
        }
    }
}

/// Events produced by a running external command (e.g. ffmpeg).
///
/// Defined in the domain layer so both usecases and ui can reference it
/// without creating circular dependencies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandEvent {
    /// A line of combined stdout/stderr output.
    ///
    /// `replace_last=true` means the line terminated with `\r` and should
    /// replace the previously displayed line.
    OutputLine { text: String, replace_last: bool },
    /// The process has exited.
    Exited { success: bool },
}
