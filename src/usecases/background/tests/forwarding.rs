use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use crate::domain::message::{Message, MessageLocation, MessageMedia, MessageStatus};
use crate::domain::message_input_state::{ForwardContext, OutgoingForward, OutgoingMessage};
use crate::usecases::background::forwarding::{
    dispatch_check_forwardable, dispatch_forward_message,
};
use crate::usecases::background::{BackgroundError, BackgroundTaskResult};
use crate::usecases::forward_message::{ForwardMessageError, MessageForwarder};
use crate::usecases::load_messages::{HistoryPart, MessagesSource, MessagesSourceError};
use crate::usecases::send_message::{MessageSender, SendMessageSourceError};

const SOURCE: MessageLocation = MessageLocation {
    chat_id: 5,
    message_id: 42,
};

/// Records what it was asked to send, in order, and answers as configured.
#[derive(Default)]
struct StubForwarder {
    comment_fails: bool,
    forward_error: Option<ForwardMessageError>,
    check: Option<Result<bool, SendMessageSourceError>>,
    sent: Mutex<Vec<String>>,
}

impl MessageSender for StubForwarder {
    fn send_message(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: &str,
        _reply_to_message_id: Option<i64>,
    ) -> Result<(), SendMessageSourceError> {
        if self.comment_fails {
            return Err(SendMessageSourceError::Unavailable);
        }
        let record = format!("text {text:?} to {chat_id}/{topic_id:?}");
        self.sent.lock().unwrap().push(record);
        Ok(())
    }
}

impl MessageForwarder for StubForwarder {
    fn can_be_forwarded(&self, message: MessageLocation) -> Result<bool, SendMessageSourceError> {
        assert_eq!(message, SOURCE);
        self.check.clone().expect("the check should be configured")
    }

    fn forward_message(
        &self,
        message: MessageLocation,
        chat_id: i64,
        topic_id: Option<i32>,
    ) -> Result<(), ForwardMessageError> {
        if let Some(error) = &self.forward_error {
            return Err(error.clone());
        }
        let record = format!(
            "forward {}/{} to {chat_id}/{topic_id:?}",
            message.chat_id, message.message_id
        );
        self.sent.lock().unwrap().push(record);
        Ok(())
    }
}

struct NoMessages;

impl MessagesSource for NoMessages {
    fn list_messages(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _limit: usize,
        _part: HistoryPart,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        Ok(Vec::new())
    }
}

fn outgoing_forward(comment: Option<&str>) -> OutgoingForward {
    OutgoingForward {
        pending_id: -2,
        forward: ForwardContext {
            chat_id: SOURCE.chat_id,
            message: Message {
                buttons: Vec::new(),
                id: SOURCE.message_id,
                sender: None,
                sender_name: "Alice".to_owned(),
                text: "Original".to_owned(),
                timestamp_ms: 0,
                is_outgoing: false,
                media: MessageMedia::None,
                status: MessageStatus::Delivered,
                file_info: None,
                call_info: None,
                reply_to: None,
                forward_info: None,
                reaction_count: 0,
                links: Vec::new(),
                is_edited: false,
                is_service: false,
            },
        },
        comment: comment.map(|text| OutgoingMessage {
            pending_id: -1,
            text: text.to_owned(),
            reply_to: None,
        }),
    }
}

/// Forwards into topic 7 of chat 100 and returns everything the task reported.
fn forward(forwarder: &Arc<StubForwarder>, comment: Option<&str>) -> Vec<BackgroundTaskResult> {
    let (tx, rx) = mpsc::channel();
    dispatch_forward_message(
        forwarder,
        &Arc::new(NoMessages),
        &tx,
        100,
        Some(7),
        outgoing_forward(comment),
    );
    drop(tx);
    let mut results = Vec::new();
    while let Ok(result) = rx.recv_timeout(Duration::from_secs(5)) {
        results.push(result);
    }
    results
}

