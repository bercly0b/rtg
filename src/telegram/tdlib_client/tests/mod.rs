use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use super::types::{AuthStateUpdate, TdLibConfig, TdLibError, TDLIB_ERROR_ALL_CHATS_LOADED};
use super::update_loop::map_connection_state;
use super::TdLibClient;
use crate::domain::events::ConnectivityStatus;
use crate::telegram::tdlib_cache::TdLibCache;
use crate::telegram::tdlib_updates::TdLibUpdate;

#[test]
fn config_stores_all_fields() {
    let config = TdLibConfig {
        api_id: 12345,
        api_hash: "test_hash".into(),
        database_directory: PathBuf::from("/tmp/test_db"),
        files_directory: PathBuf::from("/tmp/test_files"),
        log_file: PathBuf::from("/tmp/test_logs/tdlib.log"),
        verbose: false,
    };

    assert_eq!(config.api_id, 12345);
    assert_eq!(config.api_hash, "test_hash");
    assert_eq!(config.database_directory, PathBuf::from("/tmp/test_db"));
    assert_eq!(config.files_directory, PathBuf::from("/tmp/test_files"));
    assert_eq!(config.log_file, PathBuf::from("/tmp/test_logs/tdlib.log"));
}

#[test]
fn tdlib_error_all_chats_loaded_code_is_404() {
    assert_eq!(TDLIB_ERROR_ALL_CHATS_LOADED, 404);
}

#[test]
fn request_error_displays_code_and_message() {
    let error = TdLibError::Request {
        code: 404,
        message: "Chat list loading completed".to_owned(),
    };
    let display = format!("{error}");
    assert!(display.contains("404"));
    assert!(display.contains("Chat list loading completed"));
}

#[test]
fn tdlib_rs_error_converts_into_request_error() {
    let error = TdLibError::from(tdlib_rs::types::Error {
        code: 400,
        message: "Chat not found".to_owned(),
    });

    assert!(matches!(
        error,
        TdLibError::Request { code: 400, ref message } if message == "Chat not found"
    ));
}

impl TdLibClient {
    /// Builds a client with no TDLib behind it whose authorization states come
    /// from `auth_state_rx`. It starts closed, so dropping it does not warn.
    pub(crate) fn with_auth_states(auth_state_rx: mpsc::Receiver<AuthStateUpdate>) -> Self {
        Self {
            client_id: 0,
            config: TdLibConfig {
                api_id: 1,
                api_hash: "hash".into(),
                database_directory: PathBuf::from("/tmp/test_db"),
                files_directory: PathBuf::from("/tmp/test_files"),
                log_file: PathBuf::from("/tmp/test_logs/tdlib.log"),
                verbose: false,
            },
            rt: Arc::new(tokio::runtime::Runtime::new().expect("runtime should build")),
            auth_state_rx: Mutex::new(auth_state_rx),
            update_rx: Mutex::new(None),
            connectivity_rx: Mutex::new(None),
            update_thread: Mutex::new(None),
            is_closed: AtomicBool::new(true),
            cache: TdLibCache::new(),
        }
    }
}

#[test]
fn recv_auth_state_reports_poisoned_lock_as_internal_error() {
    let (_auth_state_tx, auth_state_rx) = mpsc::channel();
    let client = TdLibClient::with_auth_states(auth_state_rx);
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        let _guard = client.auth_state_rx.lock();
        panic!("poison the auth state receiver lock");
    }));

    let result = client.recv_auth_state(Duration::from_millis(1));

    assert!(matches!(result, Err(TdLibError::Internal { .. })));
}

#[test]
fn recv_latest_auth_state_returns_newest_queued_state_and_drains_queue() {
    use tdlib_rs::enums::AuthorizationState;

    let (auth_state_tx, auth_state_rx) = mpsc::channel();
    let client = TdLibClient::with_auth_states(auth_state_rx);
    auth_state_tx
        .send(auth_state(AuthorizationState::LoggingOut))
        .unwrap();
    auth_state_tx
        .send(auth_state(AuthorizationState::WaitPhoneNumber))
        .unwrap();

    let latest = client.recv_latest_auth_state().expect("lock is healthy");

    assert!(matches!(
        latest,
        Some(AuthStateUpdate {
            state: AuthorizationState::WaitPhoneNumber
        })
    ));
    assert!(client
        .recv_latest_auth_state()
        .expect("lock is healthy")
        .is_none());
}

#[test]
fn recv_latest_auth_state_returns_none_when_nothing_is_queued() {
    let (_auth_state_tx, auth_state_rx) = mpsc::channel();
    let client = TdLibClient::with_auth_states(auth_state_rx);

    let latest = client.recv_latest_auth_state().expect("lock is healthy");

    assert!(latest.is_none());
}

