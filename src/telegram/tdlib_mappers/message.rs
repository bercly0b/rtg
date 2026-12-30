use tdlib_rs::enums::{MessageContent, MessageSender, MessageSendingState};
use tdlib_rs::types::Message as TdMessage;

use crate::domain::message::{
    self as domain, ForwardInfo, Message, MessageLocation, MessageStatus, ReplyInfo,
};

use super::buttons::map_message_buttons;
use super::file_info::{extract_call_info, extract_file_info};
use super::message_content::{extract_message_media, extract_message_text};
use super::text_links::extract_content_links;

/// Maps a TDLib Message to a domain Message.
///
/// Requires the sender name to be resolved externally (via get_user or chat title).
/// Reply info is also resolved externally via resolver closures.
/// `resolve_user_name` resolves user IDs to display names for service messages.
pub fn map_tdlib_message_to_domain(
    msg: &TdMessage,
    sender_name: String,
    reply_to: Option<ReplyInfo>,
    forward_info: Option<ForwardInfo>,
    resolve_user_name: impl Fn(i64) -> Option<String>,
) -> Message {
    let is_service = is_service_content(&msg.content);
    let text = extract_self_membership_text(msg)
        .unwrap_or_else(|| extract_message_text(&msg.content, &resolve_user_name));
    let media = extract_message_media(&msg.content);
    let file_info = extract_file_info(&msg.content);
    let call_info = extract_call_info(&msg.content);
    let links = extract_content_links(&msg.content);
    let timestamp_ms = i64::from(msg.date) * 1000;
    let reaction_count = extract_total_reaction_count(msg);

    Message {
        buttons: map_message_buttons(msg.reply_markup.as_ref(), &resolve_user_name),
        id: msg.id,
        sender: Some(map_message_sender(&msg.sender_id)),
        sender_name,
        text,
        timestamp_ms,
        is_outgoing: msg.is_outgoing,
        media,
        status: map_message_status(msg),
        file_info,
        call_info,
        reply_to,
        forward_info,
        reaction_count,
        links,
        is_edited: msg.edit_date > 0,
        is_service,
    }
}

fn map_message_sender(sender: &MessageSender) -> domain::MessageSender {
    match sender {
        MessageSender::User(user) => domain::MessageSender::User(user.user_id),
        MessageSender::Chat(chat) => domain::MessageSender::Chat(chat.chat_id),
    }
}

/// A message TDLib has queued but not sent yet (say, while its file uploads)
/// is still being sent.
fn map_message_status(msg: &TdMessage) -> MessageStatus {
    match msg.sending_state {
        Some(MessageSendingState::Pending(_)) => MessageStatus::Sending,
        Some(MessageSendingState::Failed(_)) => MessageStatus::NotSent,
        None => MessageStatus::Delivered,
    }
}

/// Telegram reports a user joining or leaving a group on their own as the
/// user adding or removing themselves; official clients word it as
/// "joined"/"left" instead of "X added X".
fn extract_self_membership_text(msg: &TdMessage) -> Option<String> {
    let MessageSender::User(sender) = &msg.sender_id else {
        return None;
    };
    match &msg.content {
        MessageContent::MessageChatAddMembers(m) if m.member_user_ids == [sender.user_id] => {
            Some("joined the group".to_owned())
        }
        MessageContent::MessageChatDeleteMember(m) if m.user_id == sender.user_id => {
            Some("left the group".to_owned())
        }
        _ => None,
    }
}

fn is_service_content(content: &MessageContent) -> bool {
    matches!(
        content,
        MessageContent::MessageChatAddMembers(_)
            | MessageContent::MessageChatJoinByLink
            | MessageContent::MessageChatJoinByRequest
            | MessageContent::MessageChatDeleteMember(_)
            | MessageContent::MessageChatChangeTitle(_)
            | MessageContent::MessageChatChangePhoto(_)
            | MessageContent::MessageChatDeletePhoto
            | MessageContent::MessagePinMessage(_)
            | MessageContent::MessageBasicGroupChatCreate(_)
            | MessageContent::MessageSupergroupChatCreate(_)
            | MessageContent::MessageChatUpgradeTo(_)
            | MessageContent::MessageChatUpgradeFrom(_)
            | MessageContent::MessageChatOwnerLeft(_)
            | MessageContent::MessageChatOwnerChanged(_)
            | MessageContent::MessageChatSetBackground(_)
            | MessageContent::MessageChatSetTheme(_)
            | MessageContent::MessageChatSetMessageAutoDeleteTime(_)
            | MessageContent::MessageChatBoost(_)
            | MessageContent::MessageScreenshotTaken
            | MessageContent::MessageCustomServiceAction(_)
            | MessageContent::MessageVideoChatScheduled(_)
            | MessageContent::MessageVideoChatStarted(_)
            | MessageContent::MessageVideoChatEnded(_)
            | MessageContent::MessageInviteVideoChatParticipants(_)
            | MessageContent::MessageForumTopicCreated(_)
            | MessageContent::MessageForumTopicEdited(_)
            | MessageContent::MessageForumTopicIsClosedToggled(_)
            | MessageContent::MessageForumTopicIsHiddenToggled(_)
    )
}