fn forwarded(
    comment: Option<&str>,
    comment_sent: bool,
    result: Result<(), BackgroundError>,
) -> BackgroundTaskResult {
    BackgroundTaskResult::MessageForwarded {
        chat_id: 100,
        topic_id: Some(7),
        forward: Box::new(outgoing_forward(comment)),
        comment_sent,
        result,
    }
}

fn refreshed() -> BackgroundTaskResult {
    BackgroundTaskResult::MessageSentRefreshCompleted {
        chat_id: 100,
        topic_id: Some(7),
        result: Ok(Vec::new()),
    }
}

fn check(answer: Result<bool, SendMessageSourceError>) -> BackgroundTaskResult {
    let forwarder = Arc::new(StubForwarder {
        check: Some(answer),
        ..StubForwarder::default()
    });
    let (tx, rx) = mpsc::channel();
    dispatch_check_forwardable(&forwarder, &tx, SOURCE);
    rx.recv_timeout(Duration::from_secs(5))
        .expect("the answer should arrive")
}

#[test]
fn the_check_reports_what_telegram_says_about_the_message() {
    assert_eq!(
        check(Ok(false)),
        BackgroundTaskResult::ForwardabilityChecked {
            message: SOURCE,
            result: Ok(false),
        }
    );
}

#[test]
fn a_failed_check_is_reported_with_a_code() {
    assert_eq!(
        check(Err(SendMessageSourceError::Unavailable)),
        BackgroundTaskResult::ForwardabilityChecked {
            message: SOURCE,
            result: Err(BackgroundError::new("MESSAGE_UNAVAILABLE")),
        }
    );
}

#[test]
fn a_forwarding_without_a_comment_only_forwards_and_then_refreshes() {
    let forwarder = Arc::new(StubForwarder::default());

    let results = forward(&forwarder, None);

    assert_eq!(
        *forwarder.sent.lock().unwrap(),
        vec!["forward 5/42 to 100/Some(7)"]
    );
    assert_eq!(results, vec![forwarded(None, false, Ok(())), refreshed()]);
}

#[test]
fn the_comment_goes_first_as_a_message_of_its_own() {
    let forwarder = Arc::new(StubForwarder::default());

    let results = forward(&forwarder, Some("Look"));

    assert_eq!(
        *forwarder.sent.lock().unwrap(),
        vec![
            "text \"Look\" to 100/Some(7)",
            "forward 5/42 to 100/Some(7)"
        ]
    );
    assert_eq!(
        results,
        vec![forwarded(Some("Look"), true, Ok(())), refreshed()]
    );
}

#[test]
fn a_failed_comment_stops_the_forwarding() {
    let forwarder = Arc::new(StubForwarder {
        comment_fails: true,
        ..StubForwarder::default()
    });

    let results = forward(&forwarder, Some("Look"));

    assert!(forwarder.sent.lock().unwrap().is_empty());
    assert_eq!(
        results,
        vec![forwarded(
            Some("Look"),
            false,
            Err(BackgroundError::new("SEND_UNAVAILABLE"))
        )]
    );
}

#[test]
fn a_failed_forwarding_after_its_comment_says_the_comment_was_sent() {
    let forwarder = Arc::new(StubForwarder {
        forward_error: Some(ForwardMessageError::Source(
            SendMessageSourceError::Unavailable,
        )),
        ..StubForwarder::default()
    });

    let results = forward(&forwarder, Some("Look"));

    assert_eq!(
        results,
        vec![
            forwarded(
                Some("Look"),
                true,
                Err(BackgroundError::new("FORWARD_MESSAGE_FAILED"))
            ),
            refreshed()
        ]
    );
}

#[test]
fn a_message_telegram_refuses_to_forward_is_reported_as_not_forwardable() {
    let forwarder = Arc::new(StubForwarder {
        forward_error: Some(ForwardMessageError::NotForwardable),
        ..StubForwarder::default()
    });

    let results = forward(&forwarder, None);

    assert_eq!(
        results,
        vec![forwarded(
            None,
            false,
            Err(BackgroundError::new("MESSAGE_NOT_FORWARDABLE"))
        )]
    );
}
