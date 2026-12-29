use super::*;
use crate::domain::chat_folder::{ChatFolder, ChatFolders, ChatListKind};
use crate::domain::message::{DownloadStatus, MessageMedia, MessageStatus};
use std::sync::mpsc;

fn make_test_td_message(id: i64, chat_id: i64, text: &str) -> tdlib_rs::types::Message {
    use tdlib_rs::enums::{MessageContent, MessageSender};
    tdlib_rs::types::Message {
        id,
        sender_id: MessageSender::User(tdlib_rs::types::MessageSenderUser { user_id: 1 }),
        chat_id,
        sending_state: None,
        scheduling_state: None,
        is_outgoing: false,
        is_pinned: false,
        is_from_offline: false,
        can_be_saved: true,
        has_timestamped_media: false,
        is_channel_post: false,
        is_paid_star_suggested_post: false,
        is_paid_ton_suggested_post: false,
        contains_unread_mention: false,
        date: 1609459200,
        edit_date: 0,
        forward_info: None,
        import_info: None,
        interaction_info: None,
        unread_reactions: vec![],
        fact_check: None,
        suggested_post_info: None,
        reply_to: None,
        topic_id: None,
        self_destruct_type: None,
        self_destruct_in: 0.0,
        auto_delete_in: 0.0,
        via_bot_user_id: 0,
        sender_business_bot_user_id: 0,
        sender_boost_count: 0,
        paid_message_star_count: 0,
        author_signature: String::new(),
        media_album_id: 0,
        effect_id: 0,
        restriction_info: None,
        summary_language_code: String::new(),
        content: MessageContent::MessageText(tdlib_rs::types::MessageText {
            text: tdlib_rs::types::FormattedText {
                text: text.to_owned(),
                entities: vec![],
            },
            link_preview: None,
            link_preview_options: None,
        }),
        reply_markup: None,
    }
}

#[test]
fn monitor_maps_new_message_to_chat_update() {
    let (update_tx, update_rx) = mpsc::channel();
    let (signal_tx, signal_rx) = mpsc::channel();
    let mapper = Arc::new(StubMessageMapper);

    let monitor = TelegramChatUpdatesMonitor::start(update_rx, signal_tx, mapper)
        .expect("monitor should start");

    let td_msg = make_test_td_message(42, 123, "Hello from push");
    update_tx
        .send(TdLibUpdate::NewMessage {
            chat_id: 123,
            message: Box::new(td_msg),
        })
        .expect("send should succeed");

    let result = signal_rx.recv_timeout(Duration::from_millis(500));
    match result {
        Ok(ChatUpdate::NewMessage { chat_id, message }) => {
            assert_eq!(chat_id, 123);
            assert_eq!(message.id, 42);
            assert_eq!(message.text, "Hello from push");
            assert_eq!(message.sender_name, "TestUser");
            assert_eq!(message.media, MessageMedia::None);
            assert_eq!(message.status, MessageStatus::Delivered);
        }
        other => panic!("expected NewMessage, got: {other:?}"),
    }

    drop(update_tx);
    drop(monitor);
}

#[test]
fn monitor_maps_delete_messages() {
    let (update_tx, update_rx) = mpsc::channel();
    let (signal_tx, signal_rx) = mpsc::channel();
    let mapper = Arc::new(StubMessageMapper);

    let monitor = TelegramChatUpdatesMonitor::start(update_rx, signal_tx, mapper)
        .expect("monitor should start");

    update_tx
        .send(TdLibUpdate::DeleteMessages {
            chat_id: 100,
            message_ids: vec![1, 2, 3],
        })
        .expect("send should succeed");

    let result = signal_rx.recv_timeout(Duration::from_millis(500));
    match result {
        Ok(ChatUpdate::MessagesDeleted {
            chat_id,
            message_ids,
        }) => {
            assert_eq!(chat_id, 100);
            assert_eq!(message_ids, vec![1, 2, 3]);
        }
        other => panic!("expected MessagesDeleted, got: {other:?}"),
    }

    drop(update_tx);
    drop(monitor);
}

