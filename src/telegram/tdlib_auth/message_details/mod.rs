use crate::domain::message_info_state::{
    MessageAuthor, MessageInfo, ReactionCount, ReactionDetail, ViewerDetail,
};
use crate::telegram::tdlib_cache::CachedChat;
use crate::telegram::tdlib_mappers;
use crate::usecases::message_info::MessageInfoQuery;

use super::TdLibAuthBackend;

impl TdLibAuthBackend {
    pub fn resolve_message_info(&self, query: &MessageInfoQuery) -> MessageInfo {
        let chat_id = query.chat_id;
        let message_id = query.message_id;

        let msg = self.client.get_message(chat_id, message_id).ok();
        let author = msg.as_ref().map(|m| self.resolve_author(&m.sender_id));
        let edit_date = msg.as_ref().and_then(|m| {
            if m.edit_date > 0 {
                Some(m.edit_date)
            } else {
                None
            }
        });

        let msg_reactions = msg
            .as_ref()
            .and_then(|m| m.interaction_info.as_ref())
            .and_then(|info| info.reactions.as_ref());

        let reactions = if msg_reactions.is_some_and(|r| r.can_get_added_reactions) {
            self.resolve_reactions(chat_id, message_id)
        } else {
            self.extract_inline_reactions(msg_reactions)
        };

        let reaction_counts = extract_reaction_counts(msg_reactions);

        let props = self.client.get_message_properties(chat_id, message_id).ok();

        let viewers = if props.as_ref().is_some_and(|p| p.can_get_viewers) {
            self.resolve_viewers(chat_id, message_id)
        } else {
            vec![]
        };

        let read_date = if props.as_ref().is_some_and(|p| p.can_get_read_date) {
            self.resolve_read_date(chat_id, message_id)
        } else {
            None
        };

        MessageInfo {
            author,
            reactions,
            reaction_counts,
            viewers,
            read_date,
            edit_date,
        }
    }

    fn extract_inline_reactions(
        &self,
        msg_reactions: Option<&tdlib_rs::types::MessageReactions>,
    ) -> Vec<ReactionDetail> {
        extract_inline_reactions(msg_reactions, |s| self.resolve_sender_name(s))
    }

    fn resolve_reactions(&self, chat_id: i64, message_id: i64) -> Vec<ReactionDetail> {
        let Ok(added) = self.client.get_message_added_reactions(chat_id, message_id) else {
            return vec![];
        };

        added
            .reactions
            .into_iter()
            .map(|r| {
                let emoji = match r.r#type {
                    tdlib_rs::enums::ReactionType::Emoji(e) => e.emoji,
                    tdlib_rs::enums::ReactionType::CustomEmoji(_) => "⭐".to_owned(),
                    tdlib_rs::enums::ReactionType::Paid => "💎".to_owned(),
                };
                let sender_name = self.resolve_sender_name(&r.sender_id);
                ReactionDetail { emoji, sender_name }
            })
            .collect()
    }

    fn resolve_viewers(&self, chat_id: i64, message_id: i64) -> Vec<ViewerDetail> {
        let Ok(viewers) = self.client.get_message_viewers(chat_id, message_id) else {
            return vec![];
        };

        viewers
            .viewers
            .into_iter()
            .map(|v| {
                let name = self.resolve_user_name(v.user_id);
                ViewerDetail {
                    name,
                    view_date: v.view_date,
                }
            })
            .collect()
    }

    fn resolve_read_date(&self, chat_id: i64, message_id: i64) -> Option<i32> {
        let Ok(read_date) = self.client.get_message_read_date(chat_id, message_id) else {
            return None;
        };

        match read_date {
            tdlib_rs::enums::MessageReadDate::Read(r) => Some(r.read_date),
            _ => None,
        }
    }

    fn resolve_author(&self, sender_id: &tdlib_rs::enums::MessageSender) -> MessageAuthor {
        let cache = self.client.cache();
        match sender_id {
            tdlib_rs::enums::MessageSender::User(u) => cache
                .get_user(u.user_id)
                .or_else(|| self.client.get_user(u.user_id).ok())
                .map(|user| user_author(&user))
                .unwrap_or_else(|| MessageAuthor {
                    name: "Unknown".to_owned(),
                    username: None,
                }),
            tdlib_rs::enums::MessageSender::Chat(c) => {
                let chat = cache
                    .get_chat(c.chat_id)
                    .or_else(|| self.client.get_chat(c.chat_id).ok().map(CachedChat::from));
                let supergroup = chat.as_ref().and_then(|chat| match &chat.r#type {
                    tdlib_rs::enums::ChatType::Supergroup(s) => {
                        cache.get_supergroup(s.supergroup_id)
                    }
                    _ => None,
                });
                match chat {
                    Some(chat) => chat_author(&chat, supergroup.as_ref()),
                    None => MessageAuthor {
                        name: "Channel".to_owned(),
                        username: None,
                    },
                }
            }
        }
    }

    fn resolve_sender_name(&self, sender_id: &tdlib_rs::enums::MessageSender) -> String {
        match sender_id {
            tdlib_rs::enums::MessageSender::User(u) => self.resolve_user_name(u.user_id),
            tdlib_rs::enums::MessageSender::Chat(c) => self
                .client
                .get_chat(c.chat_id)
                .map(|chat| chat.title)
                .unwrap_or_else(|_| format!("Chat#{}", c.chat_id)),
        }
    }

    fn resolve_user_name(&self, user_id: i64) -> String {
        let user = self
            .client
            .cache()
            .get_user(user_id)
            .or_else(|| self.client.get_user(user_id).ok());

        match user {
            Some(u) => {
                let name = format!("{} {}", u.first_name, u.last_name)
                    .trim()
                    .to_owned();
                if name.is_empty() {
                    format!("User#{user_id}")
                } else {
                    name
                }
            }
            None => format!("User#{user_id}"),
        }
    }
}

