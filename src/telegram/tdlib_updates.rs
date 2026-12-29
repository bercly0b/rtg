//! Typed TDLib update events.
//!
//! These events are dispatched from the TDLib update loop and can be consumed
//! by the chat updates monitor to trigger UI refreshes and cache warming.

use tdlib_rs::types::Message as TdMessage;

use crate::domain::message::MessageButton;

use super::tdlib_mappers::map_message_buttons;

/// Typed TDLib update events dispatched from the update loop.
///
/// These represent the subset of TDLib updates that are relevant for
/// the RTG UI (chat list, message view, user status).
///
/// Message-carrying variants use `Box` to keep the enum size reasonable
/// since raw TDLib types are large structs.
#[derive(Debug, Clone)]
pub enum TdLibUpdate {
    /// A new chat was discovered by TDLib. Carries the full Chat object
    /// for cache population. Guaranteed to arrive before the chat ID
    /// appears in any TDLib response.
    NewChat { chat: Box<tdlib_rs::types::Chat> },

    /// New message received in a chat. Carries the full raw TDLib message
    /// for mapping to domain types downstream.
    NewMessage {
        chat_id: i64,
        message: Box<TdMessage>,
    },

    /// Message content changed.
    MessageContentChanged { chat_id: i64 },

    /// A message was edited: carries its message buttons after the edit,
    /// none when it has no buttons.
    MessageButtonsChanged {
        chat_id: i64,
        message_id: i64,
        buttons: Vec<Vec<MessageButton>>,
    },

    /// A message was pinned or unpinned.
    MessageIsPinned { chat_id: i64 },

    /// Messages were deleted.
    DeleteMessages { chat_id: i64, message_ids: Vec<i64> },

    /// Chat's last message changed (affects chat list preview).
    ChatLastMessage { chat_id: i64 },

    /// Chat position changed (affects chat list ordering).
    ChatPosition { chat_id: i64 },

    /// `title` is as TDLib gives it: empty for the chat with a deleted account.
    ChatTitle { chat_id: i64, title: String },

    /// Incoming messages were read (affects unread count).
    ChatReadInbox { chat_id: i64 },

    /// Outgoing messages were read (affects read receipts).
    ChatReadOutbox { chat_id: i64 },

    /// User status changed (online/offline).
    UserStatus { user_id: i64 },

    /// A user started or stopped a chat action (typing, recording, etc.).
    ChatAction {
        chat_id: i64,
        sender_user_id: i64,
        sender_name: String,
        action_label: String,
        is_cancel: bool,
    },

    /// Message send succeeded: the message queued as `old_message_id` got
    /// its final ID and date.
    MessageSendSucceeded {
        chat_id: i64,
        old_message_id: i64,
        message_id: i64,
        date: i32,
    },

    /// Telegram refused the message queued as `old_message_id`.
    /// `retry_after` is the wait in seconds a flood limit asks for.
    MessageSendFailed {
        chat_id: i64,
        old_message_id: i64,
        /// The ID the failed message now has.
        message_id: i64,
        code: i32,
        message: String,
        retry_after: f64,
    },

    /// Unread reaction count changed for a chat (affects chat list badge).
    ChatUnreadReactionCount { chat_id: i64 },

    /// Message interaction info changed (reaction counts on a message).
    MessageInteractionInfoChanged {
        chat_id: i64,
        message_id: i64,
        reaction_count: u32,
    },

    /// File download progress or completion update.
    FileUpdated { file: Box<tdlib_rs::types::File> },

    /// Forum topic metadata (name, icon, closed/hidden flags) changed.
    ForumTopicInfoChanged { chat_id: i64, topic_id: i32 },

    /// Forum topic read state / pinned / draft changed. Carries the chat's
    /// unread-topic count recomputed from the topic cache (`None` when the
    /// chat's topics were never seeded) so consumers can patch the chat-list
    /// badge without a full refresh.
    ForumTopicChanged {
        chat_id: i64,
        topic_id: i32,
        unread_topic_count: Option<u32>,
    },

    /// A supergroup-level property changed (e.g. `is_forum` toggled). The
    /// chat list should re-resolve this chat's metadata so the forum flag
    /// becomes current.
    SupergroupMetadataChanged { chat_id: i64 },

    /// The warning mark of some chat may have changed: a chat's action bar
    /// changed, or Telegram set or lifted a user's scam or fake mark.
    WarningMarkChanged,

    /// The list of chat folders changed; also pushed once at startup.
    ChatFolders {
        chat_folders: Vec<tdlib_rs::types::ChatFolderInfo>,
        main_chat_list_position: i32,
    },

    /// The number of unread chats in a chat list changed; also pushed at
    /// startup.
    UnreadChatCount {
        chat_list: tdlib_rs::enums::ChatList,
        unread_count: i32,
    },
}