#[test]
fn a_pinned_or_unpinned_message_tells_the_chat_its_pinned_messages_changed() {
    let update = map_update(
        TdLibUpdate::MessageIsPinned { chat_id: 100 },
        &StubMessageMapper,
    );

    assert_eq!(
        update,
        Some(ChatUpdate::PinnedMessagesChanged { chat_id: 100 })
    );
}

#[test]
fn monitor_maps_metadata_updates() {
    let (update_tx, update_rx) = mpsc::channel();
    let (signal_tx, signal_rx) = mpsc::channel();
    let mapper = Arc::new(StubMessageMapper);

    let monitor = TelegramChatUpdatesMonitor::start(update_rx, signal_tx, mapper)
        .expect("monitor should start");

    update_tx
        .send(TdLibUpdate::ChatReadInbox { chat_id: 50 })
        .expect("send should succeed");

    let result = signal_rx.recv_timeout(Duration::from_millis(500));
    match result {
        Ok(ChatUpdate::ChatMetadataChanged { chat_id }) => {
            assert_eq!(chat_id, 50);
        }
        other => panic!("expected ChatMetadataChanged, got: {other:?}"),
    }

    drop(update_tx);
    drop(monitor);
}

#[test]
fn monitor_forwards_user_status_updates() {
    let (update_tx, update_rx) = mpsc::channel();
    let (signal_tx, signal_rx) = mpsc::channel();
    let mapper = Arc::new(StubMessageMapper);

    let monitor = TelegramChatUpdatesMonitor::start(update_rx, signal_tx, mapper)
        .expect("monitor should start");

    update_tx
        .send(TdLibUpdate::UserStatus { user_id: 456 })
        .expect("send should succeed");

    let result = signal_rx.recv_timeout(Duration::from_millis(500));
    match result {
        Ok(ChatUpdate::UserStatusChanged { user_id }) => {
            assert_eq!(user_id, 456);
        }
        other => panic!("expected UserStatusChanged, got: {other:?}"),
    }

    drop(update_tx);
    drop(monitor);
}

#[test]
fn warning_mark_change_asks_for_chat_list_refresh() {
    assert_eq!(
        map_update(TdLibUpdate::WarningMarkChanged, &StubMessageMapper),
        Some(ChatUpdate::WarningMarkChanged)
    );
}

#[test]
fn monitor_stops_when_channel_closed() {
    let (update_tx, update_rx) = mpsc::channel::<TdLibUpdate>();
    let (signal_tx, _signal_rx) = mpsc::channel();
    let mapper = Arc::new(StubMessageMapper);

    let monitor = TelegramChatUpdatesMonitor::start(update_rx, signal_tx, mapper)
        .expect("monitor should start");

    drop(update_tx);
    drop(monitor);
}

/// Drops the monitor on a helper thread and fails the test if the drop
/// (stop + join) does not finish in time instead of hanging the suite.
fn drop_within(monitor: TelegramChatUpdatesMonitor, timeout: Duration) {
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        drop(monitor);
        done_tx.send(()).expect("test thread waits for drop");
    });
    done_rx
        .recv_timeout(timeout)
        .expect("monitor drop must stop and join the worker");
}

#[test]
fn drop_stops_and_joins_worker_while_update_sender_is_alive() {
    let (update_tx, update_rx) = mpsc::channel::<TdLibUpdate>();
    let (signal_tx, _signal_rx) = mpsc::channel();
    let monitor =
        TelegramChatUpdatesMonitor::start(update_rx, signal_tx, Arc::new(StubMessageMapper))
            .expect("monitor should start");

    drop_within(monitor, Duration::from_secs(5));

    assert!(
        update_tx
            .send(TdLibUpdate::UserStatus { user_id: 1 })
            .is_err(),
        "joined worker must have released the update receiver"
    );
}

#[test]
fn drop_stops_worker_under_steady_update_stream() {
    let (update_tx, update_rx) = mpsc::channel::<TdLibUpdate>();
    let (signal_tx, _signal_rx) = mpsc::channel();
    let monitor =
        TelegramChatUpdatesMonitor::start(update_rx, signal_tx, Arc::new(StubMessageMapper))
            .expect("monitor should start");

    // Keeps the worker busy so `recv_timeout` never times out.
    let feeder = thread::spawn(move || {
        while update_tx
            .send(TdLibUpdate::UserStatus { user_id: 1 })
            .is_ok()
        {
            thread::sleep(Duration::from_millis(1));
        }
    });

    drop_within(monitor, Duration::from_secs(5));
    feeder.join().expect("feeder stops once the worker is gone");
}

