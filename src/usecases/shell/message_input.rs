use crate::{
    domain::{
        events::{ExternalEditorOutcome, KeyInput},
        message_input_state::{OutgoingMessage, MAX_INPUT_LENGTH},
        shell_state::ActivePane,
    },
    usecases::{background::TaskDispatcher, contracts::ShellEffect},
};

use super::ShellCtx;

pub(super) fn handle_message_input_key<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    input: &KeyInput,
) {
    if input.ctrl && input.key.eq_ignore_ascii_case("g") {
        ctx.effects.push(ShellEffect::EditInExternalEditor {
            text: ctx.state.message_input().text().to_owned(),
        });
        return;
    }

    match input.key.as_str() {
        "esc" => {
            if ctx.state.message_input().editing().is_some() {
                ctx.state.message_input_mut().clear();
            }
            ctx.state.message_input_mut().clear_reply_to();
            ctx.state.message_input_mut().clear_editing();
            ctx.state.message_input_mut().clear_forward();
            ctx.state.set_active_pane(ActivePane::Messages);
        }
        "enter" => {
            if ctx.state.message_input().exceeds_max_length() {
                ctx.state.set_notification(format!(
                    "Message is longer than {MAX_INPUT_LENGTH} characters"
                ));
            } else if ctx.state.message_input().editing().is_some() {
                try_edit_message(ctx);
            } else if ctx.state.message_input().forward().is_some() {
                super::forwarding::send_prepared_forward(ctx);
            } else {
                try_send_message(ctx);
            }
        }
        "shift-enter" => {
            ctx.state.message_input_mut().insert_char('\n');
        }
        "backspace" => ctx.state.message_input_mut().delete_char_before(),
        "delete" => ctx.state.message_input_mut().delete_char_at(),
        "left" => ctx.state.message_input_mut().move_cursor_left(),
        "right" => ctx.state.message_input_mut().move_cursor_right(),
        "home" => ctx.state.message_input_mut().move_cursor_home(),
        "end" => ctx.state.message_input_mut().move_cursor_end(),
        // Single character input
        ch if ch.chars().count() == 1 => {
            if let Some(c) = ch.chars().next() {
                ctx.state.message_input_mut().insert_char(c);
            }
        }
        _ => {}
    }
}

/// Takes what the external editor left: the saved text replaces the text of
/// the input, and the reply, edit or forward context stays as it was.
pub(super) fn handle_external_editor_finished<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    outcome: ExternalEditorOutcome,
) {
    match outcome {
        ExternalEditorOutcome::Saved(text) => {
            // Editors end the file with a line break (vim adds one), and
            // Notepad writes CRLF.
            let text = text.replace("\r\n", "\n");
            ctx.state
                .message_input_mut()
                .set_text(text.trim_end_matches('\n'));
        }
        ExternalEditorOutcome::Cancelled => {}
        ExternalEditorOutcome::FailedToStart { command } => {
            ctx.state
                .set_notification(format!("Could not start editor: {command}"));
        }
    }
}

fn try_edit_message<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let text = ctx.state.message_input().text().to_string();
    let trimmed = text.trim();

    if trimmed.is_empty() {
        return;
    }

    let edit_ctx = ctx.state.message_input_mut().take_editing().unwrap();

    if trimmed == edit_ctx.original_text.trim() {
        ctx.state.message_input_mut().clear();
        ctx.state.set_active_pane(ActivePane::Messages);
        return;
    }

    ctx.state.message_input_mut().clear();
    ctx.state.set_active_pane(ActivePane::Messages);

    ctx.state
        .open_chat_mut()
        .update_message_text(edit_ctx.message_id, trimmed.to_owned());

    ctx.dispatcher
        .dispatch_edit_message(edit_ctx.chat_id, edit_ctx.message_id, text);
}

fn try_send_message<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let text = ctx.state.message_input().text().to_string();
    let trimmed = text.trim();

    // Validate locally -- empty/whitespace messages are rejected immediately
    if trimmed.is_empty() {
        return;
    }

    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };

    tracing::debug!(chat_id, "dispatching send message to background");

    // Extract reply context before clearing input
    let reply_context = ctx.state.message_input_mut().take_reply_to();
    let pending_reply_info = reply_context
        .as_ref()
        .map(|r| crate::domain::message::ReplyInfo {
            sender_name: r.sender_name.clone(),
            is_outgoing: r.sender_name == "You",
            text: r.text.clone(),
            target: Some(crate::domain::message::MessageLocation {
                chat_id,
                message_id: r.message_id,
            }),
        });

    // Optimistically clear the input and show the message immediately
    ctx.state.message_input_mut().clear();
    let pending_id = super::message_jump::add_pending_message(
        ctx,
        trimmed.to_owned(),
        crate::domain::message::MessageMedia::None,
        pending_reply_info,
    );
    let topic_id = ctx.state.open_chat().topic_id();
    ctx.dispatcher.dispatch_send_message(
        chat_id,
        topic_id,
        OutgoingMessage {
            pending_id,
            text: trimmed.to_owned(),
            reply_to: reply_context,
        },
    );
}
