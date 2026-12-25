//! What only agent commands ask of TDLib.

use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use tdlib_rs::enums::{ChatList, MessageTopic};

use crate::{
    domain::chat::ChatSummary,
    telegram::{tdlib_client::TdLibError, tdlib_updates::TdLibUpdate},
    usecases::agent::{
        Delivery, DeliveryError, MessageHit, MessageHits, MessageSearchUnavailable, OutgoingText,
    },
};

use super::{
    chat_list::build_summaries_from_ids, message_resolution::map_message, TdLibAuthBackend,
};

const FLOOD_LIMIT_CODE: i32 = 429;

impl TdLibAuthBackend {
    /// Summarizes one chat as a chat list would, whether or not it is in one.
    pub fn chat_summary(&self, chat_id: i64) -> Option<ChatSummary> {
        build_summaries_from_ids(&*self.client, &ChatList::Main, vec![chat_id], false).pop()
    }

    /// Finds a page of messages via `searchChatMessages`, or `searchMessages`
    /// without a chat. The cursor of a page is the `next_from_message_id` or
    /// the `next_offset` of the page before.
    pub fn find_message_hits(
        &self,
        chat_id: Option<i64>,
        text: &str,
        cursor: &str,
        limit: usize,
    ) -> Result<MessageHits, MessageSearchUnavailable> {
        let limit = i32::try_from(limit).unwrap_or(i32::MAX);
        let (messages, next_cursor) = match chat_id {
            Some(chat_id) => {
                let from_message_id = cursor.parse().unwrap_or(0);
                self.client
                    .search_chat_messages(chat_id, None, text, None, from_message_id, limit)
                    .map(|found| {
                        let next = Some(found.next_from_message_id).filter(|&id| id != 0);
                        (found.messages, next.map(|id| id.to_string()))
                    })
            }
            None => self
                .client
                .search_messages(text, cursor, limit)
                .map(|found| {
                    let next = Some(found.next_offset).filter(|offset| !offset.is_empty());
                    (found.messages, next)
                }),
        }
        .map_err(|error| {
            tracing::warn!(error = %error, "agent command: message search failed");
            MessageSearchUnavailable
        })?;

        let hits = messages
            .iter()
            .filter_map(|raw| {
                let chat = self.found_chat(raw.chat_id)?;
                let topic_id = match &raw.topic_id {
                    Some(MessageTopic::Forum(topic)) if chat.is_forum => Some(topic.forum_topic_id),
                    _ => None,
                };
                Some(MessageHit {
                    chat,
                    topic_id,
                    message: map_message(&*self.client, raw),
                })
            })
            .collect();

        Ok(MessageHits { hits, next_cursor })
    }

