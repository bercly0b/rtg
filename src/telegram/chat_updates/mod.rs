//! Chat updates monitor for TDLib.
//!
//! Receives typed TDLib updates, maps message-carrying variants to domain
//! types via `MessageMapper`, and forwards `ChatUpdate` events downstream
//! for cache warming and UI refresh.

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::domain::events::ChatUpdate;
use crate::domain::message::Message;

use super::tdlib_mappers::{
    chat_display_title, effective_file_size, map_chat_folders, map_download_state,
    map_td_chat_list, map_upload_progress,
};
use super::tdlib_updates::TdLibUpdate;

const CHAT_UPDATES_MONITOR_STARTED: &str = "TELEGRAM_CHAT_UPDATES_MONITOR_STARTED";
const CHAT_UPDATES_MONITOR_STOPPED: &str = "TELEGRAM_CHAT_UPDATES_MONITOR_STOPPED";
const CHAT_UPDATES_MONITOR_SIGNAL_SEND_FAILED: &str =
    "TELEGRAM_CHAT_UPDATES_MONITOR_SIGNAL_SEND_FAILED";
const CHAT_UPDATES_MONITOR_SHUTDOWN_FAILED: &str = "TELEGRAM_CHAT_UPDATES_MONITOR_SHUTDOWN_FAILED";

/// Timeout for receiving updates from TDLib channel.
const UPDATE_RECV_TIMEOUT: Duration = Duration::from_millis(100);

/// Maps a raw TDLib message to a domain `Message`.
///
/// Implemented in the telegram layer where TDLib client access is available
/// for resolving sender names via `get_user`.
pub trait MessageMapper: Send + Sync {
    fn map_message(&self, raw: &tdlib_rs::types::Message) -> Message;
}

/// Monitor that converts TDLib typed updates to domain `ChatUpdate` events.
///
/// Runs a background thread that reads `TdLibUpdate` from a channel,
/// maps message data to domain types, and sends `ChatUpdate` events
/// for cache warming and UI refresh. Dropping the monitor stops and joins
/// the worker.
#[derive(Debug)]
pub struct TelegramChatUpdatesMonitor {
    stop_tx: Option<Sender<()>>,
    worker: Option<JoinHandle<()>>,
}

impl TelegramChatUpdatesMonitor {
    /// Starts the chat updates monitor with a TDLib update receiver.
    ///
    /// # Arguments
    /// - `update_rx`: Receiver for typed TDLib updates from `TdLibClient::take_update_receiver()`
    /// - `signal_tx`: Sender for domain `ChatUpdate` events consumed by the event source
    /// - `mapper`: Maps raw TDLib messages to domain `Message` types
    pub fn start(
        update_rx: Receiver<TdLibUpdate>,
        signal_tx: Sender<ChatUpdate>,
        mapper: Arc<dyn MessageMapper>,
    ) -> Result<Self, ChatUpdatesMonitorStartError> {
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let worker = thread::Builder::new()
            .name("rtg-chat-updates".into())
            .spawn(move || {
                run_update_monitor(update_rx, signal_tx, stop_rx, &*mapper);
            })
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to spawn chat updates monitor thread");
                ChatUpdatesMonitorStartError::StartupRejected
            })?;

        tracing::info!(
            code = CHAT_UPDATES_MONITOR_STARTED,
            "telegram chat updates monitor started"
        );

        Ok(Self {
            stop_tx: Some(stop_tx),
            worker: Some(worker),
        })
    }

    /// Creates an inert monitor for testing (no background thread).
    #[cfg(test)]
    pub fn inert() -> Self {
        Self {
            stop_tx: None,
            worker: None,
        }
    }
}

