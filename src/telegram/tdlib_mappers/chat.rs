use tdlib_rs::enums::ChatActionBar;
use tdlib_rs::enums::ChatList as TdChatList;
use tdlib_rs::enums::ChatType as TdChatType;
use tdlib_rs::types::Chat as TdChat;
use tdlib_rs::types::VerificationStatus;

use crate::domain::chat::{ChatSummary, ChatType, OutgoingReadStatus, WarningMark};

use super::extract_message_preview;

/// Maps a TDLib Chat to a domain ChatSummary.
///
/// `list` is the chat list the chat was fetched for: a chat's pin state is
/// per list, so `is_pinned` reflects its position in `list` only.
///
/// This requires the full `Chat` object from TDLib. For sender name resolution
/// in group chats, an optional user lookup function can be provided.
///
/// `is_forum` must be supplied by the caller — TDLib stores this flag on the
/// associated `Supergroup`, not on the chat itself, so the caller is expected
/// to look it up via `TdLibCache::get_supergroup` for supergroup chats and
/// pass `false` otherwise.
pub fn map_chat_to_summary(
    chat: &TdChat,
    list: &TdChatList,
    sender_name: Option<String>,
    is_sender_online: Option<bool>,
    is_bot: bool,
    is_forum: bool,
    warning_mark: Option<WarningMark>,
) -> ChatSummary {
    let chat_type = map_chat_type(&chat.r#type);
    let is_pinned = chat
        .positions
        .iter()
        .any(|pos| &pos.list == list && pos.is_pinned);
    let is_archived = chat
        .positions
        .iter()
        .any(|pos| pos.list == TdChatList::Archive);

    let (last_message_preview, last_message_unix_ms, outgoing_status, last_message_id) =
        extract_last_message_info(chat);

    // For private chats, is_online comes from the user's status
    // For groups/channels, is_online is None
    let is_online = match chat_type {
        ChatType::Private | ChatType::Secret => is_sender_online,
        _ => None,
    };

    ChatSummary {
        chat_id: chat.id,
        title: chat_display_title(chat),
        unread_count: chat.unread_count.max(0) as u32,
        last_message_preview,
        last_message_unix_ms,
        is_pinned,
        is_archived,
        chat_type,
        last_message_sender: match chat_type {
            ChatType::Group | ChatType::Channel => sender_name,
            ChatType::Private | ChatType::Secret => None, // Don't show sender name in private chats
        },
        is_online,
        is_bot,
        outgoing_status,
        last_message_id,
        unread_reaction_count: chat.unread_reaction_count.max(0) as u32,
        is_forum,
        unread_topic_count: None,
        warning_mark,
    }
}

/// Picks the warning mark of a chat.
///
/// `verification` is the verification status of the chat's user, supergroup
/// or channel. A stranger is told by the `chatActionBarReportAddBlock` action
/// bar, which TDLib keeps only on private and secret chats.
pub fn map_warning_mark(
    chat: &TdChat,
    verification: Option<&VerificationStatus>,
) -> Option<WarningMark> {
    if verification.is_some_and(|status| status.is_scam) {
        Some(WarningMark::Scam)
    } else if verification.is_some_and(|status| status.is_fake) {
        Some(WarningMark::Fake)
    } else if matches!(chat.action_bar, Some(ChatActionBar::ReportAddBlock(_))) {
        Some(WarningMark::Stranger)
    } else {
        None
    }
}

/// The title a chat is shown under: TDLib gives an empty one to the chat
/// with a deleted account.
pub fn chat_display_title(chat: &TdChat) -> String {
    if chat.title.trim().is_empty() {
        "Deleted".to_owned()
    } else {
        chat.title.clone()
    }
}

/// Maps TDLib ChatType to domain ChatType.
pub fn map_chat_type(td_type: &TdChatType) -> ChatType {
    match td_type {
        TdChatType::Private(_) => ChatType::Private,
        TdChatType::Secret(_) => ChatType::Secret,
        TdChatType::BasicGroup(_) => ChatType::Group,
        TdChatType::Supergroup(sg) => {
            if sg.is_channel {
                ChatType::Channel
            } else {
                ChatType::Group
            }
        }
    }
}

/// Extracts last message info from a TDLib Chat.
///
/// Returns (preview_text, timestamp_ms, outgoing_status, last_message_id).
fn extract_last_message_info(
    chat: &TdChat,
) -> (Option<String>, Option<i64>, OutgoingReadStatus, Option<i64>) {
    let Some(ref msg) = chat.last_message else {
        return (None, None, OutgoingReadStatus::default(), None);
    };

    let preview = extract_message_preview(&msg.content);
    let timestamp_ms = i64::from(msg.date) * 1000;

    let outgoing_status = if msg.is_outgoing {
        // Message is read if its ID is <= last_read_outbox_message_id
        OutgoingReadStatus::Outgoing {
            is_read: msg.id <= chat.last_read_outbox_message_id,
        }
    } else {
        OutgoingReadStatus::NotOutgoing
    };

    (preview, Some(timestamp_ms), outgoing_status, Some(msg.id))
}
