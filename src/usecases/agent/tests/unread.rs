use std::collections::HashMap;

use crate::{
    domain::{chat::ChatType, chat_folder::ChatListKind},
    usecases::agent::{unread, ChatListChoice, UnreadQuery},
};

use super::stub::{
    chat, forum, json, message, topic, vasya, Call, StubTelegram, FORUM, NEWS, VASYA, VASYA_SENDER,
};

fn query() -> UnreadQuery {
    UnreadQuery {
        list: ChatListChoice::Main,
        chats: 20,
        per_chat: 10,
    }
}

fn news(unread_count: u32) -> crate::domain::chat::ChatSummary {
    chat(NEWS, "News", ChatType::Channel, unread_count)
}

#[test]
fn the_digest_gives_each_unread_chat_with_its_unread_messages_oldest_first() {
    let mut telegram =
        StubTelegram::with_chats(vec![chat(1, "Read", ChatType::Private, 0), vasya(2)]);
    telegram.messages = HashMap::from([(
        VASYA,
        vec![
            message(99, "read long ago"),
            message(100, "hi"),
            message(131, "still on for tomorrow?"),
        ],
    )]);

    assert_eq!(
        json(unread(&telegram, &query())),
        format!(
            concat!(
                r#"{{"chats":[{{"chat":{{"id":987654321,"title":"Vasya","type":"private","username":"vasya","unread_count":2}},"#,
                r#""messages":[{{"id":100,"date":"2026-12-22T08:01:40Z",{sender},"text":"hi"}},"#,
                r#"{{"id":131,"date":"2026-12-22T08:02:11Z",{sender},"text":"still on for tomorrow?"}}]}}]}}"#
            ),
            sender = VASYA_SENDER
        )
    );
    assert_eq!(
        telegram.calls(),
        vec![
            Call::ListChats(ChatListKind::Main, 500),
            Call::ListMessages(VASYA, 2)
        ]
    );
}

#[test]
fn a_chat_with_more_unread_than_asked_tells_how_many_are_left_and_how_to_read_them() {
    let mut telegram = StubTelegram::with_chats(vec![news(42)]);
    telegram.messages = HashMap::from([(NEWS, (1..=42).map(|id| message(id, "post")).collect())]);

    let answer = json(unread(
        &telegram,
        &UnreadQuery {
            per_chat: 2,
            ..query()
        },
    ));

    assert_eq!(
        answer,
        format!(
            concat!(
                r#"{{"chats":[{{"chat":{{"id":-1009876543210,"title":"News","type":"channel","unread_count":42}},"#,
                r#""messages":[{{"id":41,"date":"2026-12-22T08:00:41Z",{sender},"text":"post"}},"#,
                r#"{{"id":42,"date":"2026-12-22T08:00:42Z",{sender},"text":"post"}}],"#,
                r#""more_unread":40,"next":"rtg agent history -1009876543210 --before 41"}}]}}"#
            ),
            sender = VASYA_SENDER
        )
    );
}

#[test]
fn a_forum_comes_without_messages_with_its_unread_topics_counted() {
    let mut telegram = StubTelegram::with_chats(vec![forum(120)]);
    telegram.topics = HashMap::from([(
        FORUM,
        vec![
            topic(1, 0, Some(10)),
            topic(2, 5, Some(20)),
            topic(3, 1, Some(30)),
        ],
    )]);

    assert_eq!(
        json(unread(&telegram, &query())),
        concat!(
            r#"{"chats":[{"chat":{"id":-1001234567890,"title":"Rust RU","type":"group","unread_count":120,"#,
            r#""is_forum":true,"unread_topic_count":2},"next":"rtg agent history -1001234567890"}]}"#
        )
    );
    assert_eq!(
        telegram.calls(),
        vec![Call::ListChats(ChatListKind::Main, 500)]
    );
}

#[test]
fn a_forum_whose_topics_are_all_read_is_left_out_whatever_its_own_count_says() {
    let mut telegram = StubTelegram::with_chats(vec![forum(120)]);
    telegram.topics = HashMap::from([(FORUM, vec![topic(1, 0, Some(10))])]);

    assert_eq!(json(unread(&telegram, &query())), r#"{"chats":[]}"#);
}

#[test]
fn a_forum_whose_topics_telegram_does_not_list_comes_without_their_count() {
    let telegram = StubTelegram::with_chats(vec![forum(120)]);

    assert_eq!(
        json(unread(&telegram, &query())),
        concat!(
            r#"{"chats":[{"chat":{"id":-1001234567890,"title":"Rust RU","type":"group","unread_count":120,"#,
            r#""is_forum":true},"next":"rtg agent history -1001234567890"}]}"#
        )
    );
}

#[test]
fn unread_chats_beyond_the_asked_number_are_counted_not_read() {
    let chats = (1..=7)
        .map(|id| chat(id, "Chat", ChatType::Private, 1))
        .collect();
    let telegram = StubTelegram::with_chats(chats);

    let answer = json(unread(
        &telegram,
        &UnreadQuery {
            chats: 2,
            ..query()
        },
    ));

    assert!(answer.ends_with(r#"],"more_chats":5}"#), "{answer}");
    assert_eq!(
        telegram.calls(),
        vec![
            Call::ListChats(ChatListKind::Main, 500),
            Call::ListMessages(1, 1),
            Call::ListMessages(2, 1)
        ]
    );
}

#[test]
fn a_chat_list_with_nothing_unread_gives_an_empty_digest() {
    let telegram = StubTelegram::with_chats(vec![chat(1, "Read", ChatType::Private, 0)]);

    assert_eq!(json(unread(&telegram, &query())), r#"{"chats":[]}"#);
}

#[test]
fn the_digest_reads_the_chosen_chat_list_and_marks_nothing_as_read() {
    let mut telegram = StubTelegram::with_chats(vec![vasya(1)]);
    telegram.messages = HashMap::from([(VASYA, vec![message(1, "hi")])]);

    let answer = unread(
        &telegram,
        &UnreadQuery {
            list: ChatListChoice::Archive,
            ..query()
        },
    );

    assert!(answer.is_ok());
    assert_eq!(
        telegram.calls(),
        vec![
            Call::ListChats(ChatListKind::Archive, 500),
            Call::ListMessages(VASYA, 1)
        ]
    );
}

#[test]
fn an_answer_the_user_sent_from_elsewhere_is_not_shown_as_unread() {
    let mut telegram = StubTelegram::with_chats(vec![vasya(2)]);
    telegram.messages = HashMap::from([(
        VASYA,
        vec![
            message(130, "or 8?"),
            crate::domain::message::Message {
                is_outgoing: true,
                ..message(131, "sent from the phone")
            },
        ],
    )]);

    let answer =
        serde_json::to_value(unread(&telegram, &query()).expect("an answer")).expect("JSON");

    let entry = &answer["chats"][0];
    assert_eq!(entry["messages"].as_array().map(Vec::len), Some(1));
    assert_eq!(entry["messages"][0]["id"], 130);
    assert_eq!(entry["more_unread"], 1);
    assert_eq!(entry["next"], "rtg agent history 987654321 --before 130");
}
