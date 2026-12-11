mod error_mapping;
mod file_ops;
mod forwarding;
mod pinned;
mod task_result;

use crate::domain::global_search_state::SearchedChat;
use crate::domain::message_input_state::{OutgoingForward, OutgoingMessage};
use crate::usecases::{
    background::TaskDispatcher,
    chat_subtitle::{ChatInfoQuery, ChatSubtitleQuery},
    message_info::MessageInfoQuery,
    message_reactions::AvailableReactionsQuery,
};

/// Stub dispatcher that ignores every dispatched operation.
pub struct StubTaskDispatcher;

impl TaskDispatcher for StubTaskDispatcher {
    fn dispatch_chat_list(
        &self,
        _list: crate::domain::chat_folder::ChatListKind,
        _force: bool,
        _limit: usize,
    ) {
    }

    fn dispatch_load_forum_topics(&self, _chat_id: i64) {}

    fn dispatch_forum_unread_counts(&self, _chat_ids: Vec<i64>) {}

    fn dispatch_load_messages(&self, _chat_id: i64, _topic_id: Option<i32>) {}

    fn dispatch_load_older_messages(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _from_message_id: i64,
    ) {
    }

    fn dispatch_load_newer_messages(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _from_message_id: i64,
    ) {
    }

    fn dispatch_load_messages_around(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _message_id: i64,
    ) {
    }

    fn dispatch_send_message(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _message: OutgoingMessage,
    ) {
    }

    fn dispatch_edit_message(&self, _chat_id: i64, _message_id: i64, _text: String) {}

    fn dispatch_open_chat(&self, _chat_id: i64) {}

    fn dispatch_close_chat(&self, _chat_id: i64) {}

    fn dispatch_mark_as_read(&self, _chat_id: i64, _topic_id: Option<i32>, _message_ids: Vec<i64>) {
    }

    fn dispatch_mark_chat_as_read(&self, _chat_id: i64, _last_message_id: i64) {}

    fn dispatch_prefetch_messages(&self, _chat_id: i64, _topic_id: Option<i32>) {}

    fn dispatch_add_chat_to_list(
        &self,
        _chat_id: i64,
        _list: crate::domain::chat_folder::ChatListKind,
    ) {
    }

    fn dispatch_delete_message(&self, _chat_id: i64, _message_id: i64) {}

    fn dispatch_chat_subtitle(&self, _query: ChatSubtitleQuery) {}

    fn dispatch_send_voice(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _file_path: String,
        _pending_id: i64,
    ) {
    }

    fn dispatch_send_attachment(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _attachment: crate::domain::attachment::OutgoingAttachment,
    ) {
    }

    fn dispatch_list_files(&self, _listing_id: u64, _list_cmd: String, _dirs: Vec<String>) {}

    fn dispatch_stop_file_listing(&self) {}

    fn dispatch_download_file(&self, _file_id: i32) {}

    fn dispatch_chat_info(&self, _query: ChatInfoQuery) {}

    fn dispatch_open_file(&self, _cmd_template: String, _file_path: String) {}

    fn dispatch_save_file(&self, _file_id: i32, _local_path: String, _file_name: Option<String>) {}

    fn dispatch_message_info(&self, _query: MessageInfoQuery) {}

    fn dispatch_available_reactions(&self, _query: AvailableReactionsQuery) {}

    fn dispatch_add_reaction(&self, _chat_id: i64, _message_id: i64, _emoji: String) {}

    fn dispatch_remove_reaction(&self, _chat_id: i64, _message_id: i64, _emoji: String) {}

    fn dispatch_resolve_mention(&self, _username: String) {}
    fn dispatch_locate_message(&self, _location: crate::domain::message::MessageLocation) {}

    fn dispatch_search_chats(
        &self,
        _query: String,
        _scope: crate::domain::global_search_state::ChatScope,
    ) {
    }

    fn dispatch_search_messages(
        &self,
        _chat: Option<crate::domain::global_search_state::SearchedChat>,
        _query: String,
        _offset: String,
    ) {
    }

    fn dispatch_check_forwardable(&self, _message: crate::domain::message::MessageLocation) {}
    fn dispatch_forward_message(&self, _chat: i64, _topic: Option<i32>, _forward: OutgoingForward) {
    }
    fn dispatch_pinned_message_count(&self, _chat: SearchedChat) {}
    fn dispatch_pinned_messages(&self, _chat: SearchedChat, _offset: String) {}

