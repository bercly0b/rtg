use super::{Action, HelpEntry, HelpGroup, KeyContext, Keymap};

/// Every action belongs to exactly one hotkey group. The help popup lists
/// groups and their actions in this order, whatever the bindings are.
pub(super) const HOTKEY_GROUPS: &[(&str, &[Action])] = &[
    (
        "Navigation",
        &[
            Action::SelectNextChat,
            Action::SelectPreviousChat,
            Action::SelectFirstChat,
            Action::OpenChat,
            Action::ScrollNextMessage,
            Action::ScrollPreviousMessage,
            Action::ScrollToLastMessage,
            Action::JumpToReplyOrForward,
            Action::InChatSearch,
            Action::ShowPinnedMessages,
            Action::BackToChatList,
            Action::SelectNextTopic,
            Action::SelectPreviousTopic,
            Action::SelectFirstTopic,
            Action::OpenForumTopic,
            Action::BackFromForum,
        ],
    ),
    (
        "Chat lists",
        &[
            Action::QuickSearch,
            Action::GlobalSearch,
            Action::ShowChatFolders,
            Action::RefreshChatList,
        ],
    ),
    ("Topics", &[Action::ReloadForumTopics]),
    (
        "Chat",
        &[
            Action::MarkChatAsRead,
            Action::ToggleChatArchive,
            Action::ShowChatInfo,
        ],
    ),
    (
        "Writing",
        &[
            Action::EnterMessageInput,
            Action::ReplyToMessage,
            Action::EditMessage,
            Action::AttachFile,
            Action::RecordVoice,
        ],
    ),
    (
        "Message",
        &[
            Action::OpenMessage,
            Action::OpenLink,
            Action::CopyMessage,
            Action::ForwardMessage,
            Action::AddReaction,
            Action::ShowMessageButtons,
            Action::ShowMessageInfo,
            Action::DeleteMessage,
        ],
    ),
    ("Files", &[Action::DownloadFile, Action::SaveFile]),
    (
        "General",
        &[
            Action::ShowHelp,
            Action::ToggleLayout,
            Action::InstallUpdate,
            Action::Quit,
        ],
    ),
];

impl Keymap {
    pub fn help_groups(&self, context: KeyContext) -> Vec<HelpGroup> {
        HOTKEY_GROUPS
            .iter()
            .filter_map(|&(title, actions)| {
                let entries: Vec<HelpEntry> = actions
                    .iter()
                    .filter_map(|&action| self.help_entry(action, context))
                    .collect();
                (!entries.is_empty()).then_some(HelpGroup { title, entries })
            })
            .collect()
    }

    fn help_entry(&self, action: Action, context: KeyContext) -> Option<HelpEntry> {
        self.key_label(action, context).map(|key_label| HelpEntry {
            key_label,
            action_name: action.display_name().to_owned(),
        })
    }

    /// The keys bound to `action` in `context`, as the help popup shows
    /// them; `None` when no key is.
    pub fn key_label(&self, action: Action, context: KeyContext) -> Option<String> {
        let labels: Vec<String> = self
            .bindings
            .iter()
            .filter(|b| {
                b.action == action && (b.context == context || b.context == KeyContext::Global)
            })
            .map(|b| b.pattern.display_label())
            .collect();

        (!labels.is_empty()).then(|| labels.join(" / "))
    }
}