/// Sums `total_count` across all reaction types from interaction info.
pub fn sum_reaction_counts(
    interaction_info: Option<&tdlib_rs::types::MessageInteractionInfo>,
) -> u32 {
    interaction_info
        .and_then(|info| info.reactions.as_ref())
        .map(|reactions| {
            reactions
                .reactions
                .iter()
                .map(|r| r.total_count.max(0) as u32)
                .sum()
        })
        .unwrap_or(0)
}

fn extract_total_reaction_count(msg: &TdMessage) -> u32 {
    sum_reaction_counts(msg.interaction_info.as_ref())
}

/// Extracts reply information from a TDLib Message.
///
/// Handles `MessageReplyTo::Message` variant, extracting sender name from
/// `origin` and text from `content`. Story replies are ignored.
///
/// `resolve_user_name` resolves a user ID to a display name via cache lookup.
/// `resolve_chat_title` resolves a chat ID to a chat title via cache lookup.
pub fn extract_reply_info(
    msg: &TdMessage,
    resolve_user_name: impl Fn(i64) -> Option<String>,
    resolve_chat_title: impl Fn(i64) -> Option<String>,
    my_user_id: Option<i64>,
) -> Option<ReplyInfo> {
    use tdlib_rs::enums::{MessageOrigin, MessageReplyTo};

    let reply_to = msg.reply_to.as_ref()?;

    let MessageReplyTo::Message(info) = reply_to else {
        return None;
    };

    let (sender_name, is_outgoing) = match info.origin.as_ref() {
        Some(MessageOrigin::User(u)) => {
            let outgoing = my_user_id.is_some_and(|me| me == u.sender_user_id);
            let name = if outgoing {
                "You".to_owned()
            } else {
                resolve_user_name(u.sender_user_id)
                    .unwrap_or_else(|| format!("User#{}", u.sender_user_id))
            };
            (name, outgoing)
        }
        Some(MessageOrigin::Chat(c)) => {
            let name =
                resolve_chat_title(c.sender_chat_id).unwrap_or_else(|| c.author_signature.clone());
            (name, false)
        }
        Some(MessageOrigin::HiddenUser(h)) => (h.sender_name.clone(), false),
        Some(MessageOrigin::Channel(ch)) => {
            let name =
                resolve_chat_title(ch.chat_id).unwrap_or_else(|| ch.author_signature.clone());
            (name, false)
        }
        None => (String::new(), false),
    };

    let text = if let Some(content) = info.content.as_ref() {
        extract_message_text(content, &resolve_user_name)
    } else if let Some(quote) = info.quote.as_ref() {
        quote.text.text.clone()
    } else {
        String::new()
    };

    Some(ReplyInfo {
        sender_name,
        text,
        is_outgoing,
        target: known_location(info.chat_id, info.message_id),
    })
}

pub fn extract_forward_info(
    msg: &TdMessage,
    resolve_user_name: impl Fn(i64) -> Option<String>,
    resolve_chat_title: impl Fn(i64) -> Option<String>,
) -> Option<ForwardInfo> {
    use tdlib_rs::enums::MessageOrigin;

    let fwd = msg.forward_info.as_ref()?;

    let sender_name = match &fwd.origin {
        MessageOrigin::User(u) => resolve_user_name(u.sender_user_id)
            .unwrap_or_else(|| format!("User#{}", u.sender_user_id)),
        MessageOrigin::Chat(c) => {
            resolve_chat_title(c.sender_chat_id).unwrap_or_else(|| c.author_signature.clone())
        }
        MessageOrigin::HiddenUser(h) => h.sender_name.clone(),
        MessageOrigin::Channel(ch) => {
            resolve_chat_title(ch.chat_id).unwrap_or_else(|| ch.author_signature.clone())
        }
    };

    // The original is known for a channel post only. Otherwise TDLib may
    // name the message this one was forwarded from last, which it does in
    // Saved Messages, the Replies chat and discussion groups.
    let origin = match &fwd.origin {
        MessageOrigin::Channel(ch) => known_location(ch.chat_id, ch.message_id),
        _ => None,
    }
    .or_else(|| {
        fwd.source
            .as_ref()
            .and_then(|source| known_location(source.chat_id, source.message_id))
    });

    let sender = match &fwd.origin {
        MessageOrigin::User(u) => Some(domain::MessageSender::User(u.sender_user_id)),
        MessageOrigin::Chat(c) => Some(domain::MessageSender::Chat(c.sender_chat_id)),
        MessageOrigin::Channel(ch) => Some(domain::MessageSender::Chat(ch.chat_id)),
        MessageOrigin::HiddenUser(_) => None,
    };

    Some(ForwardInfo {
        sender_name,
        sender,
        origin,
    })
}

/// TDLib reports an unknown chat or message as a zero id.
fn known_location(chat_id: i64, message_id: i64) -> Option<MessageLocation> {
    (chat_id != 0 && message_id != 0).then_some(MessageLocation {
        chat_id,
        message_id,
    })
}