    fn dispatch_self_update(&self) {}
}

// ── dispatch_resolve_mention ──

mod resolve_mention {
    use std::sync::Arc;
    use std::time::Duration;

    use crate::domain::chat::ChatSummary;
    use crate::usecases::background::lookups::dispatch_resolve_mention;
    use crate::usecases::background::{BackgroundError, BackgroundTaskResult};
    use crate::usecases::resolve_mention::{MentionSource, MentionSourceError};

    struct StubMentionSource(Result<Option<ChatSummary>, MentionSourceError>);

    impl MentionSource for StubMentionSource {
        fn resolve_mention(
            &self,
            _username: &str,
        ) -> Result<Option<ChatSummary>, MentionSourceError> {
            self.0.clone()
        }
    }

    fn resolve(source: StubMentionSource) -> BackgroundTaskResult {
        let (tx, rx) = std::sync::mpsc::channel();
        dispatch_resolve_mention(&Arc::new(source), &tx, "alice".to_owned());
        rx.recv_timeout(Duration::from_secs(5))
            .expect("mention result should arrive")
    }

    #[test]
    fn unknown_username_is_reported_as_no_chat() {
        assert_eq!(
            resolve(StubMentionSource(Ok(None))),
            BackgroundTaskResult::MentionResolved {
                username: "alice".to_owned(),
                result: Ok(None),
            }
        );
    }

    #[test]
    fn source_failure_is_reported_with_the_username() {
        assert_eq!(
            resolve(StubMentionSource(Err(MentionSourceError::Unavailable))),
            BackgroundTaskResult::MentionResolved {
                username: "alice".to_owned(),
                result: Err(BackgroundError::new("MENTION_UNAVAILABLE")),
            }
        );
    }
}

// ── dispatch_locate_message ──

mod locate_message {
    use std::sync::Arc;
    use std::time::Duration;

    use crate::domain::global_search_state::FoundMessage;
    use crate::domain::message::MessageLocation;
    use crate::usecases::background::lookups::dispatch_locate_message;
    use crate::usecases::background::{BackgroundError, BackgroundTaskResult, MESSAGE_NOT_FOUND};
    use crate::usecases::locate_message::{LocateMessageError, MessageLocator};

    const LOCATION: MessageLocation = MessageLocation {
        chat_id: 9,
        message_id: 5,
    };

    struct FailingLocator(LocateMessageError);

    impl MessageLocator for FailingLocator {
        fn locate_message(
            &self,
            _location: MessageLocation,
        ) -> Result<FoundMessage, LocateMessageError> {
            Err(self.0)
        }
    }

    fn locate(error: LocateMessageError) -> BackgroundTaskResult {
        let (tx, rx) = std::sync::mpsc::channel();
        dispatch_locate_message(&Arc::new(FailingLocator(error)), &tx, LOCATION);
        rx.recv_timeout(Duration::from_secs(5))
            .expect("lookup result should arrive")
    }

    #[test]
    fn a_missing_message_is_told_from_an_unavailable_one() {
        assert_eq!(
            locate(LocateMessageError::NotFound),
            BackgroundTaskResult::MessageLocated {
                location: LOCATION,
                result: Err(BackgroundError::new(MESSAGE_NOT_FOUND)),
            }
        );
        assert_eq!(
            locate(LocateMessageError::Unavailable),
            BackgroundTaskResult::MessageLocated {
                location: LOCATION,
                result: Err(BackgroundError::new("MESSAGE_UNAVAILABLE")),
            }
        );
    }
}

// ── dispatch_chat_info ──

mod chat_info {
    use std::sync::Arc;
    use std::time::Duration;

    use crate::domain::chat_folder::ChatFolders;
    use crate::domain::chat_info_state::{ChatInfo, ChatInfoSubject};
    use crate::domain::chat_subtitle::ChatSubtitle;
    use crate::usecases::background::lookups::dispatch_chat_info;
    use crate::usecases::background::{BackgroundError, BackgroundTaskResult, CHAT_INFO_NOT_FOUND};
    use crate::usecases::chat_subtitle::{
        ChatInfoQuery, ChatSubtitleError, ChatSubtitleQuery, ChatSubtitleSource,
    };

    struct FailingSource(ChatSubtitleError);