impl Drop for TelegramChatUpdatesMonitor {
    fn drop(&mut self) {
        if let Some(stop_tx) = self.stop_tx.take() {
            if stop_tx.send(()).is_err() {
                tracing::debug!("chat updates monitor worker already stopped");
            }
        }

        if let Some(worker) = self.worker.take() {
            if let Err(error) = worker.join() {
                tracing::warn!(
                    code = CHAT_UPDATES_MONITOR_SHUTDOWN_FAILED,
                    error = ?error,
                    "telegram chat updates monitor worker panicked on shutdown"
                );
            }
        }
    }
}

/// Converts a `TdLibUpdate` into a domain `ChatUpdate`.
///
/// Message-carrying updates are mapped via the `MessageMapper`.
/// Non-message updates (chat metadata, read state, etc.) become
/// `ChatMetadataChanged`. User status updates are skipped (no chat_id).
fn map_update(update: TdLibUpdate, mapper: &dyn MessageMapper) -> Option<ChatUpdate> {
    match update {
        TdLibUpdate::NewChat { chat } => Some(ChatUpdate::ChatMetadataChanged { chat_id: chat.id }),
        TdLibUpdate::NewMessage { chat_id, message } => {
            let domain_msg = mapper.map_message(&message);
            Some(ChatUpdate::NewMessage {
                chat_id,
                message: Box::new(domain_msg),
            })
        }
        TdLibUpdate::DeleteMessages {
            chat_id,
            message_ids,
        } => Some(ChatUpdate::MessagesDeleted {
            chat_id,
            message_ids,
        }),
        TdLibUpdate::MessageButtonsChanged {
            chat_id,
            message_id,
            buttons,
        } => Some(ChatUpdate::MessageButtonsChanged {
            chat_id,
            message_id,
            buttons,
        }),
        TdLibUpdate::ChatTitle { chat_id, title } => Some(ChatUpdate::ChatTitleChanged {
            chat_id,
            title: chat_display_title(&title),
        }),
        TdLibUpdate::MessageIsPinned { chat_id } => {
            Some(ChatUpdate::PinnedMessagesChanged { chat_id })
        }
        TdLibUpdate::MessageContentChanged { chat_id }
        | TdLibUpdate::ChatLastMessage { chat_id }
        | TdLibUpdate::ChatPosition { chat_id }
        | TdLibUpdate::ChatReadInbox { chat_id }
        | TdLibUpdate::ChatReadOutbox { chat_id }
        | TdLibUpdate::MessageSendSucceeded { chat_id, .. }
        | TdLibUpdate::ChatUnreadReactionCount { chat_id }
        | TdLibUpdate::SupergroupMetadataChanged { chat_id } => {
            Some(ChatUpdate::ChatMetadataChanged { chat_id })
        }
        TdLibUpdate::MessageInteractionInfoChanged {
            chat_id,
            message_id,
            reaction_count,
        } => Some(ChatUpdate::MessageReactionsChanged {
            chat_id,
            message_id,
            reaction_count,
        }),
        TdLibUpdate::FileUpdated { file } => {
            let (download_status, local_path) = map_download_state(&file);
            let upload_progress_percent = map_upload_progress(&file);
            Some(ChatUpdate::FileUpdated {
                file_id: file.id,
                size: effective_file_size(&file),
                downloaded_size: file.local.downloaded_size.max(0) as u64,
                local_path,
                download_status,
                upload_progress_percent,
            })
        }
        TdLibUpdate::UserStatus { user_id } => Some(ChatUpdate::UserStatusChanged { user_id }),
        TdLibUpdate::MessageSendFailed {
            chat_id, message, ..
        } => Some(ChatUpdate::MessageSendFailed {
            chat_id,
            reason: message,
        }),
        TdLibUpdate::WarningMarkChanged => Some(ChatUpdate::WarningMarkChanged),
        TdLibUpdate::ChatAction {
            chat_id,
            sender_user_id,
            sender_name,
            action_label,
            is_cancel,
        } => Some(ChatUpdate::ChatActionChanged {
            chat_id,
            sender_user_id,
            sender_name,
            action_label,
            is_cancel,
        }),
        TdLibUpdate::ForumTopicInfoChanged { chat_id, topic_id } => {
            Some(ChatUpdate::ForumTopicChanged {
                chat_id,
                topic_id,
                unread_topic_count: None,
            })
        }
        TdLibUpdate::ForumTopicChanged {
            chat_id,
            topic_id,
            unread_topic_count,
        } => Some(ChatUpdate::ForumTopicChanged {
            chat_id,
            topic_id,
            unread_topic_count,
        }),
        TdLibUpdate::ChatFolders {
            chat_folders,
            main_chat_list_position,
        } => Some(ChatUpdate::ChatFoldersChanged {
            folders: map_chat_folders(&chat_folders, main_chat_list_position),
        }),
        TdLibUpdate::UnreadChatCount {
            chat_list,
            unread_count,
        } => Some(ChatUpdate::UnreadChatCountChanged {
            list: map_td_chat_list(&chat_list),
            unread_count: u32::try_from(unread_count).unwrap_or(0),
        }),
    }
}

