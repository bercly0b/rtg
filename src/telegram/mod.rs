//! Telegram integration layer: API clients and event mapping.

mod agent_impl;
mod auth_impl;
mod chat_updates;
mod connectivity;
mod forward_impl;
mod message_pagination;
mod search_impl;
mod status_tracker;
mod tdlib_auth;
mod tdlib_cache;
mod tdlib_client;
mod tdlib_mappers;
mod tdlib_updates;
mod trait_impls;

use std::sync::mpsc::{Receiver, Sender};

use status_tracker::StatusTracker;
use tdlib_auth::TdLibAuthBackend;
use tdlib_client::TdLibError;

pub use chat_updates::{ChatUpdatesMonitorStartError, TelegramChatUpdatesMonitor};
pub use connectivity::{ConnectivityMonitorStartError, TelegramConnectivityMonitor};

use crate::{
    domain::{events::ConnectivityStatus, status::AuthConnectivityStatus},
    infra::{config::TelegramConfig, storage_layout::StorageLayout},
    usecases::guided_auth::AuthBackendError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum BackendKind {
    Stub,
    /// Stub that reports as authorized (for testing startup flow).
    #[cfg(test)]
    StubAuthorized,
    TdLib,
}

pub struct TelegramAdapter {
    backend_kind: BackendKind,
    tdlib_backend: Option<TdLibAuthBackend>,
    status_tracker: StatusTracker,
}

impl std::fmt::Debug for TelegramAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelegramAdapter")
            .field("backend_kind", &self.backend_kind)
            .finish()
    }
}

impl TelegramAdapter {
    pub fn stub() -> Self {
        Self {
            backend_kind: BackendKind::Stub,
            tdlib_backend: None,
            status_tracker: StatusTracker::new(),
        }
    }

    /// Creates a stub adapter that reports as authorized.
    ///
    /// Used in tests to verify the `LaunchTui` startup path without
    /// requiring a real TDLib connection.
    #[cfg(test)]
    pub fn stub_authorized() -> Self {
        Self {
            backend_kind: BackendKind::StubAuthorized,
            tdlib_backend: None,
            status_tracker: StatusTracker::new(),
        }
    }

    pub fn from_config(config: &TelegramConfig, verbose: bool) -> Result<Self, AuthBackendError> {
        let layout = StorageLayout::resolve().map_err(|error| AuthBackendError::Transient {
            code: "AUTH_SESSION_STORE_UNAVAILABLE",
            message: format!("failed to resolve storage layout: {error}"),
        })?;

        let backend = TdLibAuthBackend::new(config, &layout, verbose)?;
        Ok(Self {
            backend_kind: BackendKind::TdLib,
            tdlib_backend: Some(backend),
            status_tracker: StatusTracker::new(),
        })
    }

    pub fn start_connectivity_monitor(
        &self,
        status_tx: Sender<ConnectivityStatus>,
    ) -> Result<TelegramConnectivityMonitor, ConnectivityMonitorStartError> {
        let backend = self
            .tdlib_backend
            .as_ref()
            .ok_or(ConnectivityMonitorStartError::StartupRejected)?;

        let connectivity_rx = backend
            .take_connectivity_receiver()
            .ok_or(ConnectivityMonitorStartError::StartupRejected)?;

        let tracker = self.status_tracker.clone();
        TelegramConnectivityMonitor::start(connectivity_rx, status_tx, move |status| {
            tracker.on_connectivity_changed(status);
        })
    }

    pub fn start_chat_updates_monitor(
        &self,
        updates_tx: Sender<crate::domain::events::ChatUpdate>,
    ) -> Result<TelegramChatUpdatesMonitor, ChatUpdatesMonitorStartError> {
        let backend = self
            .tdlib_backend
            .as_ref()
            .ok_or(ChatUpdatesMonitorStartError::StartupRejected)?;

        let update_rx = backend
            .take_update_receiver()
            .ok_or(ChatUpdatesMonitorStartError::StartupRejected)?;

        let mapper = backend.create_message_mapper();

        TelegramChatUpdatesMonitor::start(update_rx, updates_tx, mapper)
    }

