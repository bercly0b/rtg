use std::collections::HashMap;

use crate::{
    domain::{chat::ChatSummary, message::Message},
    usecases::agent::{
        error::AgentErrorCode, mark_read, send, AgentError, ChatAddress, Delivery, DeliveryError,
        SendQuery,
    },
};

use super::stub::{
    forum, json, message, topic, vasya, Call, StubTelegram, FORUM, VASYA, VASYA_SENDER,
};

/// Vasya's chat with `unread_count` unread messages, the newest of them 131.
fn vasya_chat(unread_count: u32) -> ChatSummary {
    ChatSummary {
        last_message_id: Some(131),
        ..vasya(unread_count)
    }
}

fn to_vasya(text: &str, reply_to: Option<i64>) -> SendQuery {
    SendQuery::new(ChatAddress::Id(VASYA), text.to_owned(), reply_to).expect("a text to send")
}

fn delivered(chat_id: i64, topic_id: Option<i32>, text: &str, reply_to: Option<i64>) -> Call {
    Call::Deliver {
        chat_id,
        topic_id,
        text: text.to_owned(),
        reply_to,
    }
}

fn marked_read(chat_id: i64, topic_id: Option<i32>, newest: i64) -> Vec<Call> {
    vec![
        Call::Open(chat_id),
        Call::MarkRead(chat_id, topic_id, vec![newest]),
        Call::Close(chat_id),
    ]
}

#[test]
fn a_confirmed_message_answers_with_its_id_and_marks_the_chat_as_read() {
    let telegram = StubTelegram::with_chats(vec![vasya_chat(0)]);

    assert_eq!(
        json(send(&telegram, &to_vasya("let's do 8", None))),
        r#"{"message":{"id":700,"date":"2026-12-22T08:00:00Z","status":"sent"},"marked_read":true}"#
    );
    assert_eq!(
        telegram.calls(),
        [
            vec![delivered(VASYA, None, "let's do 8", None)],
            marked_read(VASYA, None, 131)
        ]
        .concat()
    );
}

#[test]
fn a_message_telegram_has_not_confirmed_in_time_is_pending_and_has_no_id() {
    let mut telegram = StubTelegram::with_chats(vec![vasya_chat(0)]);
    telegram.delivery = Ok(Delivery::Unconfirmed {
        timestamp_ms: 1_797_926_405_000,
    });

    assert_eq!(
        json(send(&telegram, &to_vasya("hi", None))),
        r#"{"message":{"date":"2026-12-22T08:00:05Z","status":"pending"},"marked_read":true}"#
    );
}

#[test]
fn the_messages_unread_at_the_moment_of_sending_come_back_as_missed() {
    let mut telegram = StubTelegram::with_chats(vec![vasya_chat(2)]);
    telegram.messages = HashMap::from([(
        VASYA,
        vec![
            message(90, "read long ago"),
            message(130, "or 8?"),
            Message {
                is_outgoing: true,
                ..message(131, "sent from the phone")
            },
        ],
    )]);

    assert_eq!(
        json(send(&telegram, &to_vasya("8 works", None))),
        format!(
            concat!(
                r#"{{"message":{{"id":700,"date":"2026-12-22T08:00:00Z","status":"sent"}},"marked_read":true,"#,
                r#""missed":{{"count":2,"messages":[{{"id":130,"date":"2026-12-22T08:02:10Z",{sender},"text":"or 8?"}}]}}}}"#
            ),
            sender = VASYA_SENDER
        )
    );
    assert_eq!(
        telegram.calls(),
        [
            vec![
                Call::ListMessages(VASYA, 2),
                delivered(VASYA, None, "8 works", None)
            ],
            marked_read(VASYA, None, 131)
        ]
        .concat()
    );
}

#[test]
fn no_more_than_twenty_missed_messages_come_back_with_their_full_number() {
    let mut telegram = StubTelegram::with_chats(vec![vasya_chat(42)]);
    telegram.messages = HashMap::from([(VASYA, (1..=42).map(|id| message(id, "hi")).collect())]);

    let answer = serde_json::to_value(send(&telegram, &to_vasya("hi", None)).expect("an answer"))
        .expect("JSON");

    assert_eq!(answer["missed"]["count"], 42);
    assert_eq!(
        answer["missed"]["messages"].as_array().map(Vec::len),
        Some(20)
    );
    assert_eq!(answer["missed"]["messages"][0]["id"], 23);
}

