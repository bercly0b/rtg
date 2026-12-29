//! What agent commands need from Telegram beyond the ports the TUI uses.

use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use crate::{
    domain::{
        chat::ChatSummary, events::ConnectivityStatus, global_search_state::FoundChat,
        message::MessageSender,
    },
    usecases::agent::{
        Account, AccountSource, AccountUnavailable, AgentSession, AuthorizationUnknown,
        ChatDirectory, ChatLists, ChatListsSource, ChatSearchUnavailable, Delivery, DeliveryError,
        MessageDelivery, MessageHits, MessageSearch, MessageSearchUnavailable, OutgoingText,
        SyncError,
    },
};

use super::{
    tdlib_mappers::{format_user_name, map_chat_folders, map_td_chat_list},
    tdlib_updates::TdLibUpdate,
    TelegramAdapter,
};

impl AgentSession for TelegramAdapter {
    fn is_authorized(&mut self) -> Result<bool, AuthorizationUnknown> {
        match self.refresh_authorization_status() {
            Ok(()) => Ok(self.is_authorized_cached()),
            Err(error) => {
                tracing::warn!(error = ?error, "agent command: authorization state is unknown");
                Err(AuthorizationUnknown)
            }
        }
    }

    fn wait_until_synced(&self, timeout: Duration) -> Result<(), SyncError> {
        let connectivity = self
            .tdlib_backend
            .as_ref()
            .and_then(|backend| backend.take_connectivity_receiver())
            .ok_or(SyncError::Timeout)?;

        wait_until_connected(&connectivity, timeout)
    }
}

impl AccountSource for TelegramAdapter {
    fn account(&self) -> Result<Account, AccountUnavailable> {
        let backend = self.tdlib_backend.as_ref().ok_or(AccountUnavailable)?;
        let user = backend.me().map_err(|error| {
            tracing::warn!(error = %error, "agent command: getMe failed");
            AccountUnavailable
        })?;

        Ok(Account {
            id: user.id,
            name: format_user_name(&user.first_name, &user.last_name),
            username: user
                .usernames
                .and_then(|usernames| usernames.active_usernames.into_iter().next()),
        })
    }
}

impl ChatListsSource for TelegramAdapter {
    /// Reads the updates TDLib has queued since it started. Nothing else reads
    /// them in an agent command, and they can be read only once.
    fn chat_lists(&self) -> ChatLists {
        match self
            .tdlib_backend
            .as_ref()
            .and_then(|backend| backend.take_update_receiver())
        {
            Some(updates) => collect_chat_lists(updates.try_iter()),
            None => {
                tracing::warn!("agent command: TDLib updates are not available");
                ChatLists::default()
            }
        }
    }
}

