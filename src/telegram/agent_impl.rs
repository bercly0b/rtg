//! What agent commands need from Telegram beyond the ports the TUI uses.

use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use crate::{
    domain::events::ConnectivityStatus,
    usecases::agent::{Account, AccountSource, AccountUnavailable, AgentSession, SyncError},
};

use super::{tdlib_mappers::format_user_name, TelegramAdapter};

impl AgentSession for TelegramAdapter {
    fn is_authorized(&mut self) -> bool {
        match self.refresh_authorization_status() {
            Ok(()) => self.is_authorized_cached(),
            Err(error) => {
                tracing::warn!(error = ?error, "agent command: authorization state is unknown");
                false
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
            name: format_user_name(&user),
            username: user
                .usernames
                .and_then(|usernames| usernames.active_usernames.into_iter().next()),
        })
    }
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
    use std::sync::mpsc;

    use super::*;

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
    fn a_stub_adapter_is_neither_authorized_nor_synced() {
        let mut adapter = TelegramAdapter::stub();

        assert!(!adapter.is_authorized());
        assert_eq!(adapter.wait_until_synced(WAIT), Err(SyncError::Timeout));
        assert_eq!(adapter.account(), Err(AccountUnavailable));
    }
}
