use super::*;

#[test]
fn l_on_photo_with_custom_handler_opens_playback_popup() {
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().join("rtg_test_photo_custom.jpg");
    std::fs::write(&tmp, b"fake").unwrap();
    let path = tmp.to_str().unwrap();

    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Chat")],
        1,
        vec![photo_message_downloaded(10, path)],
    );
    o.media
        .open_handlers
        .insert("image/*".to_owned(), "true {file_path}".to_owned());

    o.handle_event(AppEvent::InputKey(KeyInput::new("l", false)))
        .unwrap();

    let popup = o
        .state()
        .command_popup()
        .expect("playback popup should open for photo with custom handler");
    assert_eq!(popup.title(), "Playing");
    assert_eq!(
        popup.kind(),
        crate::domain::command_popup_state::CommandPopupKind::Playback
    );
    assert!(matches!(
        o.take_effects().as_slice(),
        [ShellEffect::StreamCommandOutput(_)]
    ));
}

#[test]
fn l_on_photo_without_handler_dispatches_open_no_popup() {
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().join("rtg_test_photo_default.jpg");
    std::fs::write(&tmp, b"fake").unwrap();
    let path = tmp.to_str().unwrap();

    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Chat")],
        1,
        vec![photo_message_downloaded(10, path)],
    );

    o.handle_event(AppEvent::InputKey(KeyInput::new("l", false)))
        .unwrap();
    assert!(o.state().command_popup().is_none());
}

#[test]
fn l_on_video_without_handler_dispatches_open_no_popup() {
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().join("rtg_test_video_default.mp4");
    std::fs::write(&tmp, b"fake").unwrap();
    let path = tmp.to_str().unwrap();

    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Chat")],
        1,
        vec![video_message_downloaded(10, path)],
    );

    o.handle_event(AppEvent::InputKey(KeyInput::new("l", false)))
        .unwrap();
    assert!(o.state().command_popup().is_none());
}

#[test]
fn l_on_not_downloaded_file_shows_notification() {
    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Chat")],
        1,
        vec![voice_message_not_downloaded(10)],
    );

    o.handle_event(AppEvent::InputKey(KeyInput::new("l", false)))
        .unwrap();
    assert!(o.state().command_popup().is_none());
    assert!(o.state().active_notification().is_some());
}

#[test]
fn open_file_failed_shows_notification() {
    let mut o = make_orchestrator();

    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::OpenFileFailed {
            stderr: "No application knows how to open this file".to_owned(),
        },
    ]))
    .unwrap();

    let notification = o
        .state()
        .active_notification()
        .expect("notification should be set");
    assert!(notification.contains("Open failed"));
}

#[test]
fn open_file_failed_empty_stderr_shows_config_hint() {
    let mut o = make_orchestrator();

    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::OpenFileFailed {
            stderr: String::new(),
        },
    ]))
    .unwrap();

    let notification = o
        .state()
        .active_notification()
        .expect("notification should be set");
    assert!(notification.contains("config.toml"));
}

#[test]
fn l_on_video_with_custom_handler_opens_playback_popup() {
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().join("rtg_test_video_mpv.mp4");
    std::fs::write(&tmp, b"fake").unwrap();
    let path = tmp.to_str().unwrap();

    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Chat")],
        1,
        vec![video_message_downloaded(10, path)],
    );
    o.media
        .open_handlers
        .insert("video/*".to_owned(), "true {file_path}".to_owned());

    o.handle_event(AppEvent::InputKey(KeyInput::new("l", false)))
        .unwrap();

    let popup = o
        .state()
        .command_popup()
        .expect("playback popup should open for video with custom handler");
    assert_eq!(popup.title(), "Playing");
    assert_eq!(
        popup.kind(),
        crate::domain::command_popup_state::CommandPopupKind::Playback
    );
}

#[test]
fn l_on_document_with_custom_handler_opens_playback_popup() {
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().join("rtg_test_doc.pdf");
    std::fs::write(&tmp, b"fake").unwrap();
    let path = tmp.to_str().unwrap();

    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Chat")],
        1,
        vec![Message {
            buttons: Vec::new(),
            id: 10,
            sender_name: "User".to_owned(),
            text: String::new(),
            timestamp_ms: 1000,
            is_outgoing: false,
            media: crate::domain::message::MessageMedia::Document,
            status: crate::domain::message::MessageStatus::Delivered,
            file_info: Some(crate::domain::message::FileInfo {
                file_id: 10,
                local_path: Some(path.to_owned()),
                mime_type: "application/pdf".to_owned(),
                size: Some(20_000),
                duration: None,
                file_name: Some("doc.pdf".to_owned()),
                is_listened: false,
                download_status: crate::domain::message::DownloadStatus::Completed,
                upload_progress_percent: None,
            }),
            call_info: None,
            reply_to: None,
            forward_info: None,
            reaction_count: 0,
            links: Vec::new(),
            is_edited: false,
            sender: None,
            is_service: false,
        }],
    );
    o.media
        .open_handlers
        .insert("application/pdf".to_owned(), "true {file_path}".to_owned());

    o.handle_event(AppEvent::InputKey(KeyInput::new("l", false)))
        .unwrap();

    let popup = o
        .state()
        .command_popup()
        .expect("playback popup should open for document with custom handler");
    assert_eq!(popup.title(), "Playing");
}

#[test]
fn l_on_sticker_is_ignored() {
    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Chat")],
        1,
        vec![Message {
            buttons: Vec::new(),
            id: 10,
            sender_name: "User".to_owned(),
            text: String::new(),
            timestamp_ms: 1000,
            is_outgoing: false,
            media: crate::domain::message::MessageMedia::Sticker,
            status: crate::domain::message::MessageStatus::Delivered,
            file_info: Some(crate::domain::message::FileInfo {
                file_id: 10,
                local_path: Some("/tmp/sticker.webp".to_owned()),
                mime_type: "image/webp".to_owned(),
                size: Some(5000),
                duration: None,
                file_name: None,
                is_listened: false,
                download_status: crate::domain::message::DownloadStatus::Completed,
                upload_progress_percent: None,
            }),
            call_info: None,
            reply_to: None,
            forward_info: None,
            reaction_count: 0,
            links: Vec::new(),
            is_edited: false,
            sender: None,
            is_service: false,
        }],
    );

    o.handle_event(AppEvent::InputKey(KeyInput::new("l", false)))
        .unwrap();
    assert!(o.state().command_popup().is_none());
}

#[test]
fn l_with_missing_handler_binary_notifies_start_error() {
    let tmp_dir = tempfile::tempdir().unwrap();
    let tmp = tmp_dir.path().join("rtg_test_photo_missing_handler.jpg");
    std::fs::write(&tmp, b"fake").unwrap();
    let path = tmp.to_str().unwrap();

    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Chat")],
        1,
        vec![photo_message_downloaded(10, path)],
    );
    o.media.open_handlers.insert(
        "image/*".to_owned(),
        "rtg-test-missing-binary {file_path}".to_owned(),
    );

    o.handle_event(AppEvent::InputKey(KeyInput::new("l", false)))
        .unwrap();

    assert!(o.state().command_popup().is_none());
    assert!(o.media.command_handle.is_none());
    assert!(o.take_effects().is_empty());
    let notification = o.state().active_notification().unwrap_or_default();
    assert!(
        notification.starts_with("Open failed: failed to start `rtg-test-missing-binary`"),
        "{notification}"
    );
}
