use std::sync::{mpsc::Sender, Arc};

use crate::{
    domain::{message::MessageLocation, message_input_state::OutgoingForward},
    usecases::{
        forward_message::{ForwardMessageError, MessageForwarder},
        load_messages::MessagesSource,
        send_message::{send_message, MessageSender, SendMessageCommand},
    },
};

use super::{
    error_mapping::map_send_message_error, messaging::refresh_messages_after_send, BackgroundError,
    BackgroundTaskResult,
};

/// Error code of a forwarding Telegram refused because of the message itself.
pub const MESSAGE_NOT_FORWARDABLE: &str = "MESSAGE_NOT_FORWARDABLE";
const THREAD_SPAWN_FAILED: &str = "THREAD_SPAWN_FAILED";

pub(super) fn dispatch_check_forwardable<F: MessageForwarder + Send + Sync + 'static>(
    forwarder: &Arc<F>,
    tx: &Sender<BackgroundTaskResult>,
    message: MessageLocation,
) {
    let forwarder = Arc::clone(forwarder);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-check-forward".into())
        .spawn(move || {
            tracing::debug!("background: checking whether a message can be forwarded");
            let result = forwarder
                .can_be_forwarded(message)
                .map_err(|_| BackgroundError::new("MESSAGE_UNAVAILABLE"));

            let _ = tx.send(BackgroundTaskResult::ForwardabilityChecked { message, result });
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn forward check background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::ForwardabilityChecked {
            message,
            result: Err(BackgroundError::new(THREAD_SPAWN_FAILED)),
        });
    }
}

pub(super) fn dispatch_forward_message<
    F: MessageSender + MessageForwarder + Send + Sync + 'static,
    M: MessagesSource + Send + Sync + 'static,
>(
    forwarder: &Arc<F>,
    messages_source: &Arc<M>,
    tx: &Sender<BackgroundTaskResult>,
    chat_id: i64,
    topic_id: Option<i32>,
    forward: OutgoingForward,
) {
    let forwarder = Arc::clone(forwarder);
    let messages_source = Arc::clone(messages_source);
    let tx = tx.clone();
    let tx_fallback = tx.clone();

    let fallback_forward = forward.clone();
    let spawn_result = std::thread::Builder::new()
        .name("rtg-bg-forward-msg".into())
        .spawn(move || {
            tracing::debug!(chat_id, ?topic_id, "background: forwarding message");
            let comment = send_comment(forwarder.as_ref(), chat_id, topic_id, &forward);
            let comment_sent = forward.comment.is_some() && comment.is_ok();
            let result = comment
                .and_then(|()| forward_message(forwarder.as_ref(), chat_id, topic_id, &forward));
            let refresh = comment_sent || result.is_ok();

            let _ = tx.send(BackgroundTaskResult::MessageForwarded {
                chat_id,
                topic_id,
                forward: Box::new(forward),
                comment_sent,
                result,
            });

            if refresh {
                refresh_messages_after_send(&messages_source, &tx, chat_id, topic_id);
            }
        });

    if let Err(error) = spawn_result {
        tracing::error!(error = %error, "failed to spawn forward message background thread");
        let _ = tx_fallback.send(BackgroundTaskResult::MessageForwarded {
            chat_id,
            topic_id,
            forward: Box::new(fallback_forward),
            comment_sent: false,
            result: Err(BackgroundError::new(THREAD_SPAWN_FAILED)),
        });
    }
}

/// Sends the text typed with the forwarding, if any, as a message of its own.
fn send_comment(
    sender: &dyn MessageSender,
    chat_id: i64,
    topic_id: Option<i32>,
    forward: &OutgoingForward,
) -> Result<(), BackgroundError> {
    let Some(comment) = &forward.comment else {
        return Ok(());
    };
    let command = SendMessageCommand {
        chat_id,
        topic_id,
        text: comment.text.clone(),
        reply_to_message_id: None,
    };
    send_message(sender, command).map_err(|error| {
        tracing::warn!(chat_id, error = ?error, "background: send forward comment failed");
        BackgroundError::new(map_send_message_error(&error))
    })
}

fn forward_message(
    forwarder: &impl MessageForwarder,
    chat_id: i64,
    topic_id: Option<i32>,
    forward: &OutgoingForward,
) -> Result<(), BackgroundError> {
    let message = MessageLocation {
        chat_id: forward.forward.chat_id,
        message_id: forward.forward.message.id,
    };
    forwarder
        .forward_message(message, chat_id, topic_id)
        .map_err(|error| {
            tracing::warn!(chat_id, error = ?error, "background: forward message failed");
            BackgroundError::new(match error {
                ForwardMessageError::NotForwardable => MESSAGE_NOT_FORWARDABLE,
                ForwardMessageError::Source(_) => "FORWARD_MESSAGE_FAILED",
            })
        })
}
