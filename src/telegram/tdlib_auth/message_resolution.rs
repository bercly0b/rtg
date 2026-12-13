use std::collections::HashMap;

use tdlib_rs::enums::MessageSender;

use crate::domain::message::{ForwardInfo, Message, ReplyInfo};

use super::chat_list::{resolve_user, ChatDataResolver};
use super::search::resolve_chat;
use crate::telegram::tdlib_cache::TdLibCache;
use crate::telegram::tdlib_client::TdLibClient;
use crate::telegram::tdlib_mappers;

/// Maps a TDLib message to a domain message: sender, reply and forward
/// information come from the cache, the sender falls back to TDLib on a miss.
pub(super) fn map_message(
    resolver: &dyn ChatDataResolver,
    raw: &tdlib_rs::types::Message,
) -> Message {
    let cache = resolver.cache();
    tdlib_mappers::map_tdlib_message_to_domain(
        raw,
        resolve_sender_name(resolver, &raw.sender_id),
        resolve_reply_info(cache, raw),
        resolve_forward_info(cache, raw),
        |user_id| cache.user_name(user_id),
    )
}

/// Completes the reply previews of `messages` mapped from `raw_messages`,
/// asking TDLib for the reply targets that are not among them.
pub(super) fn fill_reply_previews(
    client: &TdLibClient,
    raw_messages: &[tdlib_rs::types::Message],
    messages: &mut [Message],
) {
    enrich_same_chat_reply_info(raw_messages, messages, |chat_id, message_id| {
        fetch_reply_target(client, chat_id, message_id)
    });
}

/// Resolves a sender's display name from the cache, asking TDLib on a miss.
pub(super) fn resolve_sender_name(
    resolver: &dyn ChatDataResolver,
    sender: &MessageSender,
) -> String {
    match sender {
        MessageSender::User(sender) => resolve_user(resolver, resolver.cache(), sender.user_id)
            .map_or_else(
                || "Unknown".to_owned(),
                |user| tdlib_mappers::format_user_name(&user),
            ),
        MessageSender::Chat(sender) => resolve_chat(resolver, sender.chat_id)
            .map_or_else(|| "Channel".to_owned(), |chat| chat.title),
    }
}

fn resolve_reply_info(cache: &TdLibCache, msg: &tdlib_rs::types::Message) -> Option<ReplyInfo> {
    tdlib_mappers::extract_reply_info(
        msg,
        |user_id| cache.user_name(user_id),
        |chat_id| cache.get_chat(chat_id).map(|c| c.title),
        cache.my_user_id(),
    )
}

fn resolve_forward_info(cache: &TdLibCache, msg: &tdlib_rs::types::Message) -> Option<ForwardInfo> {
    tdlib_mappers::extract_forward_info(
        msg,
        |user_id| cache.user_name(user_id),
        |chat_id| cache.get_chat(chat_id).map(|c| c.title),
    )
}

/// Fetches a reply target via TDLib `getMessage` for `enrich_same_chat_reply_info`.
///
/// TDLib does not populate `MessageReplyTo` `content`/`origin` for same-chat
/// replies, so without this lookup a reply to a message outside the current
/// batch would render an empty preview.
fn fetch_reply_target(
    client: &TdLibClient,
    chat_id: i64,
    message_id: i64,
) -> Option<(String, String, bool)> {
    if chat_id == 0 || message_id == 0 {
        return None;
    }
    match client.get_message(chat_id, message_id) {
        Ok(raw) => Some(reply_preview(client, &raw)),
        Err(err) => {
            tracing::debug!(
                chat_id,
                message_id,
                ?err,
                "failed to fetch reply target via getMessage; reply preview will be empty"
            );
            None
        }
    }
}

/// The `(sender_display_name, display_content, is_outgoing)` preview of a
/// reply target.
pub(super) fn reply_preview(
    resolver: &dyn ChatDataResolver,
    raw: &tdlib_rs::types::Message,
) -> (String, String, bool) {
    let cache = resolver.cache();
    let mapped = tdlib_mappers::map_tdlib_message_to_domain(
        raw,
        resolve_sender_name(resolver, &raw.sender_id),
        None,
        None,
        |user_id| cache.user_name(user_id),
    );
    (
        reply_sender_name_for_message(&mapped),
        mapped.display_content(),
        mapped.is_outgoing,
    )
}

/// Fills in missing reply preview fields (`sender_name`, `text`, `is_outgoing`)
/// for messages whose reply target is also in the current batch.
///
/// `lookup_external` is invoked when the reply target is **not** in the batch
/// and the existing reply preview is empty — i.e. the same-chat case where
/// TDLib leaves `MessageReplyTo` `content`/`origin` unset and expects the
/// client to resolve the original message itself.
pub(super) fn enrich_same_chat_reply_info<F>(
    raw_messages: &[tdlib_rs::types::Message],
    messages: &mut [Message],
    mut lookup_external: F,
) where
    F: FnMut(i64, i64) -> Option<(String, String, bool)>,
{
    use tdlib_rs::enums::MessageReplyTo;

    let by_id: HashMap<i64, (String, String, bool)> = messages
        .iter()
        .map(|m| {
            (
                m.id,
                (
                    reply_sender_name_for_message(m),
                    m.display_content(),
                    m.is_outgoing,
                ),
            )
        })
        .collect();

    for (raw, mapped) in raw_messages.iter().zip(messages.iter_mut()) {
        let Some(reply) = mapped.reply_to.as_mut() else {
            continue;
        };

        let Some(MessageReplyTo::Message(info)) = raw.reply_to.as_ref() else {
            continue;
        };

        let resolved = if let Some(found) = by_id.get(&info.message_id) {
            Some(found.clone())
        } else if reply.sender_name.is_empty() && reply.text.is_empty() {
            lookup_external(info.chat_id, info.message_id)
        } else {
            None
        };

        if let Some((sender_name, text, is_outgoing)) = resolved {
            if reply.sender_name.is_empty() {
                reply.sender_name = sender_name;
            }
            if reply.text.is_empty() {
                reply.text = text;
            }
            reply.is_outgoing = is_outgoing;
        }
    }
}

pub(super) fn reply_sender_name_for_message(message: &Message) -> String {
    if message.is_outgoing {
        "You".to_owned()
    } else {
        message.sender_name.clone()
    }
}
