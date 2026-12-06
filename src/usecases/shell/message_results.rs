use crate::{
    domain::{
        message::Message,
        message_input_state::OutgoingMessage,
        open_chat_state::{MessageSource, OpenChatState, OpenChatUiState},
    },
    usecases::background::{BackgroundError, TaskDispatcher},
};

use super::{
    chat_open::{self, OpenChatSync},
    chat_updates, ShellCtx,
};

pub(super) fn handle_messages_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    chat_id: i64,
    topic_id: Option<i32>,
    result: Result<Vec<Message>, BackgroundError>,
) {
    sync.messages_refresh_in_flight = false;
    chat_updates::run_queued_messages_refresh(ctx, sync);

    // Cache only chat-scoped results — the per-chat MessageCache cannot
    // express topic scope, so writing topic history under chat_id would
    // poison reads for the parent chat.
    if topic_id.is_none() {
        if let Ok(ref messages) = result {
            ctx.state
                .message_cache_mut()
                .put(chat_id, messages.clone(), true);
        }
    }

    if ctx.state.open_chat().chat_id() != Some(chat_id)
        || ctx.state.open_chat().topic_id() != topic_id
    {
        tracing::debug!(
            chat_id,
            ?topic_id,
            open_topic_id = ?ctx.state.open_chat().topic_id(),
            "background: discarding stale messages result (user navigated away)"
        );
        return;
    }
    if !expects_latest_messages(ctx.state.open_chat()) {
        tracing::debug!(
            chat_id,
            "background: discarding latest messages (history is elsewhere)"
        );
        return;
    }

    match result {
        Ok(messages) => {
            tracing::debug!(
                chat_id,
                message_count = messages.len(),
                "background: messages loaded"
            );
            if ctx.state.open_chat().ui_state() == OpenChatUiState::Ready {
                ctx.state.open_chat_mut().update_messages(messages);
            } else {
                ctx.state.open_chat_mut().set_ready(messages);
                ctx.state
                    .open_chat_mut()
                    .set_message_source(MessageSource::Live);
            }
            chat_open::mark_open_chat_messages_as_read(ctx);
        }
        Err(error) => {
            tracing::warn!(
                chat_id,
                code = error.code,
                "background: messages load failed"
            );
            ctx.state.open_chat_mut().set_error();
        }
    }
}

pub(super) fn handle_older_messages_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    chat_id: i64,
    topic_id: Option<i32>,
    from_message_id: i64,
    result: Result<Vec<Message>, BackgroundError>,
) {
    sync.older_messages_in_flight = false;

    if ctx.state.open_chat().chat_id() != Some(chat_id)
        || ctx.state.open_chat().topic_id() != topic_id
        || ctx.state.open_chat().oldest_message_id() != Some(from_message_id)
    {
        return;
    }

    match result {
        Ok(messages) => {
            tracing::debug!(
                chat_id,
                message_count = messages.len(),
                "background: older messages loaded"
            );
            ctx.state.open_chat_mut().prepend_older_messages(messages);
        }
        Err(error) => {
            tracing::warn!(
                chat_id,
                code = error.code,
                "background: older messages load failed"
            );
        }
    }
}

pub(super) fn handle_message_sent<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat_id: i64,
    topic_id: Option<i32>,
    message: OutgoingMessage,
    result: Result<(), BackgroundError>,
) {
    match result {
        Ok(()) => {
            tracing::debug!(chat_id, "background: message sent successfully");
        }
        Err(error) => {
            tracing::warn!(
                chat_id,
                code = error.code,
                "background: send message failed"
            );
            ctx.state.open_chat_mut().remove_message(message.pending_id);
            // The reply target exists only in its own conversation; restored
            // elsewhere, a retry would reply to an unrelated message id.
            let still_open = ctx.state.open_chat().chat_id() == Some(chat_id)
                && ctx.state.open_chat().topic_id() == topic_id;
            ctx.state
                .message_input_mut()
                .restore_failed_send(&message.text, message.reply_to.filter(|_| still_open));
        }
    }
}

