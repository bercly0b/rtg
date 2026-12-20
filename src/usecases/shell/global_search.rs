use std::time::Instant;

use crate::{
    domain::{
        chat::ChatType,
        events::KeyInput,
        global_search_state::{
            ChatScope, FoundChat, FoundMessage, FoundMessagesPage, SearchHit, SearchedChat,
            UsernameLookup,
        },
    },
    usecases::background::{BackgroundError, TaskDispatcher},
};

use super::{
    chat_open::{self, OpenChatSync},
    message_jump, ShellCtx,
};

/// What Enter opens, taken out of the popup before it closes.
enum Target {
    Chat(FoundChat),
    Message(FoundMessage),
}

/// Opens the in-chat search of the open chat, or of the open forum topic:
/// the one remembered since the popup was last closed, or an empty one.
pub(super) fn open_in_chat_search<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let open = ctx.state.open_chat();
    let Some(chat_id) = open.chat_id() else {
        return;
    };
    if open.chat_type() == ChatType::Secret {
        ctx.state
            .set_notification("Search is not available in secret chats");
        return;
    }
    let topic_id = open.topic_id();
    let topic = topic_id.and_then(|topic_id| ctx.state.forum_topic_list()?.find_topic(topic_id));
    let title = topic.map_or_else(|| open.chat_title().to_owned(), |topic| topic.name.clone());
    ctx.state
        .open_in_chat_search(SearchedChat { chat_id, topic_id }, title);
}

pub(super) fn handle_global_search_key<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    key: &KeyInput,
) {
    let Some(search) = ctx.state.global_search_mut() else {
        return;
    };
    match (key.key.as_str(), key.ctrl) {
        ("j", true) | ("down", _) => {
            search.select_next();
            if let (Some(offset), Some(query)) =
                (search.request_more_messages(), search.search_text())
            {
                ctx.dispatcher.dispatch_search_messages(
                    search.searched_chat(),
                    query.to_owned(),
                    offset,
                );
            }
        }
        ("k", true) | ("up", _) => search.select_previous(),
        ("backspace", _) => {
            search.delete_char_before(Instant::now());
            search_known_chats(ctx);
        }
        ("esc", _) => ctx.state.close_global_search(),
        ("enter", _) => {
            let target = search.selected().map(|hit| match hit {
                SearchHit::Chat(chat) => Target::Chat(chat.clone()),
                SearchHit::Message(message) => Target::Message(message.clone()),
            });
            if let Some(target) = target {
                ctx.state.close_global_search();
                open_target(ctx, sync, target);
            }
        }
        (ch, false) if ch.chars().count() == 1 => {
            if let Some(ch) = ch.chars().next() {
                search.insert_char(ch, Instant::now());
                search_known_chats(ctx);
            }
        }
        _ => {}
    }
}

/// Known chats are found without the server, so global search looks for
/// them on every change of the query.
fn search_known_chats<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let Some(search) = ctx.state.global_search() else {
        return;
    };
    if let (None, Some(query)) = (search.searched_chat(), search.search_text()) {
        ctx.dispatcher
            .dispatch_search_chats(query.to_owned(), ChatScope::Known);
    }
}

/// Sends the requests that need the server once the user has stopped typing.
/// An in-chat search closed during the pause is still searched for: it is
/// shown again as it was.
pub(super) fn send_due_network_search<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    for search in ctx.state.searches_mut() {
        if !search.take_due_network_search(Instant::now()) {
            continue;
        }
        let Some(query) = search.search_text() else {
            continue;
        };
        let chat = search.searched_chat();
        if chat.is_none() {
            for scope in ChatScope::NETWORK {
                ctx.dispatcher
                    .dispatch_search_chats(query.to_owned(), scope);
            }
            ctx.dispatcher.dispatch_look_up_username(query.to_owned());
        }
        ctx.dispatcher
            .dispatch_search_messages(chat, query.to_owned(), String::new());
    }
}

/// A failed request counts as one that found no chats, so that the other
/// sections stay as they are; the failure is reported in the status bar.
pub(super) fn handle_chats_found<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    query: &str,
    scope: ChatScope,
    result: Result<Vec<FoundChat>, BackgroundError>,
) {
    let Some(search) = ctx.state.global_search_mut() else {
        return;
    };
    let failure = result.as_ref().err().map(|error| error.code);
    if !search.apply_chats(query, scope, result.unwrap_or_default()) {
        tracing::debug!(
            ?scope,
            "background: discarding stale result of a search for chats"
        );
        return;
    }
    if let Some(code) = failure {
        tracing::warn!(?scope, code, "background: search for chats failed");
        ctx.state.set_notification(match scope {
            ChatScope::Known | ChatScope::Server => "Could not search chats",
            ChatScope::Contacts => "Could not search contacts",
            ChatScope::Public => "Could not search public chats",
        });
    }
}

/// `username` is the one `query` asks for, `None` when it asks for none. A
/// failed lookup counts as one that was not asked for, so that the sections
/// stay as they are; the failure is reported in the status bar.
pub(super) fn handle_username_looked_up<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    query: &str,
    username: Option<String>,
    result: Result<Option<FoundChat>, BackgroundError>,
) {
    let Some(search) = ctx.state.global_search_mut() else {
        return;
    };
    let failure = result.as_ref().err().map(|error| error.code);
    let lookup = match (result, &username) {
        (Ok(Some(chat)), _) => Some(UsernameLookup::Found(chat)),
        (Ok(None), Some(username)) => Some(UsernameLookup::NotFound(username.clone())),
        _ => None,
    };
    if !search.apply_username_lookup(query, lookup) {
        tracing::debug!("background: discarding stale answer of a username lookup");
        return;
    }
    if let Some(code) = failure {
        tracing::warn!(code, "background: username lookup failed");
        let asked = username.map_or_else(|| query.to_owned(), |username| format!("@{username}"));
        ctx.state
            .set_notification(format!("Could not look up {asked}"));
    }
}

/// The answer goes to the search that asked: the open popup, or the in-chat
/// search remembered while its popup is closed.
pub(super) fn handle_messages_found<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat: Option<SearchedChat>,
    query: &str,
    offset: &str,
    result: Result<FoundMessagesPage, BackgroundError>,
) {
    let Some(search) = ctx
        .state
        .searches_mut()
        .find(|search| search.searched_chat() == chat)
    else {
        return;
    };
    let page = match result {
        Ok(page) => page,
        Err(error) => {
            if search.fail_messages(query, offset) {
                tracing::warn!(code = error.code, "background: message search failed");
                ctx.state.set_notification("Could not search messages");
            }
            return;
        }
    };
    let found_nothing = page.messages.is_empty();
    if !search.apply_messages(query, offset, page) {
        tracing::debug!("background: discarding stale message search result");
        return;
    }
    // TDLib may return a page without messages that is not the last one;
    // the user has no row to walk to in order to ask for the next.
    if found_nothing {
        if let Some(offset) = search.request_more_messages() {
            ctx.dispatcher
                .dispatch_search_messages(chat, query.to_owned(), offset);
        }
    }
}

/// Opens a found chat the way a mention is opened: the chat may be in no
/// chat list, and when the active list holds it the selection moves to it.
/// A message is a message jump.
fn open_target<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    target: Target,
) {
    match target {
        Target::Chat(chat) => {
            ctx.state.chat_list_mut().select_chat(chat.chat_id);
            chat_open::open_chat(
                ctx,
                sync,
                chat.chat_id,
                chat.title,
                chat.chat_type,
                chat.is_forum,
            );
        }
        Target::Message(message) => message_jump::jump_to_found_message(ctx, sync, message),
    }
}
