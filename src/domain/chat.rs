/// Type of chat for UI rendering purposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatType {
    /// Private 1-to-1 conversation with a user.
    #[default]
    Private,
    /// Secret chat: a private conversation that only this device holds.
    Secret,
    /// Group chat (small group or megagroup).
    Group,
    /// Broadcast channel.
    Channel,
}

/// Information about the last outgoing message's read status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutgoingReadStatus {
    /// The last message was not sent by the current user.
    #[default]
    NotOutgoing,
    /// The last message was sent by the current user.
    Outgoing {
        /// Whether the message was read by the recipient.
        is_read: bool,
    },
}

/// The warning mark of a chat's row in the chat list.
///
/// A chat carries at most one: variants are declared from the strongest
/// to the weakest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningMark {
    /// Telegram marked the chat as scam.
    Scam,
    /// Telegram marked the chat as fake.
    Fake,
    /// The chat is with a stranger.
    Stranger,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatSummary {
    pub chat_id: i64,
    pub title: String,
    pub unread_count: u32,
    pub last_message_preview: Option<String>,
    pub last_message_unix_ms: Option<i64>,
    pub is_pinned: bool,
    /// `true` if the chat is in the archive rather than the main list.
    pub is_archived: bool,
    /// Type of chat (Private, Group, Channel).
    pub chat_type: ChatType,
    /// Name of the sender of the last message (for group chats).
    pub last_message_sender: Option<String>,
    /// Whether the chat partner is online (only for private chats).
    pub is_online: Option<bool>,
    /// Whether the chat partner is a bot (only for private chats).
    pub is_bot: bool,
    /// Read status of the last outgoing message.
    pub outgoing_status: OutgoingReadStatus,
    /// ID of the last message in the chat (used for mark-as-read).
    pub last_message_id: Option<i64>,
    /// Number of unread reactions on own messages in this chat.
    pub unread_reaction_count: u32,
    /// `true` if this chat is a supergroup forum (topics enabled).
    ///
    /// Forum chats are rendered as a topic list instead of a flat message
    /// thread — see `ForumTopicListState`. Always `false` for non-supergroup
    /// chats.
    pub is_forum: bool,
    /// Number of forum topics that have unread messages.
    ///
    /// `Some` only for forum chats whose topic list has been resolved via
    /// `getForumTopics`; `None` for non-forums and forums not yet counted. The
    /// chat-list badge shows this for forums instead of [`Self::unread_count`],
    /// matching the official client: TDLib's chat-level `unread_count` counts
    /// messages across all topics and is not decremented on per-topic reads, so
    /// it is unreliable for forums (both wrong unit and stale).
    pub unread_topic_count: Option<u32>,
    pub warning_mark: Option<WarningMark>,
}