    #[cfg_attr(not(test), allow(dead_code, reason = "used only by tests"))]
    pub fn subscribe_status(&self) -> Receiver<AuthConnectivityStatus> {
        self.status_tracker.subscribe()
    }

    pub fn status_snapshot(&self) -> AuthConnectivityStatus {
        self.status_tracker.snapshot()
    }

    #[cfg_attr(not(test), allow(dead_code, reason = "used only by tests"))]
    pub fn record_connectivity_status(&self, status: ConnectivityStatus) {
        self.status_tracker.on_connectivity_changed(status);
    }

    /// Brings the cached TDLib authorization state up to date, waiting for
    /// TDLib to report one if it is still starting. A no-op for stub backends.
    pub fn refresh_authorization_status(&mut self) -> Result<(), AuthBackendError> {
        match self.tdlib_backend.as_mut() {
            Some(backend) => backend.refresh_authorization_status(),
            None => Ok(()),
        }
    }

    /// Checks whether TDLib last reported the session as authorized (`Ready`).
    ///
    /// Reads the cached state only; `refresh_authorization_status` brings it
    /// up to date. Returns `false` for stub backends or when TDLib is not yet
    /// authorized (e.g. waiting for phone number, code, or password).
    pub fn is_authorized_cached(&self) -> bool {
        #[cfg(test)]
        if matches!(self.backend_kind, BackendKind::StubAuthorized) {
            return true;
        }

        self.tdlib_backend
            .as_ref()
            .is_some_and(TdLibAuthBackend::is_authorized_cached)
    }

    /// Closes TDLib, blocking until it reports `AuthorizationState::Closed`
    /// and its update loop has stopped. A no-op for stub backends.
    pub fn close(&self) -> Result<(), TdLibError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.close(),
            None => Ok(()),
        }
    }
}

