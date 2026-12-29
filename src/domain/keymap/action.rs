#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    strum::EnumIter,
    strum::IntoStaticStr,
    strum::EnumString,
)]
#[strum(serialize_all = "snake_case")]
pub enum Action {
    // ChatList
    SelectNextChat,
    SelectPreviousChat,
    OpenChat,
    RefreshChatList,
    MarkChatAsRead,
    ShowChatInfo,
    QuickSearch,
    GlobalSearch,
    SelectFirstChat,
    ShowChatFolders,
    ToggleChatArchive,
    // ForumTopicList
    SelectNextTopic,
    SelectPreviousTopic,
    SelectFirstTopic,
    OpenForumTopic,
    BackFromForum,
    ReloadForumTopics,
    // Messages
    #[strum(serialize = "scroll_to_next_message")]
    ScrollNextMessage,
    #[strum(serialize = "scroll_to_previous_message")]
    ScrollPreviousMessage,
    BackToChatList,
    EnterMessageInput,
    ReplyToMessage,
    EditMessage,
    ForwardMessage,
    #[strum(serialize = "copy_message_to_clipboard")]
    CopyMessage,
    DeleteMessage,
    OpenMessage,
    #[strum(to_string = "open_link_or_mention", serialize = "open_link_in_browser")]
    OpenLink,
    #[strum(serialize = "record_voice_message")]
    RecordVoice,
    AttachFile,
    ShowMessageInfo,
    AddReaction,
    ShowMessageButtons,
    DownloadFile,
    #[strum(serialize = "save_file_to_downloads")]
    SaveFile,
    ScrollToLastMessage,
    JumpToReplyOrForward,
    InChatSearch,
    ShowPinnedMessages,
    // Global
    Quit,
    ShowHelp,
    ToggleLayout,
    InstallUpdate,
}

impl Action {
    pub fn permits_multiplier(&self) -> bool {
        matches!(
            self,
            Action::ScrollNextMessage
                | Action::ScrollPreviousMessage
                | Action::SelectNextChat
                | Action::SelectPreviousChat
                | Action::SelectNextTopic
                | Action::SelectPreviousTopic
        )
    }
    pub fn display_name(self) -> &'static str {
        self.into()
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::try_from(name).ok()
    }
}