#[test]
fn config_debug_redacts_api_hash() {
    let config = TdLibConfig {
        api_id: 12345,
        api_hash: "secret_hash".into(),
        database_directory: PathBuf::from("/tmp/test_db"),
        files_directory: PathBuf::from("/tmp/test_files"),
        log_file: PathBuf::from("/tmp/test_logs/tdlib.log"),
        verbose: false,
    };

    let debug_output = format!("{:?}", config);
    assert!(debug_output.contains("[REDACTED]"));
    assert!(!debug_output.contains("secret_hash"));
}

#[test]
fn map_connection_state_covers_all_tdlib_variants() {
    use tdlib_rs::enums::ConnectionState;

    assert_eq!(
        map_connection_state(&ConnectionState::WaitingForNetwork),
        ConnectivityStatus::Disconnected
    );
    assert_eq!(
        map_connection_state(&ConnectionState::ConnectingToProxy),
        ConnectivityStatus::Connecting
    );
    assert_eq!(
        map_connection_state(&ConnectionState::Connecting),
        ConnectivityStatus::Connecting
    );
    assert_eq!(
        map_connection_state(&ConnectionState::Updating),
        ConnectivityStatus::Updating
    );
    assert_eq!(
        map_connection_state(&ConnectionState::Ready),
        ConnectivityStatus::Connected
    );
}

#[test]
fn publish_unread_reaction_count_updates_cache_and_emits_update() {
    let cache = crate::telegram::tdlib_cache::TdLibCache::new();
    let chat = crate::telegram::tdlib_cache::tests::make_test_chat(42, "General");
    cache.upsert_chat(chat);

    let (tx, rx) = mpsc::channel();

    TdLibClient::publish_unread_reaction_count(&tx, &cache, 42, 0);

    let cached = cache.get_chat(42).expect("chat should exist in cache");
    assert_eq!(cached.unread_reaction_count, 0);

    match rx.recv().expect("should emit unread reaction update") {
        TdLibUpdate::ChatUnreadReactionCount { chat_id } => assert_eq!(chat_id, 42),
        other => panic!("unexpected update kind: {}", other.kind()),
    }
}

#[test]
fn chat_action_bar_update_reaches_cache_and_asks_for_redraw() {
    use super::warning_marks::apply_chat_action_bar;
    use crate::telegram::tdlib_cache::tests::{make_stranger_action_bar, make_test_chat};

    let cache = crate::telegram::tdlib_cache::TdLibCache::new();
    cache.upsert_chat(make_test_chat(42, "Ivan"));
    let (tx, rx) = mpsc::channel();

    apply_chat_action_bar(
        &tx,
        &cache,
        tdlib_rs::types::UpdateChatActionBar {
            chat_id: 42,
            action_bar: Some(make_stranger_action_bar()),
        },
    );

    assert!(cache.get_chat(42).unwrap().has_report_add_block_bar);
    assert!(matches!(rx.try_recv(), Ok(TdLibUpdate::WarningMarkChanged)));

    apply_chat_action_bar(
        &tx,
        &cache,
        tdlib_rs::types::UpdateChatActionBar {
            chat_id: 42,
            action_bar: None,
        },
    );

    assert!(!cache.get_chat(42).unwrap().has_report_add_block_bar);
    assert!(matches!(rx.try_recv(), Ok(TdLibUpdate::WarningMarkChanged)));
}

#[test]
fn user_update_asks_for_redraw_only_when_scam_or_fake_changes() {
    use super::warning_marks::apply_user;
    use crate::telegram::tdlib_cache::tests::{make_test_user, make_verification_status};

    let cache = crate::telegram::tdlib_cache::TdLibCache::new();
    let (tx, rx) = mpsc::channel();
    let user = |first_name: &str, is_scam, is_fake| {
        let mut user = make_test_user(7, first_name);
        user.verification_status = Some(make_verification_status(is_scam, is_fake));
        user
    };

    apply_user(&tx, &cache, user("Bonus", true, false));
    assert!(rx.try_recv().is_err(), "a new user needs no redraw");

    apply_user(&tx, &cache, user("Renamed", true, false));
    assert!(rx.try_recv().is_err(), "the marks did not change");
    assert_eq!(cache.get_user(7).unwrap().first_name, "Renamed");

    apply_user(&tx, &cache, user("Renamed", false, true));
    assert!(matches!(rx.try_recv(), Ok(TdLibUpdate::WarningMarkChanged)));

    apply_user(&tx, &cache, make_test_user(7, "Renamed"));
    assert!(matches!(rx.try_recv(), Ok(TdLibUpdate::WarningMarkChanged)));
}

