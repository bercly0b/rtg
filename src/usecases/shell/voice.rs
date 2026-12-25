use crate::{
    domain::command_popup_state::CommandPhase,
    usecases::{background::TaskDispatcher, contracts::ShellEffect},
};

use super::{command_popup::MediaCommands, ShellCtx};

// Generic on purpose: the config may live outside the default location (`--config`).
const RECORDING_FAILED_MESSAGE: &str =
    "Recording failed. Override recording command via [voice] record_cmd in the config file (press any key)";

const RECORD_CMD_MISSING_MESSAGE: &str =
    "Set [voice] record_cmd in the config file to record voice messages";

pub(super) fn start_voice_recording<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    media: &mut MediaCommands,
) {
    use crate::{
        domain::command_popup_state::CommandPopupKind,
        usecases::{external_command, voice_recording},
    };

    if ctx.state.command_popup().is_some() {
        return; // already recording or popup active
    }
    let Some(record_cmd) = media.voice_record_cmd.as_deref() else {
        ctx.state.set_notification(RECORD_CMD_MISSING_MESSAGE);
        return;
    };

    let file_path = voice_recording::generate_voice_file_path();

    match external_command::start_command(record_cmd, &file_path) {
        Ok((handle, rx)) => {
            media.command_handle = Some(handle);
            media.recording_file_path = Some(file_path);
            ctx.effects.push(ShellEffect::StreamCommandOutput(rx));
            ctx.state
                .open_command_popup("Recording Voice", CommandPopupKind::Recording);
            tracing::info!("voice recording started");
        }
        Err(err) => {
            let err = format!("{err:#}");
            tracing::error!(%err, "failed to start voice recording");
            ctx.state
                .open_command_popup("Recording Voice", CommandPopupKind::Recording);
            if let Some(popup) = ctx.state.command_popup_mut() {
                popup.push_line(err);
                popup.set_phase(CommandPhase::Failed {
                    message: RECORDING_FAILED_MESSAGE.into(),
                });
            }
        }
    }
}

/// Stops the recording process in a background thread to avoid blocking the UI.
///
/// The handle is moved to the thread, which calls `stop()` and then drops it.
/// The command's waiter thread sends `CommandExited` once the process is reaped.
/// If the thread fails to spawn, `Drop` on the handle still terminates the process.
pub(super) fn stop_voice_recording(media: &mut MediaCommands) {
    if let Some(mut handle) = media.command_handle.take() {
        if std::thread::Builder::new()
            .name("rtg-rec-stop".into())
            .spawn(move || handle.stop())
            .is_err()
        {
            tracing::warn!("failed to spawn stop thread; handle dropped (Drop will stop process)");
        }
    }
}

pub(super) fn handle_recording_exited<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    media: &mut MediaCommands,
    phase: CommandPhase,
    success: bool,
) {
    match phase {
        CommandPhase::Running => {
            media.command_handle = None;

            if let Some(popup) = ctx.state.command_popup_mut() {
                if success {
                    popup.set_phase(CommandPhase::AwaitingConfirmation {
                        prompt: "Command finished. Send recording? (y/n)".into(),
                    });
                } else {
                    popup.set_phase(CommandPhase::Failed {
                        message: RECORDING_FAILED_MESSAGE.into(),
                    });
                    discard_voice_recording(media);
                }
            }
        }
        CommandPhase::Stopping => {
            let file_ok = media
                .recording_file_path
                .as_ref()
                .map(|p| std::fs::metadata(p).map(|m| m.len() > 0).unwrap_or(false))
                .unwrap_or(false);

            if let Some(popup) = ctx.state.command_popup_mut() {
                if file_ok {
                    popup.set_phase(CommandPhase::AwaitingConfirmation {
                        prompt: "Send recording? (y/n)".into(),
                    });
                } else {
                    popup.set_phase(CommandPhase::Failed {
                        message: RECORDING_FAILED_MESSAGE.into(),
                    });
                    discard_voice_recording(media);
                }
            }
        }
        _ => {
            // AwaitingConfirmation / Failed — do not override.
        }
    }
}

pub(super) fn send_voice_recording<D: TaskDispatcher>(
    ctx: &mut ShellCtx<'_, D>,
    media: &mut MediaCommands,
) {
    let Some(file_path) = media.recording_file_path.take() else {
        return;
    };
    let Some(chat_id) = ctx.state.open_chat().chat_id() else {
        tracing::warn!("no chat open to send voice recording");
        return;
    };

    if !std::path::Path::new(&file_path).exists() {
        tracing::warn!(file_path, "recorded file does not exist");
        return;
    }

    // Optimistically show the voice message immediately
    let pending_id = super::message_jump::add_pending_message(
        ctx,
        String::new(),
        crate::domain::message::MessageMedia::Voice,
        None,
    );
    let topic_id = ctx.state.open_chat().topic_id();
    ctx.dispatcher
        .dispatch_send_voice(chat_id, topic_id, file_path, pending_id);
}

pub(super) fn discard_voice_recording(media: &mut MediaCommands) {
    if let Some(file_path) = media.recording_file_path.take() {
        let _ = std::fs::remove_file(&file_path);
        tracing::info!(file_path, "voice recording discarded");
    }
}