impl TdLibUpdate {
    /// `resolve_user_name` names the users that user buttons point at.
    pub fn message_edited(
        update: &tdlib_rs::types::UpdateMessageEdited,
        resolve_user_name: impl Fn(i64) -> Option<String>,
    ) -> Self {
        Self::MessageButtonsChanged {
            chat_id: update.chat_id,
            message_id: update.message_id,
            buttons: map_message_buttons(update.reply_markup.as_ref(), resolve_user_name),
        }
    }

    pub fn send_succeeded(update: &tdlib_rs::types::UpdateMessageSendSucceeded) -> Self {
        Self::MessageSendSucceeded {
            chat_id: update.message.chat_id,
            old_message_id: update.old_message_id,
            message_id: update.message.id,
            date: update.message.date,
        }
    }

    pub fn send_failed(update: tdlib_rs::types::UpdateMessageSendFailed) -> Self {
        let retry_after = match update.message.sending_state {
            Some(tdlib_rs::enums::MessageSendingState::Failed(failed)) => failed.retry_after,
            _ => 0.0,
        };
        Self::MessageSendFailed {
            chat_id: update.message.chat_id,
            old_message_id: update.old_message_id,
            message_id: update.message.id,
            code: update.error.code,
            message: update.error.message,
            retry_after,
        }
    }

    /// Returns the chat_id affected by this update, if any.
    #[allow(dead_code, reason = "used only by tests")]
    pub fn chat_id(&self) -> Option<i64> {
        match self {
            TdLibUpdate::NewChat { chat } => Some(chat.id),
            TdLibUpdate::NewMessage { chat_id, .. }
            | TdLibUpdate::MessageContentChanged { chat_id }
            | TdLibUpdate::MessageButtonsChanged { chat_id, .. }
            | TdLibUpdate::MessageIsPinned { chat_id }
            | TdLibUpdate::DeleteMessages { chat_id, .. }
            | TdLibUpdate::ChatLastMessage { chat_id }
            | TdLibUpdate::ChatPosition { chat_id }
            | TdLibUpdate::ChatTitle { chat_id, .. }
            | TdLibUpdate::ChatReadInbox { chat_id }
            | TdLibUpdate::ChatReadOutbox { chat_id }
            | TdLibUpdate::MessageSendSucceeded { chat_id, .. }
            | TdLibUpdate::MessageSendFailed { chat_id, .. }
            | TdLibUpdate::ChatUnreadReactionCount { chat_id }
            | TdLibUpdate::MessageInteractionInfoChanged { chat_id, .. } => Some(*chat_id),
            TdLibUpdate::ChatAction { chat_id, .. } => Some(*chat_id),
            TdLibUpdate::ForumTopicInfoChanged { chat_id, .. }
            | TdLibUpdate::ForumTopicChanged { chat_id, .. }
            | TdLibUpdate::SupergroupMetadataChanged { chat_id } => Some(*chat_id),
            TdLibUpdate::UserStatus { .. }
            | TdLibUpdate::FileUpdated { .. }
            | TdLibUpdate::WarningMarkChanged
            | TdLibUpdate::ChatFolders { .. }
            | TdLibUpdate::UnreadChatCount { .. } => None,
        }
    }

