use crate::{
    domain::{
        chat::ChatType,
        chat_info_state::{ChatInfo, ChatInfoKind, ChatInfoPopupState, ChatInfoSubject, GroupKind},
        message_info_state::{MessageInfo, MessageInfoPopupState},
        popup_scroll::PopupScroll,
        reaction_picker_state::{AvailableReaction, ReactionPickerData, ReactionPickerState},
        shell_state::ActivePane,
    },
    usecases::{
        background::{BackgroundError, TaskDispatcher, CHAT_INFO_NOT_FOUND},
        chat_subtitle::ChatInfoQuery,
        message_info::MessageInfoQuery,
        message_reactions::AvailableReactionsQuery,
    },
};

use super::{
    chat_open::{self, OpenChatSync},
    ShellCtx,
};

pub(super) fn show_chat_info_popup<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let Some(chat) = ctx.state.chat_list().selected_chat() else {
        return;
    };
    let subject = ChatInfoSubject::Chat(chat.chat_id);
    let title = chat.title.clone();
    open_chat_info_popup(ctx, subject, title);
}

/// Opens the chat info popup about `subject` at once, in its loading state
/// under `title`, and asks for the info in the background.
pub(super) fn open_chat_info_popup<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    subject: ChatInfoSubject,
    title: String,
) {
    ctx.state.show_chat_info_loading(subject.clone(), title);

    ctx.dispatcher.dispatch_chat_info(ChatInfoQuery {
        subject,
        folders: ctx.state.chat_folders().clone(),
    });
}

pub(super) fn show_message_info_popup<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };

    let Some(msg) = ctx.state.open_chat().selected_message() else {
        return;
    };

    let message_id = msg.id;
    let is_outgoing = msg.is_outgoing;

    ctx.state.show_message_info_loading(chat_id, message_id);

    ctx.dispatcher.dispatch_message_info(MessageInfoQuery {
        chat_id,
        message_id,
        is_outgoing,
    });
}

pub(super) fn show_reaction_picker<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };

    let Some(msg) = ctx.state.open_chat().selected_message() else {
        return;
    };

    if !msg.is_delivered() {
        return;
    }

    let message_id = msg.id;

    ctx.state.show_reaction_picker_loading(chat_id, message_id);

    ctx.dispatcher
        .dispatch_available_reactions(AvailableReactionsQuery {
            chat_id,
            message_id,
        });
}

/// Scrolls a popup by one line; `false` when `key` is not a scroll key.
fn handle_popup_scroll_key(scroll: &mut PopupScroll, key: &str) -> bool {
    match key {
        "j" | "down" => scroll.scroll_down(),
        "k" | "up" => scroll.scroll_up(),
        _ => return false,
    }
    true
}

pub(super) fn handle_chat_info_popup_key<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    sync: &mut OpenChatSync,
    key: &str,
) {
    if handle_popup_scroll_key(ctx.state.chat_info_scroll_mut(), key) {
        return;
    }
    match key {
        "q" | "esc" | "I" => ctx.state.close_chat_info_popup(),
        "enter" => open_chat_of_info_popup(ctx, sync),
        _ => {}
    }
}

/// Opens the chat of the loaded popup's Chat block the way a mention is
/// opened: the chat may be in no chat list, and when the active list holds
/// it the selection moves to it.
fn open_chat_of_info_popup<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>, sync: &mut OpenChatSync) {
    let Some(ChatInfoPopupState::Loaded(info)) = ctx.state.chat_info_popup() else {
        return;
    };
    let chat_id = info.chat.chat_id;
    let title = info.title.clone();
    let (chat_type, is_forum) = match &info.kind {
        ChatInfoKind::User(user) if user.secret_chat.is_some() => (ChatType::Secret, false),
        ChatInfoKind::User(_) | ChatInfoKind::Bot(_) => (ChatType::Private, false),
        ChatInfoKind::Group(group) => (ChatType::Group, group.kind == Some(GroupKind::Forum)),
        ChatInfoKind::Channel(_) => (ChatType::Channel, false),
    };
    ctx.state.close_chat_info_popup();

    // The user is already in the chat, or in a topic of the forum: opening
    // it again would reload its history or drop the topic.
    if ctx.state.active_pane() == ActivePane::Messages
        && ctx.state.open_chat().chat_id() == Some(chat_id)
    {
        return;
    }
    if ctx.state.forum_topic_list().is_some() {
        super::forum::leave_forum(ctx, sync);
    }
    ctx.state.chat_list_mut().select_chat(chat_id);
    chat_open::open_chat(ctx, sync, chat_id, title, chat_type, is_forum);
}