#[test]
fn a_reply_names_the_message_it_answers() {
    let mut telegram = StubTelegram::with_chats(vec![vasya_chat(0)]);
    telegram.messages = HashMap::from([(VASYA, vec![message(131, "still on for tomorrow?")])]);

    assert!(send(&telegram, &to_vasya("yes", Some(131))).is_ok());
    assert_eq!(
        telegram.calls()[0],
        delivered(VASYA, None, "yes", Some(131))
    );

    let error = send(&telegram, &to_vasya("yes", Some(5))).expect_err("no such message");
    assert_eq!(error, AgentError::message_not_found(5));
    assert_eq!(telegram.calls().len(), 4, "nothing more is sent or marked");
}

#[test]
fn a_reply_in_a_forum_goes_to_the_topic_of_the_message_and_marks_only_that_topic_as_read() {
    let mut telegram = StubTelegram::with_chats(vec![forum(120)]);
    telegram.messages = HashMap::from([(FORUM, vec![message(50, "did anyone try?")])]);
    telegram.message_topics = HashMap::from([(50, 7)]);
    telegram.topics = HashMap::from([(
        FORUM,
        vec![
            topic(7, 3, Some(50)),
            topic(8, 0, Some(40)),
            topic(9, 1, Some(60)),
        ],
    )]);
    let query = SendQuery::new(ChatAddress::Id(FORUM), "I did".to_owned(), Some(50)).expect("text");

    assert_eq!(
        json(send(&telegram, &query)),
        r#"{"message":{"id":700,"date":"2026-12-22T08:00:00Z","status":"sent"},"marked_read":true}"#
    );
    assert_eq!(
        telegram.calls(),
        vec![
            delivered(FORUM, Some(7), "I did", Some(50)),
            Call::Open(FORUM),
            Call::MarkRead(FORUM, Some(7), vec![50]),
            Call::Close(FORUM),
        ]
    );
}

#[test]
fn a_message_to_a_forum_without_a_reply_marks_only_its_general_topic_as_read() {
    let mut telegram = StubTelegram::with_chats(vec![forum(120)]);
    let general = crate::domain::forum_topic::ForumTopicSummary {
        is_general: true,
        ..topic(1, 2, Some(40))
    };
    telegram.topics = HashMap::from([(FORUM, vec![topic(7, 3, Some(50)), general])]);
    let query = SendQuery::new(ChatAddress::Id(FORUM), "hello".to_owned(), None).expect("text");

    assert_eq!(
        json(send(&telegram, &query)),
        r#"{"message":{"id":700,"date":"2026-12-22T08:00:00Z","status":"sent"},"marked_read":true}"#
    );
    assert_eq!(
        telegram.calls(),
        vec![
            delivered(FORUM, None, "hello", None),
            Call::Open(FORUM),
            Call::MarkRead(FORUM, Some(1), vec![40]),
            Call::Close(FORUM),
        ]
    );
}

#[test]
fn a_text_telegram_would_not_take_is_refused_before_anything_starts() {
    let query = |text: String| SendQuery::new(ChatAddress::Me, text, None);

    assert!(query("я".repeat(4096)).is_ok());
    assert_eq!(
        query("я".repeat(4097)),
        Err(AgentError::message_too_long(4097))
    );
    assert_eq!(
        query(" \n".to_owned()).expect_err("empty").code,
        AgentErrorCode::Usage
    );
}

#[test]
fn a_message_telegram_refuses_fails_with_the_reason_and_marks_nothing_as_read() {
    let mut telegram = StubTelegram::with_chats(vec![vasya_chat(0)]);

    telegram.delivery = Err(DeliveryError::Refused("CHAT_WRITE_FORBIDDEN".to_owned()));
    assert_eq!(
        send(&telegram, &to_vasya("hi", None)).expect_err("refused"),
        AgentError::internal("Telegram refused the message: CHAT_WRITE_FORBIDDEN")
    );

    telegram.delivery = Err(DeliveryError::RateLimited {
        retry_after_seconds: 35,
    });
    assert_eq!(
        send(&telegram, &to_vasya("hi", None)).expect_err("limited"),
        AgentError::rate_limited(35)
    );

    telegram.delivery = Err(DeliveryError::Unavailable);
    assert_eq!(
        send(&telegram, &to_vasya("hi", None))
            .expect_err("not taken")
            .code,
        AgentErrorCode::Internal
    );

    assert_eq!(
        telegram.calls(),
        vec![delivered(VASYA, None, "hi", None); 3]
    );
}