impl ChatDirectory for TelegramAdapter {
    fn find_chats(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ChatSummary>, ChatSearchUnavailable> {
        self.tdlib_backend
            .as_ref()
            .ok_or(ChatSearchUnavailable)?
            .find_chat_summaries(query, limit)
            .map_err(|_| ChatSearchUnavailable)
    }

    fn chat(&self, chat_id: i64) -> Option<FoundChat> {
        self.tdlib_backend.as_ref()?.found_chat(chat_id)
    }

    fn chat_summary(&self, chat_id: i64) -> Option<ChatSummary> {
        self.tdlib_backend.as_ref()?.chat_summary(chat_id)
    }

    fn sender_username(&self, sender: MessageSender) -> Option<String> {
        self.tdlib_backend.as_ref()?.sender_username(sender)
    }
}

impl MessageSearch for TelegramAdapter {
    fn find_messages(
        &self,
        chat_id: Option<i64>,
        text: &str,
        cursor: &str,
        limit: usize,
    ) -> Result<MessageHits, MessageSearchUnavailable> {
        self.tdlib_backend
            .as_ref()
            .ok_or(MessageSearchUnavailable)?
            .find_message_hits(chat_id, text, cursor, limit)
    }
}

impl MessageDelivery for TelegramAdapter {
    /// Takes the updates TDLib has queued since it started: nothing else
    /// reads them in a write command, and they can be taken only once.
    fn deliver(
        &self,
        message: OutgoingText<'_>,
        wait: Duration,
    ) -> Result<Delivery, DeliveryError> {
        let backend = self
            .tdlib_backend
            .as_ref()
            .ok_or(DeliveryError::Unavailable)?;
        let updates = backend.take_update_receiver().ok_or_else(|| {
            tracing::warn!("agent command: TDLib updates are not available");
            DeliveryError::Unavailable
        })?;

        backend.deliver_text(message, &updates, wait)
    }
}

/// Keeps the latest `updateChatFolders` and the latest `updateUnreadChatCount`
/// of every chat list.
fn collect_chat_lists(updates: impl Iterator<Item = TdLibUpdate>) -> ChatLists {
    let mut lists = ChatLists::default();
    for update in updates {
        match update {
            TdLibUpdate::ChatFolders {
                chat_folders,
                main_chat_list_position,
            } => lists.folders = map_chat_folders(&chat_folders, main_chat_list_position),
            TdLibUpdate::UnreadChatCount {
                chat_list,
                unread_count,
            } => {
                lists.unread_chat_counts.insert(
                    map_td_chat_list(&chat_list),
                    u32::try_from(unread_count).unwrap_or(0),
                );
            }
            _ => {}
        }
    }
    lists
}

/// TDLib reports `connectionStateReady` once it has downloaded everything
/// that happened while it was offline.
fn wait_until_connected(
    connectivity: &Receiver<ConnectivityStatus>,
    timeout: Duration,
) -> Result<(), SyncError> {
    let deadline = Instant::now() + timeout;
    let mut last = None;

    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match connectivity.recv_timeout(left) {
            Ok(ConnectivityStatus::Connected) => return Ok(()),
            Ok(status) => last = Some(status),
            Err(_) => {
                return Err(match last {
                    Some(ConnectivityStatus::Disconnected) => SyncError::Network,
                    _ => SyncError::Timeout,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, sync::mpsc};

    use super::*;
    use crate::domain::chat_folder::ChatListKind;

    const WAIT: Duration = Duration::from_millis(100);

    #[test]
    fn synced_once_tdlib_reports_a_ready_connection() {
        let (tx, rx) = mpsc::channel();
        for status in [
            ConnectivityStatus::Connecting,
            ConnectivityStatus::Updating,
            ConnectivityStatus::Connected,
        ] {
            tx.send(status).unwrap();
        }

        assert_eq!(wait_until_connected(&rx, WAIT), Ok(()));
    }

    #[test]
    fn waiting_for_the_network_until_the_timeout_is_a_network_error() {
        let (tx, rx) = mpsc::channel();
        tx.send(ConnectivityStatus::Connecting).unwrap();
        tx.send(ConnectivityStatus::Disconnected).unwrap();

        assert_eq!(wait_until_connected(&rx, WAIT), Err(SyncError::Network));
    }

    #[test]
    fn still_updating_at_the_timeout_is_a_sync_timeout() {
        let (tx, rx) = mpsc::channel();
        tx.send(ConnectivityStatus::Connecting).unwrap();
        tx.send(ConnectivityStatus::Updating).unwrap();

        assert_eq!(wait_until_connected(&rx, WAIT), Err(SyncError::Timeout));
    }

    #[test]
    fn chat_lists_keep_the_latest_folders_and_unread_chat_counts() {
        use tdlib_rs::{enums::ChatList, types::ChatListFolder};

        let count = |chat_list, unread_count| TdLibUpdate::UnreadChatCount {
            chat_list,
            unread_count,
        };
        let updates = vec![
            count(ChatList::Main, 9),
            TdLibUpdate::WarningMarkChanged,
            count(ChatList::Archive, 12),
            count(ChatList::Folder(ChatListFolder { chat_folder_id: 2 }), 3),
            count(ChatList::Main, 7),
            TdLibUpdate::ChatFolders {
                chat_folders: Vec::new(),
                main_chat_list_position: 1,
            },
        ];

        let lists = collect_chat_lists(updates.into_iter());

        assert_eq!(lists.folders.main_list_position, 1);
        assert_eq!(
            lists.unread_chat_counts,
            HashMap::from([
                (ChatListKind::Main, 7),
                (ChatListKind::Archive, 12),
                (ChatListKind::Folder(2), 3),
            ])
        );
    }

    #[test]
    fn a_stub_adapter_is_neither_authorized_nor_synced() {
        let mut adapter = TelegramAdapter::stub();

        assert_eq!(adapter.is_authorized(), Ok(false));
        assert_eq!(adapter.wait_until_synced(WAIT), Err(SyncError::Timeout));
        assert_eq!(adapter.account(), Err(AccountUnavailable));
        assert_eq!(adapter.chat_lists(), ChatLists::default());
        assert_eq!(adapter.chat(1), None);
        assert_eq!(adapter.find_chats("vasya", 10), Err(ChatSearchUnavailable));
        assert_eq!(adapter.chat_summary(1), None);
        assert!(adapter.find_messages(None, "contract", "", 20).is_err());
        let text = OutgoingText {
            chat_id: 1,
            topic_id: None,
            text: "hi",
            reply_to_message_id: None,
        };
        assert_eq!(adapter.deliver(text, WAIT), Err(DeliveryError::Unavailable));
    }
}