#[test]
fn inert_monitor_has_no_worker() {
    let monitor = TelegramChatUpdatesMonitor::inert();
    assert!(monitor.worker.is_none());
}

#[test]
fn map_chat_unread_reaction_count_to_metadata_changed() {
    let mapper = StubMessageMapper;
    let update = TdLibUpdate::ChatUnreadReactionCount { chat_id: 42 };

    let result = map_update(update, &mapper);

    assert!(
        matches!(
            result,
            Some(ChatUpdate::ChatMetadataChanged { chat_id: 42 })
        ),
        "expected ChatMetadataChanged, got: {result:?}"
    );
}

#[test]
fn map_chat_title_carries_the_title_the_chat_is_shown_under() {
    let map = |title: &str| {
        let update = TdLibUpdate::ChatTitle {
            chat_id: 42,
            title: title.to_owned(),
        };
        map_update(update, &StubMessageMapper)
    };
    let renamed = |title: &str| {
        Some(ChatUpdate::ChatTitleChanged {
            chat_id: 42,
            title: title.to_owned(),
        })
    };

    assert_eq!(map("New name"), renamed("New name"));
    assert_eq!(map(""), renamed("Deleted"));
}

#[test]
fn map_message_interaction_info_to_reactions_changed() {
    let mapper = StubMessageMapper;
    let update = TdLibUpdate::MessageInteractionInfoChanged {
        chat_id: 10,
        message_id: 20,
        reaction_count: 5,
    };

    let result = map_update(update, &mapper);

    match result {
        Some(ChatUpdate::MessageReactionsChanged {
            chat_id,
            message_id,
            reaction_count,
        }) => {
            assert_eq!(chat_id, 10);
            assert_eq!(message_id, 20);
            assert_eq!(reaction_count, 5);
        }
        other => panic!("expected MessageReactionsChanged, got: {other:?}"),
    }
}

#[test]
fn map_message_buttons_changed_carries_the_new_buttons() {
    use crate::domain::message::{ButtonAction, MessageButton};

    let buttons = vec![vec![MessageButton {
        label: "Next".to_owned(),
        action: ButtonAction::Callback {
            data: "bmV4dA==".to_owned(),
        },
    }]];
    let update = TdLibUpdate::MessageButtonsChanged {
        chat_id: 10,
        message_id: 20,
        buttons: buttons.clone(),
    };

    assert_eq!(
        map_update(update, &StubMessageMapper),
        Some(ChatUpdate::MessageButtonsChanged {
            chat_id: 10,
            message_id: 20,
            buttons,
        })
    );
}

#[test]
fn map_forum_topic_changed_carries_unread_topic_count() {
    let mapper = StubMessageMapper;
    let update = TdLibUpdate::ForumTopicChanged {
        chat_id: 10,
        topic_id: 7,
        unread_topic_count: Some(3),
    };

    let result = map_update(update, &mapper);

    assert!(
        matches!(
            result,
            Some(ChatUpdate::ForumTopicChanged {
                chat_id: 10,
                topic_id: 7,
                unread_topic_count: Some(3),
            })
        ),
        "expected ForumTopicChanged with count, got: {result:?}"
    );
}

#[test]
fn map_forum_topic_info_changed_has_no_count() {
    let mapper = StubMessageMapper;
    let update = TdLibUpdate::ForumTopicInfoChanged {
        chat_id: 10,
        topic_id: 7,
    };

    let result = map_update(update, &mapper);

    assert!(
        matches!(
            result,
            Some(ChatUpdate::ForumTopicChanged {
                chat_id: 10,
                topic_id: 7,
                unread_topic_count: None,
            })
        ),
        "expected ForumTopicChanged without count, got: {result:?}"
    );
}