    impl ChatSubtitleSource for FailingSource {
        fn resolve_chat_subtitle(
            &self,
            _query: &ChatSubtitleQuery,
        ) -> Result<ChatSubtitle, ChatSubtitleError> {
            Err(self.0.clone())
        }

        fn resolve_chat_info(&self, _query: &ChatInfoQuery) -> Result<ChatInfo, ChatSubtitleError> {
            Err(self.0.clone())
        }
    }

    fn subject() -> ChatInfoSubject {
        ChatInfoSubject::Mention("alice".to_owned())
    }

    fn failure_code(error: ChatSubtitleError) -> BackgroundTaskResult {
        let (tx, rx) = std::sync::mpsc::channel();
        let query = ChatInfoQuery {
            subject: subject(),
            folders: ChatFolders::default(),
        };
        dispatch_chat_info(&Arc::new(FailingSource(error)), &tx, query);
        rx.recv_timeout(Duration::from_secs(5))
            .expect("chat info result should arrive")
    }

    #[test]
    fn unoccupied_username_has_its_own_error_code() {
        assert_eq!(
            failure_code(ChatSubtitleError::NotFound),
            BackgroundTaskResult::ChatInfoLoaded {
                subject: subject(),
                result: Err(BackgroundError::new(CHAT_INFO_NOT_FOUND)),
            }
        );
    }

    #[test]
    fn source_failure_is_reported_with_the_subject() {
        assert_eq!(
            failure_code(ChatSubtitleError::Unavailable),
            BackgroundTaskResult::ChatInfoLoaded {
                subject: subject(),
                result: Err(BackgroundError::new("CHAT_INFO_UNAVAILABLE")),
            }
        );
    }
}

// ── dispatch_forum_unread_counts: the badge warm-up sweep ──

mod forum_unread_counts {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::time::Duration;

    use crate::domain::forum_topic::ForumTopicSummary;
    use crate::usecases::background::chat_list::dispatch_forum_unread_counts;
    use crate::usecases::background::BackgroundTaskResult;
    use crate::usecases::list_forum_topics::{ForumTopicsSource, ListForumTopicsSourceError};

    struct StubForumTopicsSource {
        topics_by_chat: HashMap<i64, Vec<ForumTopicSummary>>,
    }

    impl ForumTopicsSource for StubForumTopicsSource {
        fn list_forum_topics(
            &self,
            chat_id: i64,
            _limit: usize,
        ) -> Result<Vec<ForumTopicSummary>, ListForumTopicsSourceError> {
            self.topics_by_chat
                .get(&chat_id)
                .cloned()
                .ok_or(ListForumTopicsSourceError::Unavailable)
        }
    }

    fn topic(chat_id: i64, topic_id: i32, unread_count: u32) -> ForumTopicSummary {
        ForumTopicSummary {
            chat_id,
            topic_id,
            name: format!("Topic {topic_id}"),
            is_general: false,
            is_closed: false,
            is_hidden: false,
            is_pinned: false,
            unread_count,
            last_message_preview: None,
            last_message_unix_ms: None,
            last_message_id: None,
            order: i64::from(topic_id),
        }
    }

    fn run_sweep(
        topics_by_chat: HashMap<i64, Vec<ForumTopicSummary>>,
        chat_ids: Vec<i64>,
    ) -> BackgroundTaskResult {
        let source = Arc::new(StubForumTopicsSource { topics_by_chat });
        let (tx, rx) = std::sync::mpsc::channel();

        dispatch_forum_unread_counts(&source, &tx, chat_ids);

        rx.recv_timeout(Duration::from_secs(5))
            .expect("sweep must always deliver a result")
    }

    #[test]
    fn counts_unread_topics_per_chat() {
        let topics_by_chat = HashMap::from([
            (1, vec![topic(1, 1, 3), topic(1, 2, 0), topic(1, 3, 1)]),
            (2, vec![topic(2, 1, 0)]),
        ]);

        let result = run_sweep(topics_by_chat, vec![1, 2]);

        match result {
            BackgroundTaskResult::ForumUnreadCountsLoaded { counts } => {
                assert_eq!(counts, vec![(1, 2), (2, 0)]);
            }
            other => panic!("expected ForumUnreadCountsLoaded, got: {other:?}"),
        }
    }