#[test]
fn chat_title_update_reaches_cache_and_asks_to_refresh_the_chat() {
    use super::chat_title::apply_chat_title;
    use crate::telegram::tdlib_cache::tests::make_test_chat;

    let cache = crate::telegram::tdlib_cache::TdLibCache::new();
    cache.upsert_chat(make_test_chat(42, "Old name"));
    let (tx, rx) = mpsc::channel();

    apply_chat_title(
        &tx,
        &cache,
        tdlib_rs::types::UpdateChatTitle {
            chat_id: 42,
            title: "New name".to_owned(),
        },
    );

    assert_eq!(cache.get_chat(42).unwrap().title, "New name");
    match rx.try_recv().expect("should emit the title update") {
        TdLibUpdate::ChatTitle { chat_id, title } => {
            assert_eq!((chat_id, title.as_str()), (42, "New name"));
        }
        other => panic!("unexpected update kind: {}", other.kind()),
    }
}

#[test]
fn forum_topic_id_extracts_forum_topic() {
    use super::update_loop::forum_topic_id;

    let mut message = crate::telegram::tdlib_cache::tests::make_test_topic_message(1);
    assert_eq!(forum_topic_id(&message), None);

    message.topic_id = Some(tdlib_rs::enums::MessageTopic::Forum(
        tdlib_rs::types::MessageTopicForum { forum_topic_id: 7 },
    ));
    assert_eq!(forum_topic_id(&message), Some(7));

    message.topic_id = Some(tdlib_rs::enums::MessageTopic::SavedMessages(
        tdlib_rs::types::MessageTopicSavedMessages {
            saved_messages_topic_id: 3,
        },
    ));
    assert_eq!(forum_topic_id(&message), None);
}

#[test]
fn forward_update_delivers_to_live_receiver() {
    use super::update_loop::forward_update;

    let (tx, rx) = mpsc::channel();

    forward_update(&tx, TdLibUpdate::UserStatus { user_id: 7 });

    match rx.try_recv().expect("update should be delivered") {
        TdLibUpdate::UserStatus { user_id } => assert_eq!(user_id, 7),
        other => panic!("unexpected update kind: {}", other.kind()),
    }
}

#[test]
fn forward_update_tolerates_dropped_receiver() {
    use super::update_loop::forward_update;

    let (tx, rx) = mpsc::channel();
    drop(rx);

    forward_update(&tx, TdLibUpdate::UserStatus { user_id: 7 });
}

fn auth_state(state: tdlib_rs::enums::AuthorizationState) -> super::types::AuthStateUpdate {
    super::types::AuthStateUpdate { state }
}

#[test]
fn await_closed_and_join_waits_for_closed_then_joins_update_loop() {
    use super::shutdown::await_closed_and_join;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tdlib_rs::enums::AuthorizationState;

    let (tx, rx) = mpsc::channel();
    let loop_finished = Arc::new(AtomicBool::new(false));
    let update_loop = {
        let loop_finished = Arc::clone(&loop_finished);
        std::thread::spawn(move || {
            tx.send(auth_state(AuthorizationState::Ready)).unwrap();
            tx.send(auth_state(AuthorizationState::Closing)).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            tx.send(auth_state(AuthorizationState::Closed)).unwrap();
            loop_finished.store(true, Ordering::Release);
        })
    };

    await_closed_and_join(&rx, Some(update_loop), std::time::Duration::from_secs(5))
        .expect("close should complete once Closed arrives");

    assert!(loop_finished.load(Ordering::Acquire));
}

#[test]
fn await_closed_and_join_times_out_without_closed() {
    use super::shutdown::await_closed_and_join;
    use tdlib_rs::enums::AuthorizationState;

    let (tx, rx) = mpsc::channel();
    tx.send(auth_state(AuthorizationState::Closing)).unwrap();

    let error = await_closed_and_join(&rx, None, std::time::Duration::from_millis(50))
        .expect_err("close must not complete without Closed");

    assert!(matches!(error, TdLibError::Timeout { .. }), "got: {error}");
}

#[test]
fn await_closed_and_join_accepts_update_loop_that_already_stopped() {
    use super::shutdown::await_closed_and_join;

    let (tx, rx) = mpsc::channel::<super::types::AuthStateUpdate>();
    let update_loop = std::thread::spawn(move || drop(tx));

    await_closed_and_join(&rx, Some(update_loop), std::time::Duration::from_secs(5))
        .expect("a stopped update loop means TDLib already reported Closed");
}
