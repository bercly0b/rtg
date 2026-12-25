//! Forwarding: `f` prepares the selected message at the input, the user
//! opens the chat to forward it to, and Enter sends it there.

use crate::{
    domain::{
        chat::ChatType,
        message::{MessageLocation, MessageMedia, MessageStatus},
        message_input_state::{ForwardContext, OutgoingForward, OutgoingMessage},
        shell_state::ActivePane,
    },
    usecases::background::{BackgroundError, TaskDispatcher, MESSAGE_NOT_FORWARDABLE},
};

use super::{
    chat_open::{self, OpenChatSync},
    message_jump, ShellCtx,
};

const NOT_FORWARDABLE: &str = "Message cannot be forwarded";

/// Asks Telegram whether the selected message can be forwarded; the
/// forwarding is prepared when the answer arrives.
pub(super) fn forward_selected_message<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let open = ctx.state.open_chat();
    let (Some(chat_id), Some(message)) = (open.chat_id(), open.selected_message()) else {
        return;
    };
    let refusal = match message.status {
        MessageStatus::Delivered => None,
        MessageStatus::Sending => Some("Message is not sent yet"),
        MessageStatus::NotSent => Some("Message is not sent"),
    };
    if let Some(refusal) = refusal {
        ctx.state.set_notification(refusal);
        return;
    }
    ctx.dispatcher.dispatch_check_forwardable(MessageLocation {
        chat_id,
        message_id: message.id,
    });
}

/// Prepares the forwarding of the checked message and moves the focus to the
/// chat list, unless the user has moved on from that message meanwhile.
pub(super) fn handle_forwardability_checked<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    location: MessageLocation,
    result: Result<bool, BackgroundError>,
) {
    let open = ctx.state.open_chat();
    let message = open
        .selected_message()
        .filter(|message| message.id == location.message_id)
        .filter(|_| open.chat_id() == Some(location.chat_id))
        .filter(|_| ctx.state.active_pane() == ActivePane::Messages);
    let Some(message) = message else {
        tracing::debug!("background: discarding stale forward check (user moved on)");
        return;
    };

    match result {
        Ok(true) => {
            let forward = ForwardContext {
                chat_id: location.chat_id,
                message: message.clone(),
            };
            ctx.state.message_input_mut().set_forward(forward);
            chat_open::back_to_chat_list(ctx, sync);
            ctx.state.set_notification("Choose a chat to forward to");
        }
        Ok(false) => ctx.state.set_notification(NOT_FORWARDABLE),
        Err(error) => {
            tracing::debug!(code = error.code, "background: forward check failed");
            ctx.state.set_notification("Message unavailable");
        }
    }
}

/// Called when a key has taken the focus from the chat list into the
/// messages panel, that is, has opened a chat or a forum topic. With a
/// forwarding prepared the focus goes on into the input, where Enter sends
/// it; a chat that cannot be written to says so and the forwarding stays.
pub(super) fn focus_input_in_opened_chat<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    if ctx.state.message_input().forward().is_none()
        || ctx.state.active_pane() != ActivePane::Messages
    {
        return;
    }
    if ctx.state.open_chat().chat_type() == ChatType::Channel {
        ctx.state.set_notification("Channel is read-only");
    } else if ctx.state.open_topic_is_closed() {
        ctx.state.set_notification("Topic is closed");
    } else {
        ctx.state.set_active_pane(ActivePane::MessageInput);
    }
}

/// `Esc` in the chat list or the topic list drops the prepared forwarding.
/// Returns `false` when the key is not that and goes on through the keymap.
pub(super) fn cancel_prepared_forward<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    key: &str,
) -> bool {
    if key != "esc"
        || ctx.state.active_pane() != ActivePane::ChatList
        || ctx.state.message_input().forward().is_none()
    {
        return false;
    }
    ctx.state.message_input_mut().clear_forward();
    ctx.state.set_notification("Forwarding cancelled");
    true
}

/// Sends the prepared forwarding into the open chat. The text in the input
/// goes first, as a message of its own; both show up at once as being sent.
/// A forwarding without a comment takes the focus back to the messages.
pub(super) fn send_prepared_forward<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };
    let text = ctx.state.message_input().text().trim().to_owned();
    let Some(forward) = ctx.state.message_input_mut().take_forward() else {
        return;
    };
    ctx.state.message_input_mut().clear();

    let comment = (!text.is_empty()).then(|| OutgoingMessage {
        pending_id: message_jump::add_pending_message(ctx, text.clone(), MessageMedia::None, None),
        text,
        reply_to: None,
    });
    let pending_id = message_jump::add_pending_message(
        ctx,
        forward.message.text.clone(),
        forward.message.media,
        None,
    );
    ctx.state
        .open_chat_mut()
        .set_pending_forwarded_from(pending_id, forward.author().to_owned());

    // Without a comment the user was in the input only because opening the
    // chat put them there.
    if comment.is_none() {
        ctx.state.set_active_pane(ActivePane::Messages);
    }

    let topic_id = ctx.state.open_chat().topic_id();
    ctx.dispatcher.dispatch_forward_message(
        chat_id,
        topic_id,
        OutgoingForward {
            pending_id,
            forward,
            comment,
        },
    );
}

/// On failure rolls the pending messages back and puts the forwarding, with
/// its comment if that was not sent, back into the input for a retry.
pub(super) fn handle_message_forwarded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat_id: i64,
    topic_id: Option<i32>,
    forward: OutgoingForward,
    comment_sent: bool,
    result: Result<(), BackgroundError>,
) {
    let Err(error) = result else {
        tracing::debug!(chat_id, "background: message forwarded successfully");
        return;
    };
    tracing::warn!(
        chat_id,
        code = error.code,
        "background: forward message failed"
    );
    ctx.state
        .set_notification(if error.code == MESSAGE_NOT_FORWARDABLE {
            NOT_FORWARDABLE
        } else {
            "Failed to forward the message"
        });

    let unsent_comment = forward.comment.filter(|_| !comment_sent);
    // Pending ids mean something only in the conversation they were added to.
    if ctx.state.open_chat().chat_id() == Some(chat_id)
        && ctx.state.open_chat().topic_id() == topic_id
    {
        let open_chat = ctx.state.open_chat_mut();
        open_chat.remove_message(forward.pending_id);
        if let Some(comment) = &unsent_comment {
            open_chat.remove_message(comment.pending_id);
        }
    }
    ctx.state.message_input_mut().restore_failed_forward(
        forward.forward,
        unsent_comment.as_ref().map(|comment| comment.text.as_str()),
    );
}