    #[test]
    fn failed_chat_is_skipped_but_result_still_sent() {
        let topics_by_chat = HashMap::from([(1, vec![topic(1, 1, 5)])]);

        // Chat 2 is unknown to the stub -> fetch fails; the sweep must still
        // deliver chat 1 and send the result so the in-flight guard clears.
        let result = run_sweep(topics_by_chat, vec![1, 2]);

        match result {
            BackgroundTaskResult::ForumUnreadCountsLoaded { counts } => {
                assert_eq!(counts, vec![(1, 1)]);
            }
            other => panic!("expected ForumUnreadCountsLoaded, got: {other:?}"),
        }
    }

    #[test]
    fn empty_input_sends_empty_result() {
        let result = run_sweep(HashMap::new(), vec![]);

        match result {
            BackgroundTaskResult::ForumUnreadCountsLoaded { counts } => {
                assert!(counts.is_empty());
            }
            other => panic!("expected ForumUnreadCountsLoaded, got: {other:?}"),
        }
    }
}

// ── dispatch_send_message / dispatch_send_voice: rollback payload ──

mod send_rollback {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use crate::domain::attachment::{AttachmentKind, MediaMetadata, OutgoingAttachment};
    use crate::domain::message::Message;
    use crate::domain::message_input_state::{OutgoingMessage, ReplyContext};
    use crate::usecases::background::messaging::{
        dispatch_send_attachment, dispatch_send_message, dispatch_send_voice,
    };
    use crate::usecases::background::{
        BackgroundError, BackgroundTaskResult, ATTACHMENT_TOO_LARGE,
    };
    use crate::usecases::load_messages::{MessagesSource, MessagesSourceError};
    use crate::usecases::media_probe::ProbeToolMissing;
    use crate::usecases::send_attachment::{AttachmentSender, SendAttachmentError};
    use crate::usecases::send_message::{MessageSender, SendMessageSourceError};
    use crate::usecases::send_voice::VoiceNoteSender;

    #[derive(Default)]
    struct FailingSender {
        reply_to_message_id: Mutex<Option<i64>>,
    }

    impl MessageSender for FailingSender {
        fn send_message(
            &self,
            _chat_id: i64,
            _topic_id: Option<i32>,
            _text: &str,
            reply_to_message_id: Option<i64>,
        ) -> Result<(), SendMessageSourceError> {
            *self.reply_to_message_id.lock().unwrap() = reply_to_message_id;
            Err(SendMessageSourceError::Unavailable)
        }
    }

    impl VoiceNoteSender for FailingSender {
        fn send_voice_note(
            &self,
            _chat_id: i64,
            _topic_id: Option<i32>,
            _file_path: &str,
            _duration: i32,
            _waveform: &str,
        ) -> Result<(), SendMessageSourceError> {
            Err(SendMessageSourceError::Unavailable)
        }
    }

    struct NoMessages;

    impl MessagesSource for NoMessages {
        fn list_messages(
            &self,
            _chat_id: i64,
            _topic_id: Option<i32>,
            _limit: usize,
            _part: crate::usecases::load_messages::HistoryPart,
        ) -> Result<Vec<Message>, MessagesSourceError> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn failed_send_passes_reply_id_and_echoes_rollback_payload() {
        let sender = Arc::new(FailingSender::default());
        let (tx, rx) = std::sync::mpsc::channel();
        let message = OutgoingMessage {
            pending_id: -5,
            text: "Yo".to_owned(),
            reply_to: Some(ReplyContext {
                message_id: 7,
                sender_name: "Bob".to_owned(),
                text: "Hello".to_owned(),
            }),
        };

        dispatch_send_message(
            &sender,
            &Arc::new(NoMessages),
            &tx,
            1,
            Some(3),
            message.clone(),
        );

        let result = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("send must always deliver a result");
        assert_eq!(*sender.reply_to_message_id.lock().unwrap(), Some(7));
        assert_eq!(
            result,
            BackgroundTaskResult::MessageSent {
                chat_id: 1,
                topic_id: Some(3),
                message,
                result: Err(BackgroundError::new("SEND_UNAVAILABLE")),
            }
        );
    }