/// Background loop that processes TDLib updates and sends domain events.
fn run_update_monitor(
    update_rx: Receiver<TdLibUpdate>,
    signal_tx: Sender<ChatUpdate>,
    stop_rx: Receiver<()>,
    mapper: &dyn MessageMapper,
) {
    // Checked on every iteration, not only on recv timeouts: under a steady
    // update stream the timeout branch may never be reached.
    while stop_rx.try_recv() == Err(TryRecvError::Empty) {
        match update_rx.recv_timeout(UPDATE_RECV_TIMEOUT) {
            Ok(update) => {
                let kind = update.kind();
                tracing::debug!(
                    update_kind = kind,
                    "telegram update observed by chat monitor"
                );

                let Some(chat_update) = map_update(update, mapper) else {
                    tracing::debug!(update_kind = kind, "update has no chat_id, skipping");
                    continue;
                };

                if signal_tx.send(chat_update).is_err() {
                    tracing::warn!(
                        code = CHAT_UPDATES_MONITOR_SIGNAL_SEND_FAILED,
                        "chat updates monitor failed to send signal; stopping"
                    );
                    break;
                }

                tracing::debug!(update_kind = kind, "chat updates monitor forwarded update");
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                tracing::info!(
                    code = CHAT_UPDATES_MONITOR_STOPPED,
                    "telegram chat updates monitor stopped (channel closed)"
                );
                break;
            }
        }
    }
}

/// Error type for chat updates monitor startup.
#[derive(Debug)]
pub enum ChatUpdatesMonitorStartError {
    /// Monitor startup was rejected (worker spawn failure or missing backend).
    StartupRejected,
}

impl std::fmt::Display for ChatUpdatesMonitorStartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StartupRejected => f.write_str("startup rejected"),
        }
    }
}

impl std::error::Error for ChatUpdatesMonitorStartError {}

/// Stub mapper for tests that creates a minimal domain Message.
#[cfg(test)]
pub struct StubMessageMapper;

#[cfg(test)]
impl MessageMapper for StubMessageMapper {
    fn map_message(&self, raw: &tdlib_rs::types::Message) -> Message {
        use super::tdlib_mappers;
        let text = tdlib_mappers::extract_message_text(&raw.content, |_| None);
        let media = tdlib_mappers::extract_message_media(&raw.content);
        let file_info = tdlib_mappers::extract_file_info(&raw.content);
        Message {
            buttons: Vec::new(),
            id: raw.id,
            sender_name: "TestUser".to_owned(),
            text,
            timestamp_ms: i64::from(raw.date) * 1000,
            is_outgoing: raw.is_outgoing,
            media,
            status: crate::domain::message::MessageStatus::Delivered,
            file_info,
            call_info: None,
            reply_to: None,
            forward_info: None,
            reaction_count: 0,
            links: Vec::new(),
            is_edited: raw.edit_date > 0,
            sender: None,
            is_service: false,
        }
    }
}

#[cfg(test)]
mod tests;
