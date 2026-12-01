use std::collections::HashMap;

use crate::domain::message::Message;

use super::TdLibAuthBackend;
use crate::telegram::tdlib_cache::TdLibCache;
use crate::telegram::tdlib_client::TdLibClient;
use crate::telegram::tdlib_mappers;

impl TdLibAuthBackend {
    /// Resolves the sender name for a message.
    pub(super) fn resolve_message_sender_name(&self, msg: &tdlib_rs::types::Message) -> String {
        resolve_sender_name(self.client.cache(), &self.client, msg)
    }

    /// Resolves reply information for a message using the TDLib cache.
    pub(super) fn resolve_reply_info(
        &self,
        msg: &tdlib_rs::types::Message,
    ) -> Option<crate::domain::message::ReplyInfo> {
        let cache = self.client.cache();
        let my_user_id = cache.my_user_id();
        tdlib_mappers::extract_reply_info(
            msg,
            |user_id| {
                cache
                    .get_user(user_id)
                    .map(|u| tdlib_mappers::format_user_name(&u))
            },
            |chat_id| cache.get_chat(chat_id).map(|c| c.title.clone()),
            my_user_id,
        )
    }

    pub(super) fn resolve_forward_info(
        &self,
        msg: &tdlib_rs::types::Message,
    ) -> Option<crate::domain::message::ForwardInfo> {
        let cache = self.client.cache();
        tdlib_mappers::extract_forward_info(
            msg,
            |user_id| {
                cache
                    .get_user(user_id)
                    .map(|u| tdlib_mappers::format_user_name(&u))
            },
            |chat_id| cache.get_chat(chat_id).map(|c| c.title.clone()),
        )
    }

    /// Fetches a reply target message via TDLib `getMessage` and converts it
    /// into the `(sender_display_name, display_content, is_outgoing)` tuple
    /// used by `enrich_same_chat_reply_info`.
    ///
    /// Used as a fallback when the reply target is not present in the current
    /// `getChatHistory` batch — TDLib does not populate `MessageReplyTo`
    /// `content`/`origin` for same-chat replies, so without this lookup the
    /// UI would render an empty reply preview.
    pub(super) fn resolve_external_reply_target(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Option<(String, String, bool)> {
        if chat_id == 0 || message_id == 0 {
            return None;
        }
        let raw = match self.client.get_message(chat_id, message_id) {
            Ok(msg) => msg,
            Err(err) => {
                tracing::debug!(
                    chat_id,
                    message_id,
                    ?err,
                    "failed to fetch reply target via getMessage; reply preview will be empty"
                );
                return None;
            }
        };
        let sender_name = self.resolve_message_sender_name(&raw);
        let cache = self.client.cache();
        let mapped =
            tdlib_mappers::map_tdlib_message_to_domain(&raw, sender_name, None, None, |user_id| {
                cache
                    .get_user(user_id)
                    .map(|u| tdlib_mappers::format_user_name(&u))
            });
        Some((
            reply_sender_name_for_message(&mapped),
            mapped.display_content(),
            mapped.is_outgoing,
        ))
    }
}

/// Resolves the sender name for a TDLib message using the cache with
/// TDLib client fallback.
fn resolve_sender_name(
    cache: &TdLibCache,
    client: &TdLibClient,
    msg: &tdlib_rs::types::Message,
) -> String {
    match &msg.sender_id {
        tdlib_rs::enums::MessageSender::User(u) => cache
            .get_user(u.user_id)
            .or_else(|| {
                let user = client.get_user(u.user_id).ok()?;
                cache.upsert_user(user.clone());
                Some(user)
            })
            .map(|user| tdlib_mappers::format_user_name(&user))
            .unwrap_or_else(|| "Unknown".to_owned()),
        tdlib_rs::enums::MessageSender::Chat(c) => cache
            .get_chat(c.chat_id)
            .or_else(|| {
                let chat = client.get_chat(c.chat_id).ok()?;
                cache.upsert_chat(chat.clone());
                Some(chat)
            })
            .map(|chat| chat.title.clone())
            .unwrap_or_else(|| "Channel".to_owned()),
    }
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
