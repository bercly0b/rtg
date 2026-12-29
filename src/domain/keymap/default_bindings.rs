use super::{Action, KeyBinding, KeyContext, KeyPattern};

pub(super) fn default_bindings() -> Vec<KeyBinding> {
    vec![
        // ── ChatList ──
        KeyBinding {
            pattern: KeyPattern::single("j"),
            action: Action::SelectNextChat,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("k"),
            action: Action::SelectPreviousChat,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("enter"),
            action: Action::OpenChat,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("l"),
            action: Action::OpenChat,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("R"),
            action: Action::RefreshChatList,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("r"),
            action: Action::MarkChatAsRead,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("I"),
            action: Action::ShowChatInfo,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("/"),
            action: Action::QuickSearch,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("s"),
            action: Action::GlobalSearch,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::sequence(vec!["g", "g"]),
            action: Action::SelectFirstChat,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("f"),
            action: Action::ShowChatFolders,
            context: KeyContext::ChatList,
        },
        KeyBinding {
            pattern: KeyPattern::single("A"),
            action: Action::ToggleChatArchive,
            context: KeyContext::ChatList,
        },
        // ── ForumTopicList ──
        KeyBinding {
            pattern: KeyPattern::single("j"),
            action: Action::SelectNextTopic,
            context: KeyContext::ForumTopicList,
        },
        KeyBinding {
            pattern: KeyPattern::single("k"),
            action: Action::SelectPreviousTopic,
            context: KeyContext::ForumTopicList,
        },
        KeyBinding {
            pattern: KeyPattern::single("enter"),
            action: Action::OpenForumTopic,
            context: KeyContext::ForumTopicList,
        },
        KeyBinding {
            pattern: KeyPattern::single("l"),
            action: Action::OpenForumTopic,
            context: KeyContext::ForumTopicList,
        },
        KeyBinding {
            pattern: KeyPattern::single("h"),
            action: Action::BackFromForum,
            context: KeyContext::ForumTopicList,
        },
        KeyBinding {
            pattern: KeyPattern::sequence(vec!["g", "g"]),
            action: Action::SelectFirstTopic,
            context: KeyContext::ForumTopicList,
        },
        KeyBinding {
            pattern: KeyPattern::single("R"),
            action: Action::ReloadForumTopics,
            context: KeyContext::ForumTopicList,
        },
        // ── Messages ──
        KeyBinding {
            pattern: KeyPattern::single("G"),
            action: Action::ScrollToLastMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::sequence(vec!["g", "d"]),
            action: Action::JumpToReplyOrForward,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("s"),
            action: Action::InChatSearch,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("P"),
            action: Action::ShowPinnedMessages,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("j"),
            action: Action::ScrollNextMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("k"),
            action: Action::ScrollPreviousMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("h"),
            action: Action::BackToChatList,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("esc"),
            action: Action::BackToChatList,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("i"),
            action: Action::EnterMessageInput,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("r"),
            action: Action::ReplyToMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("e"),
            action: Action::EditMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("f"),
            action: Action::ForwardMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("y"),
            action: Action::CopyMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::sequence(vec!["d", "d"]),
            action: Action::DeleteMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("l"),
            action: Action::OpenMessage,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("o"),
            action: Action::OpenLink,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("v"),
            action: Action::RecordVoice,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("A"),
            action: Action::AttachFile,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("I"),
            action: Action::ShowChatInfo,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("m"),
            action: Action::ShowMessageInfo,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("D"),
            action: Action::DownloadFile,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("S"),
            action: Action::SaveFile,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("R"),
            action: Action::AddReaction,
            context: KeyContext::Messages,
        },
        KeyBinding {
            pattern: KeyPattern::single("b"),
            action: Action::ShowMessageButtons,
            context: KeyContext::Messages,
        },
        // ── Global ──
        KeyBinding {
            pattern: KeyPattern::single("q"),
            action: Action::Quit,
            context: KeyContext::Global,
        },
        KeyBinding {
            pattern: KeyPattern::single("?"),
            action: Action::ShowHelp,
            context: KeyContext::Global,
        },
        KeyBinding {
            pattern: KeyPattern::single("L"),
            action: Action::ToggleLayout,
            context: KeyContext::Global,
        },
        KeyBinding {
            pattern: KeyPattern::single("U"),
            action: Action::InstallUpdate,
            context: KeyContext::Global,
        },
    ]
}