#[test]
fn map_file_updated_to_domain_download_state() {
    let mapper = StubMessageMapper;
    let update = TdLibUpdate::FileUpdated {
        file: Box::new(tdlib_rs::types::File {
            id: 7,
            size: 0,
            expected_size: 4000,
            local: tdlib_rs::types::LocalFile {
                path: "/tmp/partial.mp4".to_owned(),
                can_be_downloaded: true,
                can_be_deleted: false,
                is_downloading_active: true,
                is_downloading_completed: false,
                download_offset: 0,
                downloaded_prefix_size: 1000,
                downloaded_size: 1000,
            },
            remote: tdlib_rs::types::RemoteFile {
                id: String::new(),
                unique_id: String::new(),
                is_uploading_active: false,
                is_uploading_completed: false,
                uploaded_size: 0,
            },
        }),
    };

    let result = map_update(update, &mapper);

    assert_eq!(
        result,
        Some(ChatUpdate::FileUpdated {
            file_id: 7,
            size: 4000,
            downloaded_size: 1000,
            local_path: None,
            download_status: DownloadStatus::Downloading {
                progress_percent: 25
            },
            upload_progress_percent: None,
        })
    );
}

#[test]
fn map_user_status_to_user_status_changed() {
    let mapper = StubMessageMapper;
    let update = TdLibUpdate::UserStatus { user_id: 42 };

    let result = map_update(update, &mapper);

    assert!(
        matches!(result, Some(ChatUpdate::UserStatusChanged { user_id: 42 })),
        "expected UserStatusChanged, got: {result:?}"
    );
}

#[test]
fn map_unread_chat_count_to_unread_chat_count_changed() {
    let mapper = StubMessageMapper;
    let update = |chat_list, unread_count| TdLibUpdate::UnreadChatCount {
        chat_list,
        unread_count,
    };

    assert_eq!(
        map_update(update(tdlib_rs::enums::ChatList::Archive, 4), &mapper),
        Some(ChatUpdate::UnreadChatCountChanged {
            list: ChatListKind::Archive,
            unread_count: 4,
        })
    );
    assert_eq!(
        map_update(
            update(
                tdlib_rs::enums::ChatList::Folder(tdlib_rs::types::ChatListFolder {
                    chat_folder_id: 7,
                }),
                1,
            ),
            &mapper
        ),
        Some(ChatUpdate::UnreadChatCountChanged {
            list: ChatListKind::Folder(7),
            unread_count: 1,
        })
    );
    assert_eq!(
        map_update(update(tdlib_rs::enums::ChatList::Main, 0), &mapper),
        Some(ChatUpdate::UnreadChatCountChanged {
            list: ChatListKind::Main,
            unread_count: 0,
        })
    );
}

#[test]
fn map_chat_folders_to_chat_folders_changed() {
    let mapper = StubMessageMapper;
    let update = TdLibUpdate::ChatFolders {
        chat_folders: vec![tdlib_rs::types::ChatFolderInfo {
            id: 3,
            name: tdlib_rs::types::ChatFolderName {
                text: tdlib_rs::types::FormattedText {
                    text: "Work".to_owned(),
                    entities: vec![],
                },
                animate_custom_emoji: false,
            },
            ..Default::default()
        }],
        main_chat_list_position: 1,
    };

    let result = map_update(update, &mapper);

    assert_eq!(
        result,
        Some(ChatUpdate::ChatFoldersChanged {
            folders: ChatFolders {
                folders: vec![ChatFolder {
                    id: 3,
                    title: "Work".to_owned(),
                }],
                main_list_position: 1,
            },
        })
    );
}

#[test]
fn map_message_send_failed_carries_the_chat_and_telegrams_reason() {
    let update = TdLibUpdate::MessageSendFailed {
        chat_id: 42,
        old_message_id: 1,
        message_id: 2,
        code: 400,
        message: "CHAT_SEND_MEDIA_FORBIDDEN".to_owned(),
        retry_after: 0.0,
    };

    assert_eq!(
        map_update(update, &StubMessageMapper),
        Some(ChatUpdate::MessageSendFailed {
            chat_id: 42,
            reason: "CHAT_SEND_MEDIA_FORBIDDEN".to_owned(),
        })
    );
}
