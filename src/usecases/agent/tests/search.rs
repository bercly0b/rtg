use crate::{
    domain::{
        chat::ChatType,
        message::{DownloadStatus, FileInfo, MessageMedia},
    },
    usecases::agent::{
        error::AgentErrorCode, search, AgentError, ChatAddress, MessageHit, MessageHits,
        SearchQuery,
    },
};

use super::stub::{
    chat, forum, found_chat, json, message, vasya, Call, StubTelegram, FORUM, VASYA, VASYA_SENDER,
};

fn query(text: &str) -> SearchQuery {
    SearchQuery {
        text: text.to_owned(),
        chat: None,
        limit: 20,
        cursor: None,
        full_text: false,
    }
}

fn hit(chat: &crate::domain::chat::ChatSummary, id: i64, text: &str) -> MessageHit {
    MessageHit {
        chat: found_chat(chat),
        topic_id: None,
        message: message(id, text),
    }
}

fn telegram_finding(hits: Vec<MessageHit>, next_cursor: Option<&str>) -> StubTelegram {
    let mut telegram = StubTelegram::with_chats(vec![vasya(0), forum(0)]);
    telegram.hits = Some(MessageHits {
        hits,
        next_cursor: next_cursor.map(str::to_owned),
    });
    telegram
}

const VASYA_CHAT: &str = r#""chat":{"id":987654321,"title":"Vasya","type":"private"}"#;

#[test]
fn search_in_every_chat_gives_each_message_with_its_chat_and_the_command_of_the_next_page() {
    let contract = MessageHit {
        message: crate::domain::message::Message {
            media: MessageMedia::Document,
            file_info: Some(FileInfo {
                file_id: 1,
                local_path: None,
                mime_type: "application/pdf".to_owned(),
                size: None,
                duration: None,
                file_name: Some("contract.pdf".to_owned()),
                is_listened: false,
                download_status: DownloadStatus::default(),
                upload_progress_percent: None,
            }),
            ..message(600, "here is the contract")
        },
        ..hit(&vasya(0), 600, "")
    };
    let news = chat(-1009876543210, "News", ChatType::Channel, 0);
    let telegram = telegram_finding(
        vec![contract, hit(&news, 7, "a contract was signed")],
        Some("1766390400_987654321_55512350"),
    );

    let answer = json(search(
        &telegram,
        &SearchQuery {
            limit: 2,
            ..query("contract")
        },
    ));

    assert_eq!(
        answer,
        format!(
            concat!(
                r#"{{"messages":[{{{chat},"id":600,"date":"2026-12-22T08:10:00Z",{sender},"#,
                r#""text":"here is the contract","attachment":{{"kind":"document","file_name":"contract.pdf"}}}},"#,
                r#"{{"chat":{{"id":-1009876543210,"title":"News","type":"channel"}},"id":7,"#,
                r#""date":"2026-12-22T08:00:07Z",{sender},"text":"a contract was signed"}}],"#,
                r#""next":"rtg agent search --limit 2 --cursor \"1766390400_987654321_55512350\" -- \"contract\""}}"#
            ),
            chat = VASYA_CHAT,
            sender = VASYA_SENDER
        )
    );
    assert_eq!(
        telegram.calls(),
        vec![Call::FindMessages {
            chat_id: None,
            text: "contract".to_owned(),
            cursor: String::new(),
            limit: 2,
        }]
    );
}

#[test]
fn search_in_one_chat_continues_from_a_cursor_and_keeps_the_chat_and_the_full_text() {
    let long = "x".repeat(1500);
    let telegram = telegram_finding(vec![hit(&vasya(0), 5, &long)], Some("4"));

    let answer = json(search(
        &telegram,
        &SearchQuery {
            chat: Some(ChatAddress::Username("vasya".to_owned())),
            cursor: Some("9".to_owned()),
            full_text: true,
            ..query("x")
        },
    ));

    assert!(
        answer.contains(&format!(r#""text":"{long}"}}"#)),
        "{answer}"
    );
    assert!(
        answer.ends_with(
            r#""next":"rtg agent search --chat 987654321 --limit 20 --cursor \"4\" --full-text -- \"x\""}"#
        ),
        "{answer}"
    );
    assert_eq!(
        telegram.calls(),
        vec![Call::FindMessages {
            chat_id: Some(VASYA),
            text: "x".to_owned(),
            cursor: "9".to_owned(),
            limit: 20,
        }]
    );
}

#[test]
fn the_next_command_quotes_the_text_and_the_cursor_for_a_shell() {
    let telegram = telegram_finding(vec![hit(&vasya(0), 5, "hi")], Some(r"a\b"));

    let answer = search(&telegram, &query(r#"say "hi" for $5 `now`"#)).expect("an answer");

    assert_eq!(
        serde_json::to_value(&answer).expect("JSON")["next"],
        r#"rtg agent search --limit 20 --cursor "a\\b" -- "say \"hi\" for \$5 \`now\`""#
    );
}

#[test]
fn the_last_page_has_no_next_and_nothing_found_is_an_empty_list() {
    let last = telegram_finding(vec![hit(&vasya(0), 5, "hi")], None);
    let nothing = telegram_finding(Vec::new(), None);

    assert_eq!(
        json(search(&last, &query("hi"))),
        format!(
            r#"{{"messages":[{{{VASYA_CHAT},"id":5,"date":"2026-12-22T08:00:05Z",{VASYA_SENDER},"text":"hi"}}]}}"#
        )
    );
    assert_eq!(json(search(&nothing, &query("hi"))), r#"{"messages":[]}"#);
}

#[test]
fn a_message_found_in_a_forum_carries_its_topic() {
    let in_topic = MessageHit {
        topic_id: Some(42),
        ..hit(&forum(0), 5, "hi")
    };
    let telegram = telegram_finding(vec![in_topic], None);

    let answer = json(search(&telegram, &query("hi")));

    assert!(answer.contains(r#""text":"hi","topic_id":42}"#), "{answer}");
    assert!(
        answer.contains(&format!(
            r#""chat":{{"id":{FORUM},"title":"Rust RU","type":"group"}}"#
        )),
        "{answer}"
    );
}

#[test]
fn an_unknown_chat_and_a_search_telegram_does_not_answer_are_errors() {
    let mut telegram = telegram_finding(Vec::new(), None);
    let nobody = ChatAddress::Username("nobody".to_owned());

    let error = search(
        &telegram,
        &SearchQuery {
            chat: Some(nobody.clone()),
            ..query("hi")
        },
    )
    .expect_err("no such chat");
    assert_eq!(error, AgentError::chat_not_found(&nobody));
    assert_eq!(telegram.calls(), Vec::new());

    telegram.hits = None;
    let error = search(&telegram, &query("hi")).expect_err("no answer");
    assert_eq!(error.code, AgentErrorCode::Internal);
}

#[test]
fn a_cursor_no_search_in_the_chat_returned_is_a_usage_error() {
    let telegram = telegram_finding(Vec::new(), None);

    let error = search(
        &telegram,
        &SearchQuery {
            chat: Some(ChatAddress::Id(VASYA)),
            cursor: Some("1766390400_987654321_55512350".to_owned()),
            ..query("hi")
        },
    )
    .expect_err("not a cursor of this search");

    assert_eq!(error.code, AgentErrorCode::Usage);
    assert_eq!(telegram.calls(), Vec::new());
}
