//! Message jump: the messages panel opened on a given message, and the
//! history that then loads in both directions around it. See
//! `docs/features/message-jump.md`.

use crate::{
    domain::{
        message::{Message, MessageMedia, ReplyInfo},
        open_chat_state::OpenChatUiState,
    },
    usecases::background::{BackgroundError, TaskDispatcher},
};

use super::{
    chat_open::{self, OpenChatSync},
    chat_updates, key_dispatch, ShellCtx,
};

/// Loads the history around the jump target `message_id` into the open
/// chat, which the caller has already made the target's chat.
pub(super) fn start<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    message_id: i64,
) {
    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };
    ctx.state.open_chat_mut().start_jump(message_id);
    sync.messages_refresh_in_flight = true;
    let topic_id = ctx.state.open_chat().topic_id();
    ctx.dispatcher
        .dispatch_load_messages_around(chat_id, topic_id, message_id);
}

/// Drops the loaded history of the open chat and loads its latest messages.
pub(super) fn reload_latest_messages<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
) {
    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };
    ctx.state.open_chat_mut().start_reload();
    sync.messages_refresh_in_flight = true;
    let topic_id = ctx.state.open_chat().topic_id();
    ctx.dispatcher.dispatch_load_messages(chat_id, topic_id);
}

/// Shows a message being sent. Sending from a history that does not reach
/// the latest messages returns the panel to them, so they are loaded.
pub(super) fn add_pending_message<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    text: String,
    media: MessageMedia,
    reply_to: Option<ReplyInfo>,
) -> i64 {
    let was_at_latest = ctx.state.open_chat().at_latest();
    let pending_id = ctx
        .state
        .open_chat_mut()
        .add_pending_message(text, media, reply_to);
    if !was_at_latest {
        if let Some(chat_id) = ctx.state.open_chat().chat_id() {
            let topic_id = ctx.state.open_chat().topic_id();
            ctx.dispatcher.dispatch_load_messages(chat_id, topic_id);
        }
    }
    pending_id
}

/// The history around a message arrived: either the window of a pending
/// message jump, or a refresh of a history that does not reach the latest
/// messages.
pub(super) fn handle_messages_around_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    chat_id: i64,
    topic_id: Option<i32>,
    message_id: i64,
    result: Result<Vec<Message>, BackgroundError>,
) {
    sync.messages_refresh_in_flight = false;

    let open = ctx.state.open_chat();
    if open.chat_id() != Some(chat_id) || open.topic_id() != topic_id {
        tracing::debug!(
            chat_id,
            ?topic_id,
            "background: discarding stale history window (user navigated away)"
        );
        chat_updates::run_queued_messages_refresh(ctx, sync);
        return;
    }

    if open.pending_jump() == Some(message_id) {
        finish_jump(ctx, sync, chat_id, result);
    } else if open.ui_state() == OpenChatUiState::Ready && !open.at_latest() {
        match result {
            Ok(window) => {
                ctx.state.open_chat_mut().refresh_window(window);
                chat_open::mark_open_chat_messages_as_read(ctx);
                // The window may have moved the bottom of the history, which
                // makes a newer page in flight stale.
                maybe_load_newer_messages(ctx, sync);
            }
            Err(error) => {
                tracing::warn!(
                    chat_id,
                    code = error.code,
                    "background: history window refresh failed"
                );
            }
        }
    }

    // Runs after the window is applied: the queued refresh reloads the part
    // of the history the panel shows now.
    chat_updates::run_queued_messages_refresh(ctx, sync);
}

fn finish_jump<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    chat_id: i64,
    result: Result<Vec<Message>, BackgroundError>,
) {
    let window = match result {
        Ok(window) => window,
        Err(error) => {
            tracing::warn!(
                chat_id,
                code = error.code,
                "background: message jump load failed"
            );
            ctx.state.open_chat_mut().set_error();
            return;
        }
    };

    if !ctx.state.open_chat_mut().finish_jump(window) {
        tracing::debug!(
            chat_id,
            "background: jump target is not in its chat history"
        );
        ctx.state.set_notification("Message not found");
        reload_latest_messages(ctx, sync);
        return;
    }

    chat_open::mark_open_chat_messages_as_read(ctx);
    // TDLib may return fewer older neighbours than asked.
    key_dispatch::maybe_load_older_messages(ctx, sync);
    // A newer page is asked for wherever the target stands in its window:
    // only a page that brings nothing tells that the window already reaches
    // the latest messages, and until then the chat does not follow them.
    load_newer_messages(ctx, sync);
}

pub(super) fn maybe_load_newer_messages<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
) {
    if ctx.state.open_chat().needs_newer_messages() {
        load_newer_messages(ctx, sync);
    }
}

fn load_newer_messages<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>, sync: &mut OpenChatSync) {
    if sync.newer_messages_in_flight {
        return;
    }

    let open = ctx.state.open_chat();
    let (Some(chat_id), Some(from_message_id)) = (open.chat_id(), open.newest_message_id()) else {
        return;
    };

    sync.newer_messages_in_flight = true;
    ctx.dispatcher
        .dispatch_load_newer_messages(chat_id, open.topic_id(), from_message_id);
}

pub(super) fn handle_newer_messages_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    chat_id: i64,
    topic_id: Option<i32>,
    from_message_id: i64,
    result: Result<Vec<Message>, BackgroundError>,
) {
    sync.newer_messages_in_flight = false;

    let open = ctx.state.open_chat();
    if open.chat_id() != Some(chat_id)
        || open.topic_id() != topic_id
        || open.at_latest()
        || open.newest_message_id() != Some(from_message_id)
    {
        tracing::debug!(chat_id, "background: discarding stale newer messages");
        return;
    }

    match result {
        Ok(messages) => {
            tracing::debug!(
                chat_id,
                message_count = messages.len(),
                "background: newer messages loaded"
            );
            ctx.state.open_chat_mut().append_newer_messages(messages);
            chat_open::mark_open_chat_messages_as_read(ctx);
            maybe_load_newer_messages(ctx, sync);
        }
        Err(error) => {
            tracing::warn!(
                chat_id,
                code = error.code,
                "background: newer messages load failed"
            );
        }
    }
}
