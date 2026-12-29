use crate::usecases::{background::TaskDispatcher, contracts::ShellEffect};

use super::{command_popup::MediaCommands, file_updates::Downloads, ShellCtx};

/// Copies the text of the selected message with `copy` and reports the outcome.
pub(super) fn copy_selected_message<D: TaskDispatcher, E: std::fmt::Display>(
    ctx: &mut ShellCtx<'_, D>,
    copy: impl FnOnce(String) -> Result<(), E>,
) {
    let Some(msg) = ctx.state.open_chat().selected_message() else {
        return;
    };
    let text = msg.display_content();
    copy_text(ctx, text, copy);
}

/// Copies `text` with `copy` and reports the outcome.
pub(super) fn copy_text<D: TaskDispatcher, E: std::fmt::Display>(
    ctx: &mut ShellCtx<'_, D>,
    text: String,
    copy: impl FnOnce(String) -> Result<(), E>,
) {
    match copy(text) {
        Ok(()) => ctx.state.set_notification("Copied to clipboard"),
        Err(err) => ctx.state.set_notification(format!("Copy failed: {err}")),
    }
}

/// Opens the currently selected message using the configured handler.
///
/// Resolves the command via MIME matching and chooses the open strategy:
/// - **Custom handler configured** (exact or wildcard MIME match) --
///   playback popup with live output (auto-closes on exit).
/// - **No custom handler** (platform default `open` / `xdg-open`) --
///   launches the external app in the background without a popup.
///   If the OS has no app for the file type, a notification is shown.
///
/// Silently ignores unsupported media types and messages without files.
pub(super) fn open_selected_message<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    media: &mut MediaCommands,
) {
    use crate::domain::command_popup_state::CommandPopupKind;
    use crate::domain::message::MessageMedia;
    use crate::domain::open_defaults::is_platform_default;

    if ctx.state.command_popup().is_some() {
        return;
    }

    let msg = match ctx.state.open_chat().selected_message() {
        Some(m) => m,
        None => return,
    };

    if matches!(
        msg.media,
        MessageMedia::None
            | MessageMedia::Sticker
            | MessageMedia::Contact
            | MessageMedia::Location
            | MessageMedia::Poll
            | MessageMedia::Other
    ) {
        return;
    }

    let file_info = match &msg.file_info {
        Some(fi) => fi,
        None => return,
    };

    let local_path = match &file_info.local_path {
        Some(p) => p.clone(),
        None => {
            ctx.state.set_notification("File not downloaded yet");
            return;
        }
    };

    let cmd_template = crate::domain::open_handler::resolve_open_command(
        &file_info.mime_type,
        &media.open_handlers,
    );

    if is_platform_default(cmd_template) {
        // No custom handler -- delegate to the OS default opener.
        // Runs in background; shows notification on failure.
        ctx.dispatcher
            .dispatch_open_file(cmd_template.to_owned(), local_path);
    } else {
        // Custom handler -- run with a playback popup showing live output.
        match crate::usecases::external_command::start_command(cmd_template, &local_path) {
            Ok((handle, rx)) => {
                media.command_handle = Some(handle);
                media.recording_file_path = None;
                ctx.effects.push(ShellEffect::StreamCommandOutput(rx));
                ctx.state
                    .open_command_popup("Playing", CommandPopupKind::Playback);
                tracing::info!(cmd_template, "command started");
            }
            Err(err) => {
                let err = format!("{err:#}");
                tracing::error!(%err, "failed to start command");
                ctx.state.set_notification(format!("Open failed: {err}"));
            }
        }
    }
}

pub(super) fn delete_selected_message<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };
    let Some(msg) = ctx.state.open_chat().selected_message() else {
        return;
    };
    if msg.is_optimistic() {
        return;
    }
    let message_id = msg.id;

    // Optimistically remove from UI
    ctx.state.open_chat_mut().remove_message(message_id);
    ctx.state.set_notification("Message deleted");
    // Dispatch background deletion (fire-and-forget)
    ctx.dispatcher.dispatch_delete_message(chat_id, message_id);
}

pub(super) fn reply_to_selected_message<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    use crate::domain::{message_input_state::ReplyContext, shell_state::ActivePane};

    if !ctx.state.open_chat().is_open() {
        return;
    }

    let Some(msg) = ctx.state.open_chat().selected_message() else {
        return;
    };

    if !msg.is_delivered() {
        return;
    }

    let reply_context = ReplyContext {
        message_id: msg.id,
        sender_name: if msg.is_outgoing {
            "You".to_owned()
        } else {
            msg.sender_name.clone()
        },
        text: msg.display_content(),
    };

    ctx.state.message_input_mut().set_reply_to(reply_context);
    ctx.state.set_active_pane(ActivePane::MessageInput);
}

pub(super) fn edit_selected_message<D: TaskDispatcher>(ctx: &mut ShellCtx<'_, D>) {
    use crate::domain::{message_input_state::EditContext, shell_state::ActivePane};

    if !ctx.state.open_chat().is_open() {
        return;
    }

    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };

    let Some(msg) = ctx.state.open_chat().selected_message() else {
        return;
    };

    if !msg.is_delivered() {
        return;
    }

    if !msg.is_outgoing {
        return;
    }

    if msg.text.is_empty() {
        return;
    }

    let edit_context = EditContext {
        chat_id,
        message_id: msg.id,
        original_text: msg.text.clone(),
    };

    ctx.state.message_input_mut().set_editing(edit_context);
    ctx.state.set_active_pane(ActivePane::MessageInput);
}

pub(super) fn save_selected_message_file<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    downloads: &mut Downloads,
) {
    use crate::domain::message::DownloadStatus;

    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        return;
    };

    let Some(msg) = ctx.state.open_chat().selected_message() else {
        return;
    };

    let Some(ref fi) = msg.file_info else {
        return;
    };

    match fi.download_status {
        DownloadStatus::Completed => {
            if downloads.pending_saves.contains(&fi.file_id) {
                ctx.state.set_notification("Save already in progress");
                return;
            }
            let Some(ref local_path) = fi.local_path else {
                return;
            };
            downloads.pending_saves.insert(fi.file_id);
            ctx.dispatcher
                .dispatch_save_file(fi.file_id, local_path.clone(), fi.file_name.clone());
            ctx.state.set_notification("Saving file...");
        }
        DownloadStatus::NotStarted => {
            let file_id = fi.file_id;
            let message_id = msg.id;

            if downloads.active_downloads.contains_key(&file_id) {
                downloads.pending_saves.insert(file_id);
                ctx.state.set_notification("Will save after download...");
                return;
            }

            tracing::info!(file_id, chat_id, message_id, "download + save triggered");
            downloads
                .active_downloads
                .insert(file_id, (chat_id, message_id));
            downloads.pending_saves.insert(file_id);
            ctx.dispatcher.dispatch_download_file(file_id);
            ctx.state
                .set_notification("Downloading, will save when done...");
        }
        DownloadStatus::Downloading { .. } => {
            downloads.pending_saves.insert(fi.file_id);
            ctx.state.set_notification("Will save after download...");
        }
    }
}
