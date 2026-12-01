use crate::domain::message::Message;

use super::message_resolution::reply_sender_name_for_message;
use super::TdLibAuthBackend;
use crate::telegram::tdlib_cache::TdLibCache;
use crate::telegram::tdlib_mappers;

impl TdLibAuthBackend {
    /// Creates a `MessageMapper` that can be shared with the chat updates monitor.
    pub fn create_message_mapper(
        &self,
    ) -> std::sync::Arc<dyn crate::telegram::chat_updates::MessageMapper> {
        std::sync::Arc::new(TdLibMessageMapper {
            cache: self.client.cache().clone(),
            rt: self.client.runtime().clone(),
            client_id: self.client.client_id(),
        })
    }
}

/// Resolves reply info from the TDLib cache (used by `TdLibMessageMapper`).
fn extract_reply_info_from_cache(
    msg: &tdlib_rs::types::Message,
    cache: &TdLibCache,
    _rt: &std::sync::Arc<tokio::runtime::Runtime>,
    _client_id: i32,
) -> Option<crate::domain::message::ReplyInfo> {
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

fn extract_forward_info_from_cache(
    msg: &tdlib_rs::types::Message,
    cache: &TdLibCache,
) -> Option<crate::domain::message::ForwardInfo> {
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

/// Maps raw TDLib messages to domain `Message` types.
///
/// Uses the shared TDLib cache for sender name resolution (fast path).
/// Falls back to `rt.block_on(get_user/get_chat)` on cache misses and
/// warms the cache on success.
struct TdLibMessageMapper {
    cache: TdLibCache,
    rt: std::sync::Arc<tokio::runtime::Runtime>,
    client_id: i32,
}

impl TdLibMessageMapper {
    fn resolve_sender_name(&self, sender_id: &tdlib_rs::enums::MessageSender) -> String {
        match sender_id {
            tdlib_rs::enums::MessageSender::User(u) => {
                if let Some(user) = self.cache.get_user(u.user_id) {
                    tdlib_mappers::format_user_name(&user)
                } else if let Ok(tdlib_rs::enums::User::User(user)) = self.rt.block_on(async {
                    tdlib_rs::functions::get_user(u.user_id, self.client_id).await
                }) {
                    self.cache.upsert_user(user.clone());
                    tdlib_mappers::format_user_name(&user)
                } else {
                    "Unknown".to_owned()
                }
            }
            tdlib_rs::enums::MessageSender::Chat(c) => {
                if let Some(chat) = self.cache.get_chat(c.chat_id) {
                    chat.title.clone()
                } else if let Ok(tdlib_rs::enums::Chat::Chat(chat)) = self.rt.block_on(async {
                    tdlib_rs::functions::get_chat(c.chat_id, self.client_id).await
                }) {
                    let title = chat.title.clone();
                    self.cache.upsert_chat(chat);
                    title
                } else {
                    "Channel".to_owned()
                }
            }
        }
    }

    /// Fallback lookup for same-chat reply targets that TDLib does not
    /// populate inline (`MessageReplyTo` `content`/`origin` are `None`).
    fn fetch_reply_target(&self, chat_id: i64, message_id: i64) -> Option<(String, String, bool)> {
        if chat_id == 0 || message_id == 0 {
            return None;
        }
        let result = self.rt.block_on(async {
            tdlib_rs::functions::get_message(chat_id, message_id, self.client_id).await
        });
        let raw = match result {
            Ok(tdlib_rs::enums::Message::Message(m)) => m,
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
        let sender_name = self.resolve_sender_name(&raw.sender_id);
        let cache = &self.cache;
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

impl crate::telegram::chat_updates::MessageMapper for TdLibMessageMapper {
    fn map_message(&self, raw: &tdlib_rs::types::Message) -> Message {
        let sender_name = self.resolve_sender_name(&raw.sender_id);
        let reply_to = extract_reply_info_from_cache(raw, &self.cache, &self.rt, self.client_id);
        let forward_info = extract_forward_info_from_cache(raw, &self.cache);
        let cache = &self.cache;
        let mut mapped = tdlib_mappers::map_tdlib_message_to_domain(
            raw,
            sender_name,
            reply_to,
            forward_info,
            |user_id| {
                cache
                    .get_user(user_id)
                    .map(|u| tdlib_mappers::format_user_name(&u))
            },
        );

        if let (Some(reply), Some(tdlib_rs::enums::MessageReplyTo::Message(info))) =
            (mapped.reply_to.as_mut(), raw.reply_to.as_ref())
        {
            if reply.sender_name.is_empty() && reply.text.is_empty() {
                if let Some((sender_name, text, is_outgoing)) =
                    self.fetch_reply_target(info.chat_id, info.message_id)
                {
                    reply.sender_name = sender_name;
                    reply.text = text;
                    reply.is_outgoing = is_outgoing;
                }
            }
        }

        mapped
    }
}