    #[test]
    fn failed_voice_send_echoes_pending_id() {
        let (tx, rx) = std::sync::mpsc::channel();

        dispatch_send_voice(
            &Arc::new(FailingSender::default()),
            &Arc::new(NoMessages),
            &tx,
            1,
            None,
            "/nonexistent/rtg_test_voice.oga".to_owned(),
            -9,
        );

        let result = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("voice send must report its failure");
        assert_eq!(
            result,
            BackgroundTaskResult::VoiceSendFailed {
                chat_id: 1,
                pending_id: -9,
            }
        );
    }

    struct RejectingAttachments(SendAttachmentError);

    impl AttachmentSender for RejectingAttachments {
        fn send_attachment(
            &self,
            _chat_id: i64,
            _topic_id: Option<i32>,
            _attachment: &OutgoingAttachment,
            _metadata: &MediaMetadata,
        ) -> Result<(), SendAttachmentError> {
            Err(self.0.clone())
        }
    }

    fn never_probed(_path: &str) -> Result<MediaMetadata, ProbeToolMissing> {
        panic!("a file without metadata must not be probed")
    }

    fn failed_attachment_send(error: SendAttachmentError) -> BackgroundTaskResult {
        let (tx, rx) = std::sync::mpsc::channel();

        dispatch_send_attachment(
            &Arc::new(RejectingAttachments(error)),
            &Arc::new(NoMessages),
            &tx,
            1,
            Some(3),
            attachment(),
            never_probed,
        );

        rx.recv_timeout(Duration::from_secs(5))
            .expect("send must always deliver a result")
    }

    fn attachment() -> OutgoingAttachment {
        OutgoingAttachment {
            pending_id: -4,
            path: "/d/report.pdf".to_owned(),
            size_bytes: 10,
            kind: AttachmentKind::Document,
            caption: "Look".to_owned(),
            reply_to: None,
        }
    }

    #[test]
    fn failed_attachment_send_echoes_rollback_payload() {
        assert_eq!(
            failed_attachment_send(SendAttachmentError::Source(
                SendMessageSourceError::Unavailable
            )),
            BackgroundTaskResult::AttachmentSent {
                chat_id: 1,
                topic_id: Some(3),
                attachment: attachment(),
                probe_tool_missing: false,
                result: Err(BackgroundError::new("SEND_ATTACHMENT_FAILED")),
            }
        );
    }

    /// Accepts every attachment and remembers the metadata it came with.
    #[derive(Default)]
    struct RecordingAttachments(Mutex<Option<MediaMetadata>>);

    impl AttachmentSender for RecordingAttachments {
        fn send_attachment(
            &self,
            _chat_id: i64,
            _topic_id: Option<i32>,
            _attachment: &OutgoingAttachment,
            metadata: &MediaMetadata,
        ) -> Result<(), SendAttachmentError> {
            *self.0.lock().unwrap() = Some(metadata.clone());
            Ok(())
        }
    }

    /// Sends a video through `probe`; returns the metadata the sender got
    /// and whether the result says the probe tool is missing.
    fn send_video(
        probe: fn(&str) -> Result<MediaMetadata, ProbeToolMissing>,
    ) -> (MediaMetadata, bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        let sender = Arc::new(RecordingAttachments::default());

        dispatch_send_attachment(
            &sender,
            &Arc::new(NoMessages),
            &tx,
            1,
            None,
            OutgoingAttachment {
                path: "/d/clip.mp4".to_owned(),
                kind: AttachmentKind::Video,
                ..attachment()
            },
            probe,
        );

        let BackgroundTaskResult::AttachmentSent {
            probe_tool_missing,
            result: Ok(()),
            ..
        } = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("send must always deliver a result")
        else {
            panic!("the video must have been sent");
        };
        let metadata = sender.0.lock().unwrap().clone().unwrap();
        (metadata, probe_tool_missing)
    }

    #[test]
    fn video_is_sent_with_the_metadata_probed_from_its_file() {
        fn probe(path: &str) -> Result<MediaMetadata, ProbeToolMissing> {
            assert_eq!(path, "/d/clip.mp4");
            Ok(MediaMetadata {
                duration_secs: 12,
                width: 1920,
                height: 1080,
                ..MediaMetadata::default()
            })
        }

        let (metadata, probe_tool_missing) = send_video(probe);

        assert_eq!(
            (metadata.duration_secs, metadata.width, metadata.height),
            (12, 1920, 1080)
        );
        assert!(!probe_tool_missing);
    }