pub(super) fn handle_message_edited<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat_id: i64,
    message_id: i64,
    original_text: String,
    result: Result<(), BackgroundError>,
) {
    match result {
        Ok(()) => {
            tracing::debug!(
                chat_id,
                message_id,
                "background: message edited successfully"
            );
        }
        Err(error) => {
            tracing::warn!(
                chat_id,
                message_id,
                code = error.code,
                "background: edit message failed"
            );
            if ctx.state.open_chat().chat_id() == Some(chat_id) {
                ctx.state
                    .open_chat_mut()
                    .update_message_text(message_id, original_text);
            }
            ctx.state.set_notification("Edit failed");
        }
    }
}

pub(super) fn handle_message_sent_refresh_completed<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    chat_id: i64,
    topic_id: Option<i32>,
    result: Result<Vec<Message>, BackgroundError>,
) {
    sync.messages_refresh_in_flight = false;
    chat_updates::run_queued_messages_refresh(ctx, sync);

    // Same caching rule as MessagesLoaded — topic-scoped refresh results
    // must not leak into the per-chat cache.
    if topic_id.is_none() {
        if let Ok(ref messages) = result {
            ctx.state
                .message_cache_mut()
                .put(chat_id, messages.clone(), true);
        }
    }

    if ctx.state.open_chat().chat_id() != Some(chat_id)
        || ctx.state.open_chat().topic_id() != topic_id
        || !expects_latest_messages(ctx.state.open_chat())
    {
        return;
    }

    match result {
        Ok(messages) => {
            tracing::debug!(
                chat_id,
                message_count = messages.len(),
                "background: messages refreshed after send"
            );
            ctx.state.open_chat_mut().set_ready(messages);
            ctx.state.open_chat_mut().set_refreshing(false);
            ctx.state
                .open_chat_mut()
                .set_message_source(MessageSource::Live);
            chat_open::mark_open_chat_messages_as_read(ctx);
        }
        Err(error) => {
            tracing::warn!(
                chat_id,
                code = error.code,
                "background: message refresh after send failed"
            );
            ctx.state.open_chat_mut().set_refreshing(false);
        }
    }
}

pub(super) fn handle_messages_prefetched<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    chat_id: i64,
    result: Result<Vec<Message>, BackgroundError>,
) {
    if sync.prefetch_in_flight == Some(chat_id) {
        sync.prefetch_in_flight = None;
    }

    if let Ok(messages) = result {
        if !messages.is_empty() {
            tracing::debug!(
                chat_id,
                count = messages.len(),
                "background: prefetched messages cached"
            );
            ctx.state.message_cache_mut().put(chat_id, messages, true);
        }
    }

    // If the user opened this chat while the prefetch was in-flight
    // and the chat is still in Loading state, populate it from cache
    // (only if it meets the smart display threshold).
    let min_msgs = sync.min_display_messages;
    if ctx.state.open_chat().chat_id() == Some(chat_id)
        && ctx.state.open_chat().ui_state() == OpenChatUiState::Loading
        && ctx.state.open_chat().pending_jump().is_none()
    {
        if let Some(cached) = ctx
            .state
            .message_cache_mut()
            .get(chat_id)
            .filter(|m| m.len() >= min_msgs)
        {
            let msgs = cached.to_vec();
            ctx.state.open_chat_mut().set_ready(msgs);
            ctx.state.open_chat_mut().set_refreshing(true);
            ctx.state
                .open_chat_mut()
                .set_message_source(MessageSource::Cache);
            chat_open::mark_open_chat_messages_as_read(ctx);
        }
    }
}

/// Whether the open chat shows, or is loading, its latest messages: after a
/// message jump it does not, and latest messages loaded before the jump must
/// not replace the history around its target.
fn expects_latest_messages(open_chat: &OpenChatState) -> bool {
    open_chat.pending_jump().is_none() && open_chat.at_latest()
}