/// Returns the telegram module name for smoke checks.
pub fn module_name() -> &'static str {
    "telegram"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecases::{
        chat_lifecycle::{
            ChatLifecycle, ChatLifecycleError, ChatListMover, ChatReadMarker, MessageDeleter,
        },
        forward_message::{ForwardMessageError, MessageForwarder},
        guided_auth::TelegramAuthClient,
        list_chats::{ListChatsSource, ListChatsSourceError},
        load_messages::{MessagesSource, MessagesSourceError},
        logout::LogoutSession,
        send_message::{MessageSender, SendMessageSourceError},
    };

    #[test]
    fn status_stream_emits_initial_payload_contract() {
        let adapter = TelegramAdapter::stub();
        let rx = adapter.subscribe_status();

        let initial = rx.recv().expect("initial status snapshot");
        assert_eq!(initial.auth.as_label(), "AUTH_NOT_STARTED");
        assert_eq!(initial.connectivity.as_label(), "CONNECTIVITY_UNKNOWN");
        assert_eq!(initial.last_error, None);
        assert!(initial.updated_at_unix_ms > 0);
    }

    #[test]
    fn slow_tdlib_start_with_a_stored_session_launches_tui() {
        use crate::usecases::startup::{plan_startup, StartupFlowState};
        use std::{sync::mpsc, thread, time::Duration};
        use tdlib_client::AuthStateUpdate;
        use tdlib_rs::enums::AuthorizationState;

        let (auth_state_tx, auth_state_rx) = mpsc::channel();
        let mut adapter = TelegramAdapter {
            backend_kind: BackendKind::TdLib,
            tdlib_backend: Some(TdLibAuthBackend::with_auth_states(auth_state_rx)),
            status_tracker: StatusTracker::new(),
        };
        let tdlib = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            auth_state_tx
                .send(AuthStateUpdate {
                    state: AuthorizationState::Ready,
                })
                .unwrap();
        });

        let plan = plan_startup(&mut adapter);

        assert_eq!(plan.state, StartupFlowState::LaunchTui);
        tdlib.join().unwrap();
    }

    #[test]
    fn status_stream_tracks_auth_error_and_connectivity_transition() {
        let mut adapter = TelegramAdapter::stub();
        let rx = adapter.subscribe_status();
        let _ = rx.recv().expect("initial status snapshot");

        let result = adapter.request_login_code("+15551234567");
        assert!(result.is_err());

        adapter.record_connectivity_status(ConnectivityStatus::Connecting);

        let mut snapshots = Vec::new();
        while let Ok(snapshot) = rx.try_recv() {
            snapshots.push(snapshot);
        }

        assert!(snapshots
            .iter()
            .any(|item| item.auth.as_label() == "AUTH_IN_PROGRESS"));
        assert!(snapshots.iter().any(|item| {
            item.auth.as_label() == "AUTH_FATAL_FAILURE"
                && item.last_error.as_ref().map(|err| err.code.as_str())
                    == Some("AUTH_BACKEND_UNAVAILABLE")
        }));
        assert!(snapshots
            .iter()
            .any(|item| item.connectivity.as_label() == "CONNECTIVITY_DEGRADED"));
    }

    #[test]
    fn disconnect_and_reset_sets_disconnected_snapshot() {
        let mut adapter = TelegramAdapter::stub();
        adapter.record_connectivity_status(ConnectivityStatus::Connected);

        adapter
            .disconnect_and_reset()
            .expect("stub backend has no TDLib to close");

        let snapshot = adapter.status_snapshot();
        assert_eq!(snapshot.auth.as_label(), "AUTH_NOT_STARTED");
        assert_eq!(snapshot.connectivity.as_label(), "CONNECTIVITY_UNAVAILABLE");
        assert_eq!(snapshot.last_error, None);
    }

    #[test]
    fn list_chats_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();

        let error = adapter
            .list_chats(crate::domain::chat_folder::ChatListKind::Main, 20, false)
            .expect_err("stub adapter should fail");

        assert_eq!(error, ListChatsSourceError::Unavailable);
    }

    #[test]
    fn list_messages_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();

        let error = adapter
            .list_messages(
                1,
                None,
                20,
                crate::usecases::load_messages::HistoryPart::Latest,
            )
            .expect_err("stub adapter should fail");

        assert_eq!(error, MessagesSourceError::Unavailable);
    }

    #[test]
    fn send_message_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();

        let error = adapter
            .send_message(1, None, "hello", None)
            .expect_err("stub adapter should fail");

        assert_eq!(error, SendMessageSourceError::Unavailable);
    }

    #[test]
    fn forwarding_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();
        let message = crate::domain::message::MessageLocation {
            chat_id: 1,
            message_id: 2,
        };

        assert_eq!(
            adapter.can_be_forwarded(message),
            Err(SendMessageSourceError::Unavailable)
        );
        assert_eq!(
            adapter.forward_message(message, 3, None),
            Err(ForwardMessageError::Source(
                SendMessageSourceError::Unavailable
            ))
        );
    }

    #[test]
    fn open_chat_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();

        let error = adapter.open_chat(1).expect_err("stub adapter should fail");

        assert_eq!(error, ChatLifecycleError::Unavailable);
    }

    #[test]
    fn close_is_a_no_op_for_stub_backend() {
        let adapter = TelegramAdapter::stub();

        adapter.close().expect("stub backend has no TDLib to close");
    }

    #[test]
    fn close_chat_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();

        let error = adapter.close_chat(1).expect_err("stub adapter should fail");

        assert_eq!(error, ChatLifecycleError::Unavailable);
    }

    #[test]
    fn mark_messages_read_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();

        let error = adapter
            .mark_messages_read(1, None, vec![1, 2, 3])
            .expect_err("stub adapter should fail");

        assert_eq!(error, ChatLifecycleError::Unavailable);
    }

    #[test]
    fn add_chat_to_list_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();

        let error = adapter
            .add_chat_to_list(1, crate::domain::chat_folder::ChatListKind::Archive)
            .expect_err("stub adapter should fail");

        assert_eq!(error, ChatLifecycleError::Unavailable);
    }

    #[test]
    fn delete_messages_returns_unavailable_when_backend_is_not_configured() {
        let adapter = TelegramAdapter::stub();

        let error = adapter
            .delete_messages(1, vec![1, 2], true)
            .expect_err("stub adapter should fail");

        assert_eq!(error, ChatLifecycleError::Unavailable);
    }
}