    #[test]
    fn video_the_probe_cannot_read_is_sent_without_a_word() {
        let (metadata, probe_tool_missing) = send_video(|_| Ok(MediaMetadata::default()));

        assert_eq!(metadata, MediaMetadata::default());
        assert!(!probe_tool_missing);
    }

    #[test]
    fn video_is_still_sent_when_the_probe_tool_is_missing() {
        let (metadata, probe_tool_missing) = send_video(|_| Err(ProbeToolMissing));

        assert_eq!(metadata, MediaMetadata::default());
        assert!(probe_tool_missing);
    }

    #[test]
    fn attachment_over_the_upload_limit_has_its_own_error_code() {
        assert_eq!(
            failed_attachment_send(SendAttachmentError::TooLarge),
            BackgroundTaskResult::AttachmentSent {
                chat_id: 1,
                topic_id: Some(3),
                attachment: attachment(),
                probe_tool_missing: false,
                result: Err(BackgroundError::new(ATTACHMENT_TOO_LARGE)),
            }
        );
    }
}

// ── dispatch_add_chat_to_list: only a failure is reported ──

mod add_chat_to_list {
    use std::sync::{mpsc::Receiver, Arc, Mutex};
    use std::time::Duration;

    use crate::domain::chat_folder::ChatListKind;
    use crate::usecases::background::lifecycle::dispatch_add_chat_to_list;
    use crate::usecases::background::BackgroundTaskResult;
    use crate::usecases::chat_lifecycle::{ChatLifecycleError, ChatListMover};

    struct StubMover {
        result: Result<(), ChatLifecycleError>,
        calls: Mutex<Vec<(i64, ChatListKind)>>,
    }

    impl ChatListMover for StubMover {
        fn add_chat_to_list(
            &self,
            chat_id: i64,
            list: ChatListKind,
        ) -> Result<(), ChatLifecycleError> {
            self.calls.lock().unwrap().push((chat_id, list));
            self.result.clone()
        }
    }

    fn run(
        result: Result<(), ChatLifecycleError>,
    ) -> (Arc<StubMover>, Receiver<BackgroundTaskResult>) {
        let mover = Arc::new(StubMover {
            result,
            calls: Mutex::new(Vec::new()),
        });
        let (tx, rx) = std::sync::mpsc::channel();

        dispatch_add_chat_to_list(&mover, &tx, 7, ChatListKind::Archive);

        (mover, rx)
    }

    #[test]
    fn failure_is_reported_with_chat_and_target_list() {
        let (mover, rx) = run(Err(ChatLifecycleError::Unavailable));

        let result = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("a failure must be reported");

        assert_eq!(
            result,
            BackgroundTaskResult::AddChatToListFailed {
                chat_id: 7,
                list: ChatListKind::Archive,
            }
        );
        assert_eq!(
            *mover.calls.lock().unwrap(),
            vec![(7, ChatListKind::Archive)]
        );
    }

    #[test]
    fn success_sends_no_result() {
        let (mover, rx) = run(Ok(()));

        // The sender is dropped when the thread finishes, so `recv` returns
        // `Err` instead of hanging once nothing was sent.
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_err());
        assert_eq!(
            *mover.calls.lock().unwrap(),
            vec![(7, ChatListKind::Archive)]
        );
    }
}

// ── dispatch_search_chats / dispatch_search_messages ──

mod global_search {
    use std::sync::Arc;
    use std::time::Duration;

    use crate::domain::chat::ChatType;
    use crate::domain::global_search_state::{
        ChatScope, FoundChat, FoundMessage, FoundMessagesPage, SearchedChat,
    };
    use crate::usecases::background::search::{dispatch_search_chats, dispatch_search_messages};
    use crate::usecases::background::{BackgroundError, BackgroundTaskResult};
    use crate::usecases::global_search::{GlobalSearchError, GlobalSearchSource};

    /// Answers every request the same way.
    struct StubSearchSource {
        fails: bool,
    }

    impl StubSearchSource {
        fn new(fails: bool) -> Arc<Self> {
            Arc::new(Self { fails })
        }
    }

    fn rust_chat() -> FoundChat {
        FoundChat {
            chat_id: 7,
            title: "Rust".to_owned(),
            username: None,
            chat_type: ChatType::Group,
            is_forum: false,
        }
    }

    fn last_page() -> FoundMessagesPage {
        FoundMessagesPage {
            messages: Vec::new(),
            next_offset: None,
        }
    }

