use tdlib_rs::enums::{MessageContent, MessageSender, MessageSendingState};
use tdlib_rs::types::Message as TdMessage;

use crate::domain::message::{
    self as domain, ForwardInfo, Message, MessageLocation, MessageMedia, MessageStatus, ReplyInfo,
};

use super::file_info::{extract_call_info, extract_file_info};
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
/// is still being sent. A failed one keeps showing as delivered.
fn map_message_status(msg: &TdMessage) -> MessageStatus {
    match msg.sending_state {
        Some(MessageSendingState::Pending(_)) => MessageStatus::Sending,
        _ => MessageStatus::Delivered,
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

    Some(ForwardInfo {
        sender_name,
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

/// Extracts the media type from a TDLib MessageContent.
pub fn extract_message_media(content: &MessageContent) -> MessageMedia {
    match content {
        MessageContent::MessageText(_) => MessageMedia::None,
        MessageContent::MessagePhoto(_) => MessageMedia::Photo,
        MessageContent::MessageVoiceNote(_) => MessageMedia::Voice,
        MessageContent::MessageVideo(_) => MessageMedia::Video,
        MessageContent::MessageVideoNote(_) => MessageMedia::VideoNote,
        MessageContent::MessageSticker(_) => MessageMedia::Sticker,
        MessageContent::MessageDocument(_) => MessageMedia::Document,
        MessageContent::MessageAudio(_) => MessageMedia::Audio,
        MessageContent::MessageAnimation(_) => MessageMedia::Animation,
        MessageContent::MessageContact(_) => MessageMedia::Contact,
        MessageContent::MessageLocation(_) | MessageContent::MessageVenue(_) => {
            MessageMedia::Location
        }
        MessageContent::MessagePoll(_) => MessageMedia::Poll,
        MessageContent::MessageAnimatedEmoji(_) => MessageMedia::None,
        MessageContent::MessageCall(c) => {
            if c.is_video {
                MessageMedia::VideoCall
            } else {
                MessageMedia::Call
            }
        }
        // Service messages — no media, text is extracted separately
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
        | MessageContent::MessageForumTopicIsHiddenToggled(_) => MessageMedia::None,
        _ => MessageMedia::Other,
    }
}

/// Extracts a text preview from message content.
pub fn extract_message_preview(content: &MessageContent) -> Option<String> {
    let text = match content {
        MessageContent::MessageText(t) => Some(t.text.text.clone()),
        MessageContent::MessagePhoto(p) => {
            let caption = &p.caption.text;
            if caption.is_empty() {
                Some("[Photo]".to_owned())
            } else {
                Some(format!("[Photo] {}", caption))
            }
        }
        MessageContent::MessageVideo(v) => {
            let caption = &v.caption.text;
            if caption.is_empty() {
                Some("[Video]".to_owned())
            } else {
                Some(format!("[Video] {}", caption))
            }
        }
        MessageContent::MessageVoiceNote(v) => {
            let caption = &v.caption.text;
            if caption.is_empty() {
                Some("[Voice]".to_owned())
            } else {
                Some(format!("[Voice] {}", caption))
            }
        }
        MessageContent::MessageVideoNote(_) => Some("[Video message]".to_owned()),
        MessageContent::MessageSticker(s) => Some(format!("{} Sticker", s.sticker.emoji)),
        MessageContent::MessageAnimatedEmoji(e) => Some(e.emoji.clone()),
        MessageContent::MessageDocument(d) => {
            let name = &d.document.file_name;
            if name.is_empty() {
                Some("[Document]".to_owned())
            } else {
                Some(format!("[Document] {}", name))
            }
        }
        MessageContent::MessageAudio(a) => {
            let title = &a.audio.title;
            if title.is_empty() {
                Some("[Audio]".to_owned())
            } else {
                Some(format!("[Audio] {}", title))
            }
        }
        MessageContent::MessageAnimation(a) => {
            let caption = &a.caption.text;
            if caption.is_empty() {
                Some("[GIF]".to_owned())
            } else {
                Some(format!("[GIF] {}", caption))
            }
        }
        MessageContent::MessageContact(c) => Some(format!("[Contact] {}", c.contact.first_name)),
        MessageContent::MessageLocation(_) => Some("[Location]".to_owned()),
        MessageContent::MessagePoll(p) => Some(format!("[Poll] {}", p.poll.question.text)),
        MessageContent::MessageCall(c) => {
            use tdlib_rs::enums::CallDiscardReason as TdReason;
            let kind = if c.is_video { "Video call" } else { "Call" };
            let detail = match &c.discard_reason {
                TdReason::Missed => "Missed".to_owned(),
                TdReason::Declined => "Declined".to_owned(),
                _ if c.duration > 0 => crate::domain::message::format_duration(c.duration),
                _ => "Cancelled".to_owned(),
            };
            Some(format!("[{kind}] {detail}"))
        }
        // Service messages
        MessageContent::MessageChatAddMembers(_) => Some("[Members added]".to_owned()),
        MessageContent::MessageChatJoinByLink => Some("[Joined via link]".to_owned()),
        MessageContent::MessageChatJoinByRequest => Some("[Joined by request]".to_owned()),
        MessageContent::MessageChatDeleteMember(_) => Some("[Member removed]".to_owned()),
        MessageContent::MessageChatChangeTitle(t) => {
            Some(format!("[Title changed to \"{}\"]", t.title))
        }
        MessageContent::MessageChatChangePhoto(_) => Some("[Photo changed]".to_owned()),
        MessageContent::MessageChatDeletePhoto => Some("[Photo removed]".to_owned()),
        MessageContent::MessagePinMessage(_) => Some("[Message pinned]".to_owned()),
        MessageContent::MessageBasicGroupChatCreate(c) => {
            Some(format!("[Group \"{}\" created]", c.title))
        }
        MessageContent::MessageSupergroupChatCreate(c) => {
            Some(format!("[Group \"{}\" created]", c.title))
        }
        MessageContent::MessageChatUpgradeTo(_) => {
            Some("[Group upgraded to supergroup]".to_owned())
        }
        MessageContent::MessageChatUpgradeFrom(_) => {
            Some("[Group upgraded from basic group]".to_owned())
        }
        MessageContent::MessageChatOwnerLeft(_) => Some("[Owner left]".to_owned()),
        MessageContent::MessageChatOwnerChanged(_) => Some("[Owner changed]".to_owned()),
        MessageContent::MessageChatSetBackground(_) => Some("[Background changed]".to_owned()),
        MessageContent::MessageChatSetTheme(t) => match &t.theme {
            Some(_) => Some("[Theme changed]".to_owned()),
            None => Some("[Theme removed]".to_owned()),
        },
        MessageContent::MessageChatSetMessageAutoDeleteTime(_) => {
            Some("[Auto-delete timer changed]".to_owned())
        }
        MessageContent::MessageChatBoost(_) => Some("[Chat boosted]".to_owned()),
        MessageContent::MessageScreenshotTaken => Some("[Screenshot taken]".to_owned()),
        MessageContent::MessageCustomServiceAction(a) => Some(a.text.clone()),
        MessageContent::MessageVideoChatScheduled(_) => Some("[Video chat scheduled]".to_owned()),
        MessageContent::MessageVideoChatStarted(_) => Some("[Video chat started]".to_owned()),
        MessageContent::MessageVideoChatEnded(_) => Some("[Video chat ended]".to_owned()),
        MessageContent::MessageInviteVideoChatParticipants(_) => {
            Some("[Participants invited to video chat]".to_owned())
        }
        MessageContent::MessageForumTopicCreated(t) => {
            Some(format!("[Topic \"{}\" created]", t.name))
        }
        MessageContent::MessageForumTopicEdited(t) => {
            Some(format!("[Topic edited to \"{}\"]", t.name))
        }
        MessageContent::MessageForumTopicIsClosedToggled(t) => {
            if t.is_closed {
                Some("[Topic closed]".to_owned())
            } else {
                Some("[Topic reopened]".to_owned())
            }
        }
        MessageContent::MessageForumTopicIsHiddenToggled(t) => {
            if t.is_hidden {
                Some("[Topic hidden]".to_owned())
            } else {
                Some("[Topic shown]".to_owned())
            }
        }
        _ => Some("[Message]".to_owned()),
    };

    // Normalize whitespace
    text.and_then(|t| normalize_preview_text(&t))
}

/// Normalizes message preview text by collapsing whitespace.
pub(super) fn normalize_preview_text(text: &str) -> Option<String> {
    let normalized: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

/// Extracts the text content from a TDLib MessageContent.
///
/// For text messages, returns the message text.
/// For media messages with captions, returns the caption.
/// For service messages, returns a human-readable description.
pub fn extract_message_text(
    content: &MessageContent,
    resolve_user_name: impl Fn(i64) -> Option<String>,
) -> String {
    match content {
        MessageContent::MessageText(t) => t.text.text.clone(),
        MessageContent::MessagePhoto(p) => p.caption.text.clone(),
        MessageContent::MessageVideo(v) => v.caption.text.clone(),
        MessageContent::MessageVoiceNote(v) => v.caption.text.clone(),
        MessageContent::MessageDocument(d) => d.caption.text.clone(),
        MessageContent::MessageAudio(a) => a.caption.text.clone(),
        MessageContent::MessageAnimation(a) => a.caption.text.clone(),
        MessageContent::MessageAnimatedEmoji(e) => e.emoji.clone(),
        MessageContent::MessageSticker(s) => s.sticker.emoji.clone(),
        // These types don't have captions or text
        MessageContent::MessageVideoNote(_)
        | MessageContent::MessageContact(_)
        | MessageContent::MessageLocation(_)
        | MessageContent::MessageVenue(_)
        | MessageContent::MessagePoll(_) => String::new(),
        // Service messages
        MessageContent::MessageChatAddMembers(m) => {
            let names: Vec<String> = m
                .member_user_ids
                .iter()
                .map(|&id| resolve_user_name(id).unwrap_or_else(|| format!("User#{id}")))
                .collect();
            format!("added {}", names.join(", "))
        }
        MessageContent::MessageChatJoinByLink => "joined via link".to_owned(),
        MessageContent::MessageChatJoinByRequest => "joined by request".to_owned(),
        MessageContent::MessageChatDeleteMember(m) => {
            let name =
                resolve_user_name(m.user_id).unwrap_or_else(|| format!("User#{}", m.user_id));
            format!("removed {name}")
        }
        MessageContent::MessageChatChangeTitle(t) => {
            format!("changed title to \"{}\"", t.title)
        }
        MessageContent::MessageChatChangePhoto(_) => "changed group photo".to_owned(),
        MessageContent::MessageChatDeletePhoto => "removed group photo".to_owned(),
        MessageContent::MessagePinMessage(_) => "pinned a message".to_owned(),
        MessageContent::MessageBasicGroupChatCreate(c) => {
            format!("created group \"{}\"", c.title)
        }
        MessageContent::MessageSupergroupChatCreate(c) => {
            format!("created group \"{}\"", c.title)
        }
        MessageContent::MessageChatUpgradeTo(_) => "upgraded group to supergroup".to_owned(),
        MessageContent::MessageChatUpgradeFrom(_) => "upgraded group from basic group".to_owned(),
        MessageContent::MessageChatOwnerLeft(_) => "left the group".to_owned(),
        MessageContent::MessageChatOwnerChanged(_) => "changed group owner".to_owned(),
        MessageContent::MessageChatSetBackground(_) => "changed background".to_owned(),
        MessageContent::MessageChatSetTheme(t) => match &t.theme {
            Some(_) => "changed theme".to_owned(),
            None => "removed theme".to_owned(),
        },
        MessageContent::MessageChatSetMessageAutoDeleteTime(_) => {
            "changed auto-delete timer".to_owned()
        }
        MessageContent::MessageChatBoost(_) => "boosted the chat".to_owned(),
        MessageContent::MessageScreenshotTaken => "took a screenshot".to_owned(),
        MessageContent::MessageCustomServiceAction(a) => a.text.clone(),
        MessageContent::MessageVideoChatScheduled(_) => "scheduled a video chat".to_owned(),
        MessageContent::MessageVideoChatStarted(_) => "started a video chat".to_owned(),
        MessageContent::MessageVideoChatEnded(_) => "ended the video chat".to_owned(),
        MessageContent::MessageInviteVideoChatParticipants(_) => {
            "invited participants to video chat".to_owned()
        }
        MessageContent::MessageForumTopicCreated(t) => {
            format!("created topic \"{}\"", t.name)
        }
        MessageContent::MessageForumTopicEdited(t) => {
            format!("edited topic to \"{}\"", t.name)
        }
        MessageContent::MessageForumTopicIsClosedToggled(t) => {
            if t.is_closed {
                "closed the topic".to_owned()
            } else {
                "reopened the topic".to_owned()
            }
        }
        MessageContent::MessageForumTopicIsHiddenToggled(t) => {
            if t.is_hidden {
                "hid the topic".to_owned()
            } else {
                "showed the topic".to_owned()
            }
        }
        _ => String::new(),
    }
}