pub(super) fn handle_message_info_popup_key<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    key: &str,
) {
    if handle_popup_scroll_key(ctx.state.message_info_scroll_mut(), key) {
        return;
    }
    if matches!(key, "q" | "esc" | "m") {
        ctx.state.close_message_info_popup();
    }
}

pub(super) fn handle_help_key<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>, key: &str) {
    if handle_popup_scroll_key(ctx.state.help_scroll_mut(), key) {
        return;
    }
    if matches!(key, "q" | "?" | "esc") {
        ctx.state.hide_help();
    }
}

pub(super) fn handle_reaction_picker_key<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>, key: &str) {
    match key {
        "j" => {
            if let Some(data) = ctx.state.reaction_picker_mut().and_then(|p| p.data_mut()) {
                data.select_next();
            }
        }
        "k" => {
            if let Some(data) = ctx.state.reaction_picker_mut().and_then(|p| p.data_mut()) {
                data.select_previous();
            }
        }
        "enter" => {
            let action = ctx.state.reaction_picker().and_then(|picker| {
                if let ReactionPickerState::Ready(data) = picker {
                    data.selected_reaction()
                        .map(|r| (data.chat_id, data.message_id, r.emoji.clone(), r.is_chosen))
                } else {
                    None
                }
            });

            if let Some((chat_id, message_id, emoji, is_chosen)) = action {
                if is_chosen {
                    ctx.dispatcher
                        .dispatch_remove_reaction(chat_id, message_id, emoji);
                } else {
                    ctx.dispatcher
                        .dispatch_add_reaction(chat_id, message_id, emoji);
                }
                ctx.state.close_reaction_picker();
            }
        }
        "esc" | "q" | "R" => {
            ctx.state.close_reaction_picker();
        }
        _ => {}
    }
}

/// Applies the answer to the popup that asked for it; an answer that comes
/// after the popup was closed or reopened about someone else is dropped.
pub(super) fn handle_chat_info_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    subject: &ChatInfoSubject,
    result: Result<ChatInfo, BackgroundError>,
) {
    let Some(popup) = ctx.state.chat_info_popup() else {
        return;
    };
    if popup.subject() != Some(subject) {
        return;
    }
    let title = popup.title().to_owned();
    match result {
        Ok(info) => {
            tracing::debug!("chat info resolved for popup");
            ctx.state
                .set_chat_info_loaded(ChatInfoPopupState::Loaded(Box::new(info)));
        }
        Err(e) if e.code == CHAT_INFO_NOT_FOUND => {
            ctx.state.close_chat_info_popup();
            ctx.state.set_notification(format!("{title} not found"));
        }
        Err(e) => {
            tracing::debug!(code = e.code, "chat info resolution failed");
            ctx.state
                .set_chat_info_loaded(ChatInfoPopupState::Error { title });
        }
    }
}

pub(super) fn handle_message_info_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat_id: i64,
    message_id: i64,
    result: Result<MessageInfo, BackgroundError>,
) {
    let popup_ids = ctx.state.message_info_popup().and_then(|p| p.ids());
    if popup_ids != Some((chat_id, message_id)) {
        return;
    }
    match result {
        Ok(info) => {
            tracing::debug!(chat_id, message_id, "message info resolved for popup");
            ctx.state
                .set_message_info_loaded(MessageInfoPopupState::Loaded(info));
        }
        Err(e) => {
            tracing::debug!(
                chat_id,
                message_id,
                code = e.code,
                "message info resolution failed"
            );
            ctx.state
                .set_message_info_loaded(MessageInfoPopupState::Error);
        }
    }
}

pub(super) fn handle_available_reactions_loaded<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat_id: i64,
    message_id: i64,
    result: Result<Vec<AvailableReaction>, BackgroundError>,
) {
    let picker_ids = ctx.state.reaction_picker().and_then(|p| p.ids());
    if picker_ids != Some((chat_id, message_id)) {
        return;
    }
    match result {
        Ok(reactions) => {
            tracing::debug!(
                chat_id,
                message_id,
                count = reactions.len(),
                "available reactions loaded"
            );
            if reactions.is_empty() {
                ctx.state.close_reaction_picker();
                ctx.state.set_notification("No reactions available");
            } else {
                ctx.state
                    .set_reaction_picker(ReactionPickerState::Ready(ReactionPickerData::new(
                        reactions, chat_id, message_id,
                    )));
            }
        }
        Err(e) => {
            tracing::debug!(
                chat_id,
                message_id,
                code = e.code,
                "available reactions load failed"
            );
            ctx.state.set_reaction_picker(ReactionPickerState::Error);
        }
    }
}
