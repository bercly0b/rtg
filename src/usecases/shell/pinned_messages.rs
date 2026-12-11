use crate::{
    domain::{
        chat::ChatType,
        global_search_state::{FoundMessagesPage, SearchedChat},
        pinned_messages_state::PinnedMessagesState,
    },
    usecases::background::{BackgroundError, TaskDispatcher},
};

use super::{chat_open::OpenChatSync, message_jump, ShellCtx};

const NO_PINNED_MESSAGES: &str = "No pinned messages";

/// The open chat, or the open forum topic, as pinned messages are asked for.
/// `None` for a secret chat: Telegram pins nothing there.
fn open_chat_scope<D: TaskDispatcher>(ctx: &ShellCtx<'_, D>) -> Option<SearchedChat> {
    let open = ctx.state.open_chat();
    let chat_id = open.chat_id()?;
    (open.chat_type() != ChatType::Secret).then_some(SearchedChat {
        chat_id,
        topic_id: open.topic_id(),
    })
}

/// Asks how many pinned messages the open chat, or the open topic, has, for
/// the pin indicator.
pub(super) fn request_count<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    if let Some(chat) = open_chat_scope(ctx) {
        ctx.dispatcher.dispatch_pinned_message_count(chat);
    }
}

/// A message of `chat_id` was pinned or unpinned: the open chat counts again.
pub(super) fn handle_pinned_messages_changed<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat_id: i64,
) {
    if ctx.state.open_chat().chat_id() == Some(chat_id) {
        request_count(ctx);
    }
}

pub(super) fn handle_count_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat: SearchedChat,
    result: Result<u32, BackgroundError>,
) {
    if open_chat_scope(ctx) != Some(chat) {
        return;
    }
    match result {
        Ok(count) => ctx.state.open_chat_mut().set_pinned_message_count(count),
        Err(error) => {
            tracing::debug!(code = error.code, "background: pinned message count failed");
        }
    }
}

/// Opens the popup of the pinned messages of the open chat, or of the open
/// forum topic, and asks for its first page.
pub(super) fn open_pinned_messages<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let open = ctx.state.open_chat();
    if !open.is_open() {
        return;
    }
    let Some(chat) = open_chat_scope(ctx) else {
        ctx.state
            .set_notification("Pinned messages are not available in secret chats");
        return;
    };
    if open.pinned_message_count() == Some(0) {
        ctx.state.set_notification(NO_PINNED_MESSAGES);
        return;
    }
    let topic_name = chat.topic_id.map(|topic_id| {
        let topic = ctx.state.forum_topic_list()?.find_topic(topic_id);
        Some(topic?.name.clone())
    });
    let topic_name = topic_name.map(|name| name.unwrap_or_else(|| open.chat_title().to_owned()));

    ctx.state
        .open_pinned_messages(PinnedMessagesState::loading(chat, topic_name));
    ctx.dispatcher.dispatch_pinned_messages(chat, String::new());
}

pub(super) fn handle_pinned_messages_key<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    key: &str,
) {
    let Some(pinned) = ctx.state.pinned_messages_mut() else {
        return;
    };
    match key {
        "j" | "down" => {
            pinned.select_next();
            if let Some(offset) = pinned.request_more() {
                ctx.dispatcher
                    .dispatch_pinned_messages(pinned.chat(), offset);
            }
        }
        "k" | "up" => pinned.select_previous(),
        "enter" => {
            if let Some(message) = pinned.selected().cloned() {
                ctx.state.close_pinned_messages();
                message_jump::jump_to_found_message(ctx, sync, message);
            }
        }
        "q" | "esc" => ctx.state.close_pinned_messages(),
        _ => {}
    }
}

/// A page goes to the popup that waits for it; a failure closes the popup.
pub(super) fn handle_pinned_messages_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat: SearchedChat,
    offset: &str,
    result: Result<FoundMessagesPage, BackgroundError>,
) {
    let Some(pinned) = ctx
        .state
        .pinned_messages_mut()
        .filter(|pinned| pinned.chat() == chat && pinned.awaits(offset))
    else {
        tracing::debug!("background: discarding a page of pinned messages nobody waits for");
        return;
    };
    let page = match result {
        Ok(page) => page,
        Err(error) => {
            tracing::warn!(code = error.code, "background: pinned messages failed");
            ctx.state.close_pinned_messages();
            ctx.state.set_notification("Could not load pinned messages");
            return;
        }
    };
    pinned.apply_page(page);
    if !pinned.messages().is_empty() {
        return;
    }
    // TDLib may return a page without messages that is not the last one;
    // the user has no row to walk to in order to ask for the next.
    match pinned.request_more() {
        Some(offset) => ctx.dispatcher.dispatch_pinned_messages(chat, offset),
        None => {
            ctx.state.close_pinned_messages();
            ctx.state.set_notification(NO_PINNED_MESSAGES);
        }
    }
}
