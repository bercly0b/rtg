//! Message jump: the messages panel opened on a given message, and the
//! history that then loads in both directions around it. See
//! `docs/features/message-jump.md`.

use crate::{
    domain::{
        global_search_state::FoundMessage,
        message::{Message, MessageLocation, MessageMedia, ReplyInfo},
        open_chat_state::OpenChatUiState,
        shell_state::ActivePane,
    },
    usecases::background::{BackgroundError, TaskDispatcher, MESSAGE_NOT_FOUND},
};

use super::{
    chat_open::{self, OpenChatSync},
    chat_updates, forum, key_dispatch, ShellCtx,
};

/// A lookup of a jump target in flight and the message the user asked for
/// the jump from: it happens only if that message is still selected.
pub(super) struct PendingJumpTarget {
    target: MessageLocation,
    from_chat_id: i64,
    from_topic_id: Option<i32>,
    from_message_id: i64,
}

/// Message jump from the selected message to the one it answers or, for a
/// forwarded message that is not a reply, to its original. A target loaded
/// in the open chat takes the selection at once; any other is looked up
/// first, so that a jump that cannot happen leaves the panel as it is.
pub(super) fn jump_to_reply_or_forward<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
) {
    // Whatever this jump comes to, it replaces the one still being looked up.
    sync.pending_jump_target = None;

    let open = ctx.state.open_chat();
    let (Some(chat_id), Some(message)) = (open.chat_id(), open.selected_message()) else {
        return;
    };
    let from_message_id = message.id;
    let target = match (&message.reply_to, &message.forward_info) {
        (Some(reply), _) => reply.target,
        (None, Some(forward)) => forward.origin,
        (None, None) => {
            ctx.state
                .set_notification("Not a reply or a forwarded message");
            return;
        }
    };
    let Some(target) = target else {
        ctx.state.set_notification("Message unavailable");
        return;
    };

    if target.chat_id == chat_id && ctx.state.open_chat_mut().select_message(target.message_id) {
        return;
    }

    sync.pending_jump_target = Some(PendingJumpTarget {
        target,
        from_chat_id: chat_id,
        from_topic_id: ctx.state.open_chat().topic_id(),
        from_message_id,
    });
    ctx.dispatcher.dispatch_locate_message(target);
}

/// Jumps to the looked up target, unless the user has moved on since asking:
/// a late answer must not override what they did meanwhile.
pub(super) fn handle_message_located<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    location: MessageLocation,
    result: Result<FoundMessage, BackgroundError>,
) {
    let Some(pending) = sync
        .pending_jump_target
        .take_if(|pending| pending.target == location)
    else {
        tracing::debug!("background: discarding superseded jump target");
        return;
    };

    let open = ctx.state.open_chat();
    if ctx.state.active_pane() != ActivePane::Messages
        || open.chat_id() != Some(pending.from_chat_id)
        || open.topic_id() != pending.from_topic_id
        || open.selected_message().map(|message| message.id) != Some(pending.from_message_id)
    {
        tracing::debug!("background: discarding stale jump target (user moved on)");
        return;
    }

    match result {
        Ok(message) => jump_to_found_message(ctx, sync, message),
        Err(error) if error.code == MESSAGE_NOT_FOUND => {
            ctx.state.set_notification("Message not found");
        }
        Err(error) => {
            tracing::debug!(code = error.code, "background: jump target is unavailable");
            ctx.state.set_notification("Message unavailable");
        }
    }
}

/// Message jump to `message`: its chat, or its forum topic, opens on it. The
/// chat may be in no chat list; when the active list holds it, the selection
/// moves to it.
pub(super) fn jump_to_found_message<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    message: FoundMessage,
) {
    let FoundMessage {
        chat,
        message_id,
        topic_id,
        ..
    } = message;

    let entered_forum = ctx
        .state
        .forum_topic_list()
        .map(|list| list.parent_chat_id());
    // The topic list of the forum the user is leaving would otherwise keep
    // covering the chat list.
    if entered_forum.is_some_and(|forum_id| forum_id != chat.chat_id) {
        forum::leave_forum(ctx, sync);
    }
    ctx.state.chat_list_mut().select_chat(chat.chat_id);

    match topic_id.filter(|_| chat.is_forum) {
        Some(topic_id) => {
            if entered_forum != Some(chat.chat_id) {
                forum::enter_forum(ctx, sync, chat.chat_id, chat.title.clone());
            }
            forum::jump_into_topic(ctx, sync, chat.chat_id, topic_id, chat.title, message_id);
            // Names the topic when its forum was entered before; otherwise
            // the name comes with the topic list `enter_forum` asked for.
            forum::title_open_topic(ctx);
        }
        None if !chat.is_forum => chat_open::jump_into_chat(
            ctx,
            sync,
            chat.chat_id,
            chat.title,
            chat.chat_type,
            message_id,
        ),
        None => chat_open::open_chat(
            ctx,
            sync,
            chat.chat_id,
            chat.title,
            chat.chat_type,
            chat.is_forum,
        ),
    }
}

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