    /// Sends plain text via `sendMessage` and waits for
    /// `updateMessageSendSucceeded` or `updateMessageSendFailed` of the
    /// message. `updates` must have been taken before the call, so that
    /// neither update is missed.
    pub fn deliver_text(
        &self,
        message: OutgoingText<'_>,
        updates: &Receiver<TdLibUpdate>,
        wait: Duration,
    ) -> Result<Delivery, DeliveryError> {
        let queued = self
            .client
            .send_message(
                message.chat_id,
                message.topic_id,
                message.text,
                message.reply_to_message_id,
            )
            .map_err(|error| match error {
                TdLibError::Request { code, message } => refusal(code, message, 0.0),
                error => {
                    tracing::warn!(error = %error, "agent command: sendMessage failed");
                    DeliveryError::Unavailable
                }
            })?;

        let timestamp_ms = i64::from(queued.date) * 1000;
        if queued.sending_state.is_none() {
            return Ok(Delivery::Confirmed {
                message_id: queued.id,
                timestamp_ms,
            });
        }
        match await_delivery(updates, queued.id, wait) {
            Some(Outcome::Sent {
                message_id,
                timestamp_ms,
            }) => Ok(Delivery::Confirmed {
                message_id,
                timestamp_ms,
            }),
            Some(Outcome::Failed { message_id, error }) => {
                // A failed message stays in the chat until it is deleted,
                // and an agent that retries would pile them up.
                if let Err(error) =
                    self.client
                        .delete_messages(message.chat_id, vec![message_id], false)
                {
                    tracing::warn!(error = %error, "agent command: a failed message was not deleted");
                }
                Err(error)
            }
            None => Ok(Delivery::Unconfirmed { timestamp_ms }),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Sent {
        message_id: i64,
        timestamp_ms: i64,
    },
    /// `message_id` is the ID of the failed message.
    Failed {
        message_id: i64,
        error: DeliveryError,
    },
}

/// How the sending of the message TDLib queued under `queued_id` ended;
/// `None` when TDLib has not told within `wait`.
fn await_delivery(
    updates: &Receiver<TdLibUpdate>,
    queued_id: i64,
    wait: Duration,
) -> Option<Outcome> {
    let deadline = Instant::now() + wait;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match updates.recv_timeout(left).ok()? {
            TdLibUpdate::MessageSendSucceeded {
                old_message_id,
                message_id,
                date,
                ..
            } if old_message_id == queued_id => {
                return Some(Outcome::Sent {
                    message_id,
                    timestamp_ms: i64::from(date) * 1000,
                })
            }
            TdLibUpdate::MessageSendFailed {
                old_message_id,
                message_id,
                code,
                message,
                retry_after,
                ..
            } if old_message_id == queued_id => {
                return Some(Outcome::Failed {
                    message_id,
                    error: refusal(code, message, retry_after),
                })
            }
            _ => {}
        }
    }
}

/// The flood limit names its wait in `retry_after` when a queued message
/// fails, and in the text ("Too Many Requests: retry after 35") when the
/// request itself does.
fn refusal(code: i32, message: String, retry_after: f64) -> DeliveryError {
    if code != FLOOD_LIMIT_CODE {
        return DeliveryError::Refused(message);
    }

    let from_update = Duration::try_from_secs_f64(retry_after)
        .map(|wait| wait.as_secs() + u64::from(wait.subsec_nanos() > 0))
        .ok()
        .filter(|&seconds| seconds > 0);
    let from_text = || {
        message
            .rsplit(|character: char| !character.is_ascii_digit())
            .find_map(|number| number.parse().ok())
    };
    DeliveryError::RateLimited {
        retry_after_seconds: from_update.or_else(from_text).unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    const WAIT: Duration = Duration::from_millis(100);

    fn succeeded(old_message_id: i64, message_id: i64) -> TdLibUpdate {
        TdLibUpdate::MessageSendSucceeded {
            chat_id: 1,
            old_message_id,
            message_id,
            date: 1_797_926_400,
        }
    }

    fn failed(old_message_id: i64, code: i32, message: &str, retry_after: f64) -> TdLibUpdate {
        TdLibUpdate::MessageSendFailed {
            chat_id: 1,
            old_message_id,
            message_id: old_message_id + 1000,
            code,
            message: message.to_owned(),
            retry_after,
        }
    }

    fn outcome(updates: Vec<TdLibUpdate>) -> Option<Outcome> {
        let (tx, rx) = mpsc::channel();
        for update in updates {
            tx.send(update).unwrap();
        }
        await_delivery(&rx, 7, WAIT)
    }

    #[test]
    fn the_confirmation_of_the_queued_message_gives_its_final_id_and_date() {
        let updates = vec![
            TdLibUpdate::ChatLastMessage { chat_id: 1 },
            succeeded(6, 600),
            succeeded(7, 700),
        ];

        assert_eq!(
            outcome(updates),
            Some(Outcome::Sent {
                message_id: 700,
                timestamp_ms: 1_797_926_400_000,
            })
        );
    }

    #[test]
    fn no_word_of_the_queued_message_within_the_wait_is_no_outcome() {
        assert_eq!(outcome(vec![succeeded(6, 600)]), None);
        assert_eq!(
            outcome(vec![failed(6, 400, "CHAT_WRITE_FORBIDDEN", 0.0)]),
            None
        );
    }

    #[test]
    fn a_refused_message_fails_with_the_reason_telegram_gives() {
        assert_eq!(
            outcome(vec![failed(7, 400, "CHAT_WRITE_FORBIDDEN", 0.0)]),
            Some(Outcome::Failed {
                message_id: 1007,
                error: DeliveryError::Refused("CHAT_WRITE_FORBIDDEN".to_owned()),
            })
        );
    }

    #[test]
    fn the_flood_limit_tells_how_long_to_wait() {
        let limited = |seconds| DeliveryError::RateLimited {
            retry_after_seconds: seconds,
        };

        assert_eq!(
            outcome(vec![failed(
                7,
                429,
                "Too Many Requests: retry after 35",
                34.2
            )]),
            Some(Outcome::Failed {
                message_id: 1007,
                error: limited(35),
            })
        );
        assert_eq!(
            refusal(429, "Too Many Requests: retry after 12".to_owned(), 0.0),
            limited(12)
        );
        assert_eq!(refusal(429, "FLOOD_WAIT".to_owned(), 0.0), limited(0));
    }
}
