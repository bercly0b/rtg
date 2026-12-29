use anyhow::Result;

use crate::{
    domain::{
        button_picker_state::ButtonPickerState,
        chat_info_state::ChatInfoSubject,
        message::{ButtonAction, MessageButton},
    },
    infra::contracts::ExternalOpener,
    usecases::{
        background::{BackgroundError, TaskDispatcher},
        message_buttons::CallbackQuery,
    },
};

use super::{message_actions, popups, ShellCtx};

const WAITING_FOR_BOT: &str = "Waiting for the bot's answer...";
const BUTTONS_GONE: &str = "Message buttons are no longer available";

pub(super) fn open_button_picker<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };
    let Some(msg) = ctx.state.open_chat().selected_message() else {
        return;
    };
    if msg.buttons.is_empty() {
        ctx.state.set_notification("Message has no buttons");
        return;
    }
    let picker = ButtonPickerState::new(chat_id, msg.id, msg.buttons.clone());
    ctx.state.open_button_picker(picker);
}

pub(super) fn handle_button_picker_key<D: TaskDispatcher, E: std::fmt::Display>(
    ctx: &mut ShellCtx<'_, D>,
    opener: &dyn ExternalOpener,
    key: &str,
    copy: impl FnOnce(String) -> Result<(), E>,
) -> Result<()> {
    let Some(picker) = ctx.state.button_picker_mut() else {
        return Ok(());
    };
    match key {
        "h" => picker.select_left(),
        "l" => picker.select_right(),
        "k" => picker.select_up(),
        "j" => picker.select_down(),
        "enter" => {
            let query = |data: String| CallbackQuery {
                chat_id: picker.chat_id(),
                message_id: picker.message_id(),
                data,
            };
            match picker.selected().map(|button| button.action.clone()) {
                Some(ButtonAction::Callback { data }) => {
                    ctx.dispatcher.dispatch_callback_query(query(data));
                    ctx.state.set_lasting_notification(WAITING_FOR_BOT);
                }
                Some(ButtonAction::Url(url)) => {
                    ctx.state.close_button_picker();
                    opener.open(&url)?;
                }
                Some(ButtonAction::CopyText(text)) => {
                    ctx.state.close_button_picker();
                    message_actions::copy_text(ctx, text, copy);
                }
                Some(ButtonAction::User { user_id, name }) => {
                    ctx.state.close_button_picker();
                    popups::open_chat_info_popup(ctx, ChatInfoSubject::User(user_id), name);
                }
                Some(ButtonAction::Unsupported(kind)) => ctx
                    .state
                    .set_notification(format!("Not supported: {}", kind.name())),
                None => {}
            }
        }
        "esc" | "q" | "b" => ctx.state.close_button_picker(),
        _ => {}
    }
    Ok(())
}

/// Shows what the bot answered to a pressed button. An answer without text
/// only ends the wait for it.
pub(super) fn handle_callback_query_answered<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    result: Result<String, BackgroundError>,
) {
    match result {
        Ok(text) if text.is_empty() => {
            if ctx.state.active_notification() == Some(WAITING_FOR_BOT) {
                ctx.state.clear_notification();
            }
        }
        Ok(text) => ctx.state.set_notification(text),
        Err(error) => {
            tracing::debug!(code = error.code, "callback query failed");
            ctx.state.set_notification("The bot did not answer");
        }
    }
}

/// Gives a message the buttons the bot replaced its old ones with, wherever
/// the message is shown. An open button picker of the message repaints in
/// place, or closes when no buttons are left.
pub(super) fn handle_buttons_changed<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat_id: i64,
    message_id: i64,
    buttons: Vec<Vec<MessageButton>>,
) {
    ctx.state
        .message_cache_mut()
        .update_buttons(chat_id, message_id, buttons.clone());
    if ctx.state.open_chat().chat_id() == Some(chat_id) {
        ctx.state
            .open_chat_mut()
            .update_message_buttons(message_id, buttons.clone());
    }

    if !picker_shows(ctx, chat_id, &[message_id]) {
        return;
    }
    if buttons.is_empty() {
        close_gone_picker(ctx);
    } else if let Some(picker) = ctx.state.button_picker_mut() {
        picker.replace_rows(buttons);
    }
}

pub(super) fn handle_messages_deleted<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    chat_id: i64,
    message_ids: &[i64],
) {
    if picker_shows(ctx, chat_id, message_ids) {
        close_gone_picker(ctx);
    }
}

fn picker_shows<D: TaskDispatcher>(
    ctx: &ShellCtx<'_, D>,
    chat_id: i64,
    message_ids: &[i64],
) -> bool {
    ctx.state.button_picker().is_some_and(|picker| {
        picker.chat_id() == chat_id && message_ids.contains(&picker.message_id())
    })
}

fn close_gone_picker<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    ctx.state.close_button_picker();
    ctx.state.set_notification(BUTTONS_GONE);
}
