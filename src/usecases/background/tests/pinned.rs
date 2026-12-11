use std::sync::{mpsc, Arc};
use std::time::Duration;

use crate::domain::global_search_state::{FoundMessagesPage, SearchedChat};
use crate::usecases::background::pinned::{
    dispatch_pinned_message_count, dispatch_pinned_messages,
};
use crate::usecases::background::{BackgroundError, BackgroundTaskResult};
use crate::usecases::pinned_messages::{PinnedMessagesError, PinnedMessagesSource};

const TOPIC: SearchedChat = SearchedChat {
    chat_id: 100,
    topic_id: Some(7),
};

/// Answers every request the same way; a page names the offset it was asked
/// from as the next one.
struct StubSource {
    fails: bool,
}

impl PinnedMessagesSource for StubSource {
    fn pinned_message_count(&self, _chat: SearchedChat) -> Result<u32, PinnedMessagesError> {
        if self.fails {
            return Err(PinnedMessagesError::Unavailable);
        }
        Ok(3)
    }

    fn pinned_messages(
        &self,
        _chat: SearchedChat,
        offset: &str,
    ) -> Result<FoundMessagesPage, PinnedMessagesError> {
        if self.fails {
            return Err(PinnedMessagesError::Unavailable);
        }
        Ok(FoundMessagesPage {
            messages: Vec::new(),
            next_offset: Some(offset.to_owned()),
        })
    }
}

fn count(fails: bool) -> BackgroundTaskResult {
    let (tx, rx) = mpsc::channel();
    dispatch_pinned_message_count(&Arc::new(StubSource { fails }), &tx, TOPIC);
    rx.recv_timeout(Duration::from_secs(5))
        .expect("the count should arrive")
}

fn messages(fails: bool) -> BackgroundTaskResult {
    let (tx, rx) = mpsc::channel();
    dispatch_pinned_messages(&Arc::new(StubSource { fails }), &tx, TOPIC, "40".to_owned());
    rx.recv_timeout(Duration::from_secs(5))
        .expect("the page should arrive")
}

fn unavailable() -> BackgroundError {
    BackgroundError::new("PINNED_MESSAGES_UNAVAILABLE")
}

#[test]
fn the_count_is_reported_for_the_chat_it_was_asked_for() {
    assert_eq!(
        count(false),
        BackgroundTaskResult::PinnedMessageCountLoaded {
            chat: TOPIC,
            result: Ok(3),
        }
    );
}

#[test]
fn a_failed_count_is_reported_with_a_code() {
    assert_eq!(
        count(true),
        BackgroundTaskResult::PinnedMessageCountLoaded {
            chat: TOPIC,
            result: Err(unavailable()),
        }
    );
}

#[test]
fn a_page_is_asked_from_its_offset_and_reported_with_it() {
    assert_eq!(
        messages(false),
        BackgroundTaskResult::PinnedMessagesLoaded {
            chat: TOPIC,
            offset: "40".to_owned(),
            result: Ok(FoundMessagesPage {
                messages: Vec::new(),
                next_offset: Some("40".to_owned()),
            }),
        }
    );
}

#[test]
fn a_failed_page_is_reported_with_a_code() {
    assert_eq!(
        messages(true),
        BackgroundTaskResult::PinnedMessagesLoaded {
            chat: TOPIC,
            offset: "40".to_owned(),
            result: Err(unavailable()),
        }
    );
}