    impl GlobalSearchSource for StubSearchSource {
        fn search_chats(
            &self,
            _query: &str,
            _scope: ChatScope,
        ) -> Result<Vec<FoundChat>, GlobalSearchError> {
            if self.fails {
                return Err(GlobalSearchError::Unavailable);
            }
            Ok(vec![rust_chat()])
        }

        fn search_messages(
            &self,
            _query: &str,
            _offset: &str,
        ) -> Result<FoundMessagesPage, GlobalSearchError> {
            if self.fails {
                return Err(GlobalSearchError::Unavailable);
            }
            Ok(last_page())
        }

        fn search_chat_messages(
            &self,
            chat: SearchedChat,
            _query: &str,
            _offset: &str,
        ) -> Result<FoundMessagesPage, GlobalSearchError> {
            Ok(FoundMessagesPage {
                messages: vec![FoundMessage {
                    chat: FoundChat {
                        chat_id: chat.chat_id,
                        ..rust_chat()
                    },
                    message_id: 1,
                    topic_id: chat.topic_id,
                    sender_name: "Alice".to_owned(),
                    timestamp_ms: 0,
                    preview: "text".to_owned(),
                }],
                next_offset: None,
            })
        }
    }

    fn search_chats(source: &Arc<StubSearchSource>) -> BackgroundTaskResult {
        let (tx, rx) = std::sync::mpsc::channel();
        dispatch_search_chats(source, &tx, "rust".to_owned(), ChatScope::Public);
        rx.recv_timeout(Duration::from_secs(5))
            .expect("found chats should arrive")
    }

    fn search_messages(source: &Arc<StubSearchSource>) -> BackgroundTaskResult {
        let (tx, rx) = std::sync::mpsc::channel();
        dispatch_search_messages(source, &tx, None, "rust".to_owned(), "p2".to_owned());
        rx.recv_timeout(Duration::from_secs(5))
            .expect("message search result should arrive")
    }

    fn unavailable() -> BackgroundError {
        BackgroundError::new("GLOBAL_SEARCH_UNAVAILABLE")
    }

    #[test]
    fn found_chats_are_reported_with_the_query_and_the_scope() {
        assert_eq!(
            search_chats(&StubSearchSource::new(false)),
            BackgroundTaskResult::ChatsFound {
                query: "rust".to_owned(),
                scope: ChatScope::Public,
                result: Ok(vec![rust_chat()]),
            }
        );
    }

    #[test]
    fn a_failed_chat_search_is_reported_with_the_query_and_the_scope() {
        assert_eq!(
            search_chats(&StubSearchSource::new(true)),
            BackgroundTaskResult::ChatsFound {
                query: "rust".to_owned(),
                scope: ChatScope::Public,
                result: Err(unavailable()),
            }
        );
    }

    #[test]
    fn found_messages_are_reported_with_the_query_and_the_offset() {
        assert_eq!(
            search_messages(&StubSearchSource::new(false)),
            BackgroundTaskResult::MessagesFound {
                chat: None,
                query: "rust".to_owned(),
                offset: "p2".to_owned(),
                result: Ok(last_page()),
            }
        );
    }

    #[test]
    fn a_failed_message_search_is_reported_with_the_query_and_the_offset() {
        assert_eq!(
            search_messages(&StubSearchSource::new(true)),
            BackgroundTaskResult::MessagesFound {
                chat: None,
                query: "rust".to_owned(),
                offset: "p2".to_owned(),
                result: Err(unavailable()),
            }
        );
    }

    #[test]
    fn an_in_chat_search_asks_for_the_messages_of_its_chat_and_reports_it() {
        let topic = SearchedChat {
            chat_id: 42,
            topic_id: Some(3),
        };
        let (tx, rx) = std::sync::mpsc::channel();

        dispatch_search_messages(
            &StubSearchSource::new(false),
            &tx,
            Some(topic),
            "rust".to_owned(),
            String::new(),
        );

        let BackgroundTaskResult::MessagesFound {
            chat,
            result: Ok(page),
            ..
        } = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("message search result should arrive")
        else {
            panic!("expected found messages");
        };
        assert_eq!(chat, Some(topic));
        assert_eq!(page.messages[0].chat.chat_id, 42);
        assert_eq!(page.messages[0].topic_id, Some(3));
    }
}