#[test]
fn a_sent_message_whose_chat_was_not_marked_as_read_says_so_by_leaving_the_mark_out() {
    let mut telegram = StubTelegram::with_chats(vec![vasya_chat(0)]);
    telegram.marking_fails = true;

    assert_eq!(
        json(send(&telegram, &to_vasya("hi", None))),
        r#"{"message":{"id":700,"date":"2026-12-22T08:00:00Z","status":"sent"}}"#
    );
}

#[test]
fn sending_to_an_unknown_chat_is_chat_not_found() {
    let telegram = StubTelegram::with_chats(Vec::new());

    assert_eq!(
        send(&telegram, &to_vasya("hi", None)).expect_err("no chat"),
        AgentError::chat_not_found(&ChatAddress::Id(VASYA))
    );
    assert_eq!(telegram.calls(), Vec::new());
}

#[test]
fn mark_read_marks_the_chat_up_to_its_newest_message_and_tells_how_many_were_unread() {
    let telegram = StubTelegram::with_chats(vec![vasya_chat(2)]);

    assert_eq!(
        json(mark_read(
            &telegram,
            &ChatAddress::Username("vasya".to_owned())
        )),
        r#"{"chat":{"id":987654321,"title":"Vasya","type":"private"},"marked_read":true,"was_unread":2}"#
    );
    assert_eq!(telegram.calls(), marked_read(VASYA, None, 131));
}

#[test]
fn mark_read_marks_every_unread_topic_of_a_forum_and_counts_their_messages() {
    let mut telegram = StubTelegram::with_chats(vec![forum(120)]);
    telegram.topics = HashMap::from([(
        FORUM,
        vec![
            topic(7, 3, Some(50)),
            topic(8, 0, Some(40)),
            topic(9, 1, Some(60)),
        ],
    )]);

    assert_eq!(
        json(mark_read(&telegram, &ChatAddress::Id(FORUM))),
        r#"{"chat":{"id":-1001234567890,"title":"Rust RU","type":"group"},"marked_read":true,"was_unread":4}"#
    );
    assert_eq!(
        telegram.calls(),
        vec![
            Call::Open(FORUM),
            Call::MarkRead(FORUM, Some(7), vec![50]),
            Call::MarkRead(FORUM, Some(9), vec![60]),
            Call::Close(FORUM),
        ]
    );
}

#[test]
fn mark_read_of_a_chat_without_messages_has_nothing_to_mark() {
    let telegram = StubTelegram::with_chats(vec![vasya(0)]);

    assert_eq!(
        json(mark_read(&telegram, &ChatAddress::Id(VASYA))),
        r#"{"chat":{"id":987654321,"title":"Vasya","type":"private"},"marked_read":true,"was_unread":0}"#
    );
    assert_eq!(telegram.calls(), Vec::new());
}

#[test]
fn mark_read_fails_when_telegram_does_not_mark_or_does_not_know_the_chat() {
    let mut telegram = StubTelegram::with_chats(vec![vasya_chat(2)]);
    telegram.marking_fails = true;

    let error = mark_read(&telegram, &ChatAddress::Id(VASYA)).expect_err("not marked");
    assert_eq!(error.code, AgentErrorCode::Internal);
    assert_eq!(telegram.calls().last(), Some(&Call::Close(VASYA)));

    let error = mark_read(&telegram, &ChatAddress::Id(5)).expect_err("no chat");
    assert_eq!(error, AgentError::chat_not_found(&ChatAddress::Id(5)));

    let forum_without_topics = StubTelegram::with_chats(vec![forum(120)]);
    let error = mark_read(&forum_without_topics, &ChatAddress::Id(FORUM)).expect_err("no topics");
    assert_eq!(error.code, AgentErrorCode::Internal);
}
