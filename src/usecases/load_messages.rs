use crate::domain::message::Message;

const DEFAULT_MESSAGES_PAGE_SIZE: usize = 50;
const MAX_MESSAGES_PAGE_SIZE: usize = 200;

/// Which part of a history to load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryPart {
    /// The latest messages.
    Latest,
    /// A page of messages older than the given one.
    OlderThan(i64),
    /// A page of messages newer than the given one; empty when there are none.
    NewerThan(i64),
    /// The given message with its neighbours on both sides.
    Around(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadMessagesQuery {
    pub chat_id: i64,
    /// When `Some`, restricts the load to the history of a specific forum
    /// topic inside `chat_id` (TDLib `getForumTopicHistory`). `None` loads
    /// the regular chat history (TDLib `getChatHistory`).
    pub topic_id: Option<i32>,
    pub limit: usize,
    pub part: HistoryPart,
}

impl LoadMessagesQuery {
    pub fn new(chat_id: i64) -> Self {
        Self {
            chat_id,
            topic_id: None,
            limit: DEFAULT_MESSAGES_PAGE_SIZE,
            part: HistoryPart::Latest,
        }
    }

    /// Builds a query scoped to a forum topic inside `chat_id`.
    pub fn for_topic(chat_id: i64, topic_id: i32) -> Self {
        Self {
            chat_id,
            topic_id: Some(topic_id),
            limit: DEFAULT_MESSAGES_PAGE_SIZE,
            part: HistoryPart::Latest,
        }
    }

    /// Builds a query for one part of the history of a chat or, when
    /// `topic_id` is `Some`, of a forum topic.
    pub fn part(chat_id: i64, topic_id: Option<i32>, part: HistoryPart) -> Self {
        Self {
            chat_id,
            topic_id,
            limit: DEFAULT_MESSAGES_PAGE_SIZE,
            part,
        }
    }

    fn normalized_limit(&self) -> usize {
        match self.limit {
            0 => DEFAULT_MESSAGES_PAGE_SIZE,
            value if value > MAX_MESSAGES_PAGE_SIZE => MAX_MESSAGES_PAGE_SIZE,
            value => value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadMessagesOutput {
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessagesSourceError {
    Unauthorized,
    Unavailable,
    ChatNotFound,
}

pub trait MessagesSource {
    /// Lists one part of the history of a chat or, when `topic_id` is
    /// `Some`, of a specific forum topic inside that chat. Returns messages
    /// in chronological order (oldest first).
    fn list_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        limit: usize,
        part: HistoryPart,
    ) -> Result<Vec<Message>, MessagesSourceError>;
}

impl<T> MessagesSource for &T
where
    T: MessagesSource + ?Sized,
{
    fn list_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        limit: usize,
        part: HistoryPart,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        (*self).list_messages(chat_id, topic_id, limit, part)
    }
}

impl<T> MessagesSource for std::sync::Arc<T>
where
    T: MessagesSource + ?Sized,
{
    fn list_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        limit: usize,
        part: HistoryPart,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        (**self).list_messages(chat_id, topic_id, limit, part)
    }
}

/// Source of cached (local-only) messages.
///
/// Returns messages already present in TDLib's local database without
/// triggering any network requests. Used for instant chat display
/// before a full background refresh.
pub trait CachedMessagesSource: Send + Sync {
    fn list_cached_messages(
        &self,
        chat_id: i64,
        limit: usize,
    ) -> Result<Vec<Message>, MessagesSourceError>;
}

impl<T> CachedMessagesSource for &T
where
    T: CachedMessagesSource + ?Sized,
{
    fn list_cached_messages(
        &self,
        chat_id: i64,
        limit: usize,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        (*self).list_cached_messages(chat_id, limit)
    }
}

impl<T> CachedMessagesSource for std::sync::Arc<T>
where
    T: CachedMessagesSource + ?Sized,
{
    fn list_cached_messages(
        &self,
        chat_id: i64,
        limit: usize,
    ) -> Result<Vec<Message>, MessagesSourceError> {
        (**self).list_cached_messages(chat_id, limit)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadMessagesError {
    Unauthorized,
    TemporarilyUnavailable,
    ChatNotFound,
}

pub fn load_messages(
    source: &dyn MessagesSource,
    query: LoadMessagesQuery,
) -> Result<LoadMessagesOutput, LoadMessagesError> {
    let limit = query.normalized_limit();
    let messages = source
        .list_messages(query.chat_id, query.topic_id, limit, query.part)
        .map_err(map_source_error)?;

    Ok(LoadMessagesOutput { messages })
}

fn map_source_error(error: MessagesSourceError) -> LoadMessagesError {
    match error {
        MessagesSourceError::Unauthorized => LoadMessagesError::Unauthorized,
        MessagesSourceError::Unavailable => LoadMessagesError::TemporarilyUnavailable,
        MessagesSourceError::ChatNotFound => LoadMessagesError::ChatNotFound,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubSource {
        result: Result<Vec<Message>, MessagesSourceError>,
        captured_chat_id: std::sync::Mutex<Option<i64>>,
        captured_topic_id: std::sync::Mutex<Option<Option<i32>>>,
        captured_limit: std::sync::Mutex<Option<usize>>,
        captured_part: std::sync::Mutex<Option<HistoryPart>>,
    }

    impl StubSource {
        fn with_result(result: Result<Vec<Message>, MessagesSourceError>) -> Self {
            Self {
                result,
                captured_chat_id: std::sync::Mutex::new(None),
                captured_topic_id: std::sync::Mutex::new(None),
                captured_limit: std::sync::Mutex::new(None),
                captured_part: std::sync::Mutex::new(None),
            }
        }
    }

    impl MessagesSource for StubSource {
        fn list_messages(
            &self,
            chat_id: i64,
            topic_id: Option<i32>,
            limit: usize,
            part: HistoryPart,
        ) -> Result<Vec<Message>, MessagesSourceError> {
            *self.captured_chat_id.lock().expect("chat_id lock") = Some(chat_id);
            *self.captured_topic_id.lock().expect("topic_id lock") = Some(topic_id);
            *self.captured_limit.lock().expect("limit lock") = Some(limit);
            *self.captured_part.lock().expect("part lock") = Some(part);
            self.result.clone()
        }
    }

    fn sample_message() -> Message {
        Message {
            buttons: Vec::new(),
            id: 1,
            sender_name: "User".to_owned(),
            text: "Hello".to_owned(),
            timestamp_ms: 1000,
            is_outgoing: false,
            media: crate::domain::message::MessageMedia::None,
            status: crate::domain::message::MessageStatus::Delivered,
            file_info: None,
            call_info: None,
            reply_to: None,
            forward_info: None,
            reaction_count: 0,
            links: Vec::new(),
            is_edited: false,
            sender: None,
            is_service: false,
        }
    }

    #[test]
    fn uses_default_limit_when_query_limit_is_zero() {
        let source = StubSource::with_result(Ok(vec![]));

        let _ = load_messages(
            &source,
            LoadMessagesQuery {
                chat_id: 1,
                topic_id: None,
                limit: 0,
                part: HistoryPart::Latest,
            },
        )
        .expect("load should succeed");

        assert_eq!(*source.captured_limit.lock().expect("limit lock"), Some(50));
    }

    #[test]
    fn caps_limit_to_maximum_boundary() {
        let source = StubSource::with_result(Ok(vec![]));

        let _ = load_messages(
            &source,
            LoadMessagesQuery {
                chat_id: 1,
                topic_id: None,
                limit: 999,
                part: HistoryPart::Latest,
            },
        )
        .expect("load should succeed");

        assert_eq!(
            *source.captured_limit.lock().expect("limit lock"),
            Some(200)
        );
    }

    #[test]
    fn passes_chat_id_to_source() {
        let source = StubSource::with_result(Ok(vec![]));

        let _ = load_messages(&source, LoadMessagesQuery::new(42)).expect("load should succeed");

        assert_eq!(
            *source.captured_chat_id.lock().expect("chat_id lock"),
            Some(42)
        );
    }

    #[test]
    fn keeps_source_payload_without_mutation() {
        let messages = vec![sample_message()];
        let source = StubSource::with_result(Ok(messages.clone()));

        let output =
            load_messages(&source, LoadMessagesQuery::new(1)).expect("load should succeed");

        assert_eq!(output.messages, messages);
    }

    #[test]
    fn passes_history_part_to_source() {
        let source = StubSource::with_result(Ok(vec![]));

        let _ = load_messages(
            &source,
            LoadMessagesQuery::part(42, None, HistoryPart::Around(999)),
        )
        .expect("load should succeed");

        assert_eq!(
            *source.captured_part.lock().expect("lock"),
            Some(HistoryPart::Around(999))
        );
        assert_eq!(*source.captured_chat_id.lock().expect("lock"), Some(42));
    }

    #[test]
    fn default_query_carries_no_topic_id() {
        let source = StubSource::with_result(Ok(vec![]));

        let _ = load_messages(&source, LoadMessagesQuery::new(1)).expect("load should succeed");

        assert_eq!(*source.captured_topic_id.lock().expect("lock"), Some(None));
    }

    #[test]
    fn for_topic_query_passes_topic_id_through() {
        let source = StubSource::with_result(Ok(vec![]));

        let _ = load_messages(&source, LoadMessagesQuery::for_topic(42, 7))
            .expect("load should succeed");

        assert_eq!(
            *source.captured_topic_id.lock().expect("lock"),
            Some(Some(7))
        );
        assert_eq!(*source.captured_chat_id.lock().expect("lock"), Some(42));
    }

    #[test]
    fn part_query_in_topic_carries_both_topic_and_part() {
        let source = StubSource::with_result(Ok(vec![]));

        let _ = load_messages(
            &source,
            LoadMessagesQuery::part(42, Some(7), HistoryPart::OlderThan(999)),
        )
        .expect("load should succeed");

        assert_eq!(
            *source.captured_topic_id.lock().expect("lock"),
            Some(Some(7))
        );
        assert_eq!(
            *source.captured_part.lock().expect("lock"),
            Some(HistoryPart::OlderThan(999))
        );
    }

    #[test]
    fn maps_unauthorized_error() {
        let source = StubSource::with_result(Err(MessagesSourceError::Unauthorized));

        let err = load_messages(&source, LoadMessagesQuery::new(1)).expect_err("must fail");

        assert_eq!(err, LoadMessagesError::Unauthorized);
    }

    #[test]
    fn maps_chat_not_found_error() {
        let source = StubSource::with_result(Err(MessagesSourceError::ChatNotFound));

        let err = load_messages(&source, LoadMessagesQuery::new(1)).expect_err("must fail");

        assert_eq!(err, LoadMessagesError::ChatNotFound);
    }
}
