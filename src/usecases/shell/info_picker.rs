use crate::{
    domain::{
        chat_info_state::ChatInfoSubject, info_picker_state::info_entries,
        open_chat_state::OpenChatUiState,
    },
    usecases::background::TaskDispatcher,
};

use super::{popups, ShellCtx};

/// Shows the chat info popup for the selected message: about its sender
/// straight away, or through the info picker when it holds a mention. Without
/// a selected message on screen the popup is about the open chat itself, the
/// whole forum for a topic.
pub(super) fn show_message_chat_info<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let open_chat = ctx.state.open_chat();
    // A failed load keeps the cached messages and their selection, but the
    // panel shows the error instead of them.
    let selected = (open_chat.ui_state() == OpenChatUiState::Ready)
        .then(|| open_chat.selected_message())
        .flatten();
    let Some(msg) = selected else {
        show_open_chat_info(ctx);
        return;
    };
    let mut entries = info_entries(msg);
    if entries.len() > 1 {
        ctx.state.open_info_picker(entries);
    } else if let Some(entry) = entries.pop() {
        popups::open_chat_info_popup(ctx, entry.subject, entry.label);
    }
}

fn show_open_chat_info<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let open_chat = ctx.state.open_chat();
    let Some(chat_id) = open_chat.chat_id() else {
        return;
    };
    let title = open_chat
        .forum_title()
        .unwrap_or(open_chat.chat_title())
        .to_owned();
    popups::open_chat_info_popup(ctx, ChatInfoSubject::Chat(chat_id), title);
}

pub(super) fn handle_info_picker_key<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>, key: &str) {
    match key {
        "j" => {
            if let Some(picker) = ctx.state.info_picker_mut() {
                picker.select_next();
            }
        }
        "k" => {
            if let Some(picker) = ctx.state.info_picker_mut() {
                picker.select_previous();
            }
        }
        "enter" | "I" => {
            let entry = ctx
                .state
                .info_picker()
                .and_then(|picker| picker.selected().cloned());
            ctx.state.close_info_picker();
            if let Some(entry) = entry {
                popups::open_chat_info_popup(ctx, entry.subject, entry.label);
            }
        }
        "esc" | "q" => ctx.state.close_info_picker(),
        _ => {}
    }
}
