use std::time::Duration;

use serde::Serialize;

use crate::{
    domain::local_time::LocalTime,
    usecases::{
        chat_lifecycle::{ChatLifecycle, ChatReadMarker},
        global_search::GlobalSearchSource,
        list_forum_topics::ForumTopicsSource,
        load_messages::{HistoryPart, MessagesSource},
        locate_message::MessageLocator,
        send_message::MAX_MESSAGE_LENGTH,
    },
};

use super::{
    history,
    mark_read::mark_chat_read,
    message::{MessageContext, MessageJson},
    write_log_line, AccountSource, AgentError, ChatAddress, ChatDirectory, Delivery, DeliveryError,
    MessageDelivery, OutgoingText,
};

const DELIVERY_WAIT: Duration = Duration::from_secs(15);

/// The most missed messages an answer carries.
const MISSED_LIMIT: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendQuery {
    chat: ChatAddress,
    text: String,
    reply_to: Option<i64>,
}

impl SendQuery {
    /// Refuses a text Telegram would not take as one message.
    pub fn new(chat: ChatAddress, text: String, reply_to: Option<i64>) -> Result<Self, AgentError> {
        if text.trim().is_empty() {
            return Err(AgentError::usage("the text of the message is empty"));
        }
        let characters = text.chars().count();
        if characters > MAX_MESSAGE_LENGTH {
            return Err(AgentError::message_too_long(characters));
        }

        Ok(Self {
            chat,
            text,
            reply_to,
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum SendStatus {
    Sent,
    Pending,
}

#[derive(Debug, Serialize)]
struct SentJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    status: SendStatus,
}

#[derive(Debug, Serialize)]
struct MissedJson {
    count: u32,
    messages: Vec<MessageJson>,
}

#[derive(Debug, Serialize)]
pub struct SendAnswer {
    message: SentJson,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    marked_read: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    missed: Option<MissedJson>,
}

pub fn send<S>(source: &S, query: &SendQuery) -> Result<SendAnswer, AgentError>
where
    S: ChatDirectory
        + GlobalSearchSource
        + AccountSource
        + MessageLocator
        + MessagesSource
        + MessageDelivery
        + ChatLifecycle
        + ChatReadMarker
        + ForumTopicsSource,
{
    let chat = query.chat.resolve(source)?;
    let chat_id = chat.chat_id;
    let topic_id = match query.reply_to {
        Some(message_id) => history::locate(source, chat_id, message_id)?.topic_id,
        None => None,
    };

    // The chat as it is before the message goes out: what is unread now is
    // what the send marks as read.
    let before = source.chat_summary(chat_id);
    let missed = match &before {
        Some(summary) if !summary.is_forum && summary.unread_count > 0 => {
            Some(missed(source, chat_id, summary.unread_count)?)
        }
        _ => None,
    };

    let outgoing = OutgoingText {
        chat_id,
        topic_id,
        text: &query.text,
        reply_to_message_id: query.reply_to,
    };
    let delivery = source
        .deliver(outgoing, DELIVERY_WAIT)
        .map_err(|error| match error {
            DeliveryError::RateLimited {
                retry_after_seconds,
            } => AgentError::rate_limited(retry_after_seconds),
            DeliveryError::Refused(reason) => {
                AgentError::internal(format!("Telegram refused the message: {reason}"))
            }
            DeliveryError::Unavailable => {
                AgentError::internal("Telegram did not take the message.")
            }
        })?;
    let (id, timestamp_ms, status) = match delivery {
        Delivery::Confirmed {
            message_id,
            timestamp_ms,
        } => (Some(message_id), timestamp_ms, SendStatus::Sent),
        Delivery::Unconfirmed { timestamp_ms } => (None, timestamp_ms, SendStatus::Pending),
    };
    tracing::info!("{}", write_log_line("send", chat_id, id));

    let marked_read = before.is_some_and(|summary| mark_chat_read(source, &summary).is_ok());

    Ok(SendAnswer {
        message: SentJson {
            id,
            date: LocalTime::from_unix_millis(timestamp_ms).map(LocalTime::rfc3339_utc),
            status,
        },
        marked_read,
        missed,
    })
}

/// The newest of the `unread_count` unread messages of a chat, oldest first.
fn missed<S>(source: &S, chat_id: i64, unread_count: u32) -> Result<MissedJson, AgentError>
where
    S: MessagesSource + ChatDirectory,
{
    let limit = (unread_count as usize).min(MISSED_LIMIT);
    let messages = history::list(source, chat_id, limit, HistoryPart::Latest)?
        .into_iter()
        .filter(|message| !message.is_outgoing)
        .map(|message| {
            let context = MessageContext {
                chat_id,
                topic_id: None,
                full_text: false,
            };
            MessageJson::new(source, message, context)
        })
        .collect();

    Ok(MissedJson {
        count: unread_count,
        messages,
    })
}