    /// Returns the kind of update for logging.
    pub fn kind(&self) -> &'static str {
        match self {
            TdLibUpdate::NewChat { .. } => "new_chat",
            TdLibUpdate::NewMessage { .. } => "new_message",
            TdLibUpdate::MessageContentChanged { .. } => "message_content",
            TdLibUpdate::MessageButtonsChanged { .. } => "message_buttons",
            TdLibUpdate::MessageIsPinned { .. } => "message_is_pinned",
            TdLibUpdate::DeleteMessages { .. } => "delete_messages",
            TdLibUpdate::ChatLastMessage { .. } => "chat_last_message",
            TdLibUpdate::ChatPosition { .. } => "chat_position",
            TdLibUpdate::ChatTitle { .. } => "chat_title",
            TdLibUpdate::ChatReadInbox { .. } => "chat_read_inbox",
            TdLibUpdate::ChatReadOutbox { .. } => "chat_read_outbox",
            TdLibUpdate::UserStatus { .. } => "user_status",
            TdLibUpdate::MessageSendSucceeded { .. } => "message_send_succeeded",
            TdLibUpdate::MessageSendFailed { .. } => "message_send_failed",
            TdLibUpdate::ChatUnreadReactionCount { .. } => "chat_unread_reaction_count",
            TdLibUpdate::MessageInteractionInfoChanged { .. } => "message_interaction_info_changed",
            TdLibUpdate::ChatAction { .. } => "chat_action",
            TdLibUpdate::FileUpdated { .. } => "file_updated",
            TdLibUpdate::ForumTopicInfoChanged { .. } => "forum_topic_info",
            TdLibUpdate::ForumTopicChanged { .. } => "forum_topic",
            TdLibUpdate::SupergroupMetadataChanged { .. } => "supergroup_metadata",
            TdLibUpdate::WarningMarkChanged => "warning_mark",
            TdLibUpdate::ChatFolders { .. } => "chat_folders",
            TdLibUpdate::UnreadChatCount { .. } => "unread_chat_count",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tdlib_rs::enums::MessageContent;

    fn make_test_td_message(chat_id: i64) -> TdMessage {
        use tdlib_rs::enums::MessageSender;
        TdMessage {
            id: 1,
            sender_id: MessageSender::User(tdlib_rs::types::MessageSenderUser { user_id: 1 }),
            chat_id,
            sending_state: None,
            scheduling_state: None,
            is_outgoing: false,
            is_pinned: false,
            is_from_offline: false,
            can_be_saved: true,
            has_timestamped_media: false,
            is_channel_post: false,
            is_paid_star_suggested_post: false,
            is_paid_ton_suggested_post: false,
            contains_unread_mention: false,
            date: 1609459200,
            edit_date: 0,
            forward_info: None,
            import_info: None,
            interaction_info: None,
            unread_reactions: vec![],
            fact_check: None,
            suggested_post_info: None,
            reply_to: None,
            topic_id: None,
            self_destruct_type: None,
            self_destruct_in: 0.0,
            auto_delete_in: 0.0,
            via_bot_user_id: 0,
            sender_business_bot_user_id: 0,
            sender_boost_count: 0,
            paid_message_star_count: 0,
            author_signature: String::new(),
            media_album_id: 0,
            effect_id: 0,
            restriction_info: None,
            summary_language_code: String::new(),
            content: MessageContent::MessageText(tdlib_rs::types::MessageText {
                text: tdlib_rs::types::FormattedText {
                    text: "test".to_owned(),
                    entities: vec![],
                },
                link_preview: None,
                link_preview_options: None,
            }),
            reply_markup: None,
        }
    }

    #[test]
    fn new_message_has_chat_id() {
        let update = TdLibUpdate::NewMessage {
            chat_id: 123,
            message: Box::new(make_test_td_message(123)),
        };
        assert_eq!(update.chat_id(), Some(123));
        assert_eq!(update.kind(), "new_message");
    }

    #[test]
    fn user_status_has_no_chat_id() {
        let update = TdLibUpdate::UserStatus { user_id: 456 };
        assert_eq!(update.chat_id(), None);
        assert_eq!(update.kind(), "user_status");
    }

    #[test]
    fn message_send_succeeded_has_chat_id() {
        let update = TdLibUpdate::MessageSendSucceeded {
            chat_id: 789,
            old_message_id: 1,
            message_id: 2,
            date: 0,
        };
        assert_eq!(update.chat_id(), Some(789));
        assert_eq!(update.kind(), "message_send_succeeded");
    }

    #[test]
    fn delete_messages_has_chat_id() {
        let update = TdLibUpdate::DeleteMessages {
            chat_id: 42,
            message_ids: vec![1, 2, 3],
        };
        assert_eq!(update.chat_id(), Some(42));
        assert_eq!(update.kind(), "delete_messages");
    }

    #[test]
    fn edited_message_gives_its_new_buttons() {
        use crate::domain::message::{ButtonAction, MessageButton};
        use tdlib_rs::enums::{ButtonStyle, InlineKeyboardButtonType, ReplyMarkup};
        use tdlib_rs::types::{
            InlineKeyboardButton, InlineKeyboardButtonTypeUser, ReplyMarkupInlineKeyboard,
            UpdateMessageEdited,
        };

        let edited = |reply_markup| UpdateMessageEdited {
            chat_id: 42,
            message_id: 7,
            edit_date: 1,
            reply_markup,
        };
        let keyboard = ReplyMarkup::InlineKeyboard(ReplyMarkupInlineKeyboard {
            rows: vec![vec![InlineKeyboardButton {
                text: "Author".to_owned(),
                icon_custom_emoji_id: 0,
                style: ButtonStyle::Default,
                r#type: InlineKeyboardButtonType::User(InlineKeyboardButtonTypeUser { user_id: 5 }),
            }]],
        });
        let buttons_of = |update| match update {
            TdLibUpdate::MessageButtonsChanged {
                chat_id: 42,
                message_id: 7,
                buttons,
            } => buttons,
            other => panic!("expected MessageButtonsChanged, got: {other:?}"),
        };
        let resolve = |user_id| (user_id == 5).then(|| "Alice".to_owned());

        let with_buttons = TdLibUpdate::message_edited(&edited(Some(keyboard)), resolve);
        let without_buttons = TdLibUpdate::message_edited(&edited(None), resolve);

        assert_eq!(with_buttons.kind(), "message_buttons");
        assert_eq!(
            buttons_of(with_buttons),
            vec![vec![MessageButton {
                label: "Author".to_owned(),
                action: ButtonAction::User {
                    user_id: 5,
                    name: "Alice".to_owned(),
                },
            }]]
        );
        assert!(buttons_of(without_buttons).is_empty());
    }

    #[test]
    fn new_chat_has_chat_id() {
        let chat = super::super::tdlib_cache::tests::make_test_chat(77, "Test");
        let update = TdLibUpdate::NewChat {
            chat: Box::new(chat),
        };
        assert_eq!(update.chat_id(), Some(77));
        assert_eq!(update.kind(), "new_chat");
    }
}