fn user_author(user: &tdlib_rs::types::User) -> MessageAuthor {
    MessageAuthor {
        name: tdlib_mappers::format_user_name(user),
        username: first_active_username(user.usernames.as_ref()),
    }
}

fn chat_author(
    chat: &CachedChat,
    supergroup: Option<&tdlib_rs::types::Supergroup>,
) -> MessageAuthor {
    MessageAuthor {
        name: chat.title.clone(),
        username: supergroup.and_then(|s| first_active_username(s.usernames.as_ref())),
    }
}

fn first_active_username(usernames: Option<&tdlib_rs::types::Usernames>) -> Option<String> {
    usernames.and_then(|u| u.active_usernames.first().cloned())
}

fn extract_inline_reactions(
    msg_reactions: Option<&tdlib_rs::types::MessageReactions>,
    resolve_name: impl Fn(&tdlib_rs::enums::MessageSender) -> String,
) -> Vec<ReactionDetail> {
    let Some(reactions) = msg_reactions else {
        return vec![];
    };

    reactions
        .reactions
        .iter()
        .flat_map(|r| {
            let emoji = match &r.r#type {
                tdlib_rs::enums::ReactionType::Emoji(e) => e.emoji.clone(),
                tdlib_rs::enums::ReactionType::CustomEmoji(_) => "⭐".to_owned(),
                tdlib_rs::enums::ReactionType::Paid => "💎".to_owned(),
            };

            r.recent_sender_ids
                .iter()
                .map(|s| ReactionDetail {
                    emoji: emoji.clone(),
                    sender_name: resolve_name(s),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn extract_reaction_counts(
    msg_reactions: Option<&tdlib_rs::types::MessageReactions>,
) -> Vec<ReactionCount> {
    let Some(reactions) = msg_reactions else {
        return vec![];
    };

    reactions
        .reactions
        .iter()
        .filter(|r| r.total_count > 0)
        .map(|r| {
            let emoji = match &r.r#type {
                tdlib_rs::enums::ReactionType::Emoji(e) => e.emoji.clone(),
                tdlib_rs::enums::ReactionType::CustomEmoji(_) => "⭐".to_owned(),
                tdlib_rs::enums::ReactionType::Paid => "💎".to_owned(),
            };
            ReactionCount {
                emoji,
                count: r.total_count,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
