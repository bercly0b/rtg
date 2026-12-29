use tdlib_rs::types::{
    ChatTypeSupergroup, InternalLinkTypeMessage, InternalLinkTypePublicChat, MessageSenderChat,
    MessageSenderUser, MessageTopicForum, User, Usernames,
};

use super::*;
use crate::domain::chat::ChatType;
use crate::telegram::tdlib_cache::tests::{
    make_test_chat, make_test_supergroup, make_test_topic_message, make_test_user,
};
use crate::telegram::tdlib_cache::TdLibCache;

/// Knows only what its cache holds.
struct CachedOnly(TdLibCache);

impl ChatDataResolver for CachedOnly {
    fn cache(&self) -> &TdLibCache {
        &self.0
    }

    fn get_chat(&self, _chat_id: i64) -> Result<Chat, TdLibError> {
        Err(unknown())
    }

    fn get_user(&self, _user_id: i64) -> Result<User, TdLibError> {
        Err(unknown())
    }
}

fn unknown() -> TdLibError {
    TdLibError::Request {
        code: 400,
        message: "not found".to_owned(),
    }
}

fn usernames(active: &str) -> Option<Usernames> {
    Some(Usernames {
        active_usernames: vec![active.to_owned()],
        disabled_usernames: Vec::new(),
        editable_username: active.to_owned(),
        collectible_usernames: Vec::new(),
    })
}

/// A supergroup chat `chat_id` backed by supergroup `chat_id`.
fn supergroup_chat(chat_id: i64, title: &str, is_channel: bool) -> Chat {
    Chat {
        r#type: TdChatType::Supergroup(ChatTypeSupergroup {
            supergroup_id: chat_id,
            is_channel,
        }),
        ..make_test_chat(chat_id, title)
    }
}

fn resolver_with_forum(chat_id: i64) -> CachedOnly {
    let resolver = CachedOnly(TdLibCache::new());
    resolver
        .0
        .upsert_chat(supergroup_chat(chat_id, "Forum", false));
    resolver
        .0
        .upsert_supergroup(make_test_supergroup(chat_id, true));
    resolver
}

fn message_in(chat_id: i64, message_id: i64) -> Message {
    Message {
        chat_id,
        ..make_test_topic_message(message_id)
    }
}

#[test]
fn a_private_chat_is_found_with_the_username_of_its_user() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver.0.upsert_chat(make_test_chat(7, "Alice"));
    resolver.0.upsert_user(User {
        usernames: usernames("alice"),
        ..make_test_user(7, "Alice")
    });

    assert_eq!(
        found_chat(&resolver, 7),
        Some(FoundChat {
            chat_id: 7,
            title: "Alice".to_owned(),
            username: Some("alice".to_owned()),
            chat_type: ChatType::Private,
            is_forum: false,
        })
    );
}

#[test]
fn a_chat_without_a_username_is_found_without_one() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver.0.upsert_chat(make_test_chat(7, "Alice"));
    resolver.0.upsert_user(make_test_user(7, "Alice"));

    assert_eq!(found_chat(&resolver, 7).unwrap().username, None);
}

#[test]
fn a_channel_is_found_with_the_username_of_its_supergroup() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver
        .0
        .upsert_chat(supergroup_chat(9, "Rust News", true));
    resolver.0.upsert_supergroup(tdlib_rs::types::Supergroup {
        usernames: usernames("rust_news"),
        ..make_test_supergroup(9, false)
    });

    let found = found_chat(&resolver, 9).unwrap();

    assert_eq!(found.username.as_deref(), Some("rust_news"));
    assert_eq!(found.chat_type, ChatType::Channel);
    assert!(!found.is_forum);
}

#[test]
fn a_forum_is_found_as_a_forum() {
    let found = found_chat(&resolver_with_forum(9), 9).unwrap();

    assert_eq!(found.chat_type, ChatType::Group);
    assert!(found.is_forum);
}

#[test]
fn a_chat_unknown_to_tdlib_is_not_found() {
    assert_eq!(found_chat(&CachedOnly(TdLibCache::new()), 7), None);
}

#[test]
fn a_message_is_found_with_its_chat_sender_date_and_chat_list_preview() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver
        .0
        .upsert_chat(supergroup_chat(9, "Rust chat", false));
    resolver.0.upsert_user(make_test_user(1, "Bob"));

    let found = found_message(&resolver, &message_in(9, 100)).unwrap();

    assert_eq!(found.chat.chat_id, 9);
    assert_eq!(found.chat.title, "Rust chat");
    assert_eq!(found.message_id, 100);
    assert_eq!(found.sender_name, "Bob");
    assert_eq!(found.timestamp_ms, 1_700_000_000_000);
    assert_eq!(found.preview, "test");
    assert_eq!(found.topic_id, None);
}

#[test]
fn an_outgoing_message_is_from_you() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver.0.upsert_chat(make_test_chat(7, "Alice"));
    let message = Message {
        is_outgoing: true,
        ..message_in(7, 100)
    };

    assert_eq!(
        found_message(&resolver, &message).unwrap().sender_name,
        "You"
    );
}

#[test]
fn a_channel_post_is_from_the_channel() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver
        .0
        .upsert_chat(supergroup_chat(9, "Rust News", true));
    let message = Message {
        sender_id: MessageSender::Chat(MessageSenderChat { chat_id: 9 }),
        ..message_in(9, 100)
    };

    assert_eq!(
        found_message(&resolver, &message).unwrap().sender_name,
        "Rust News"
    );
}

#[test]
fn a_message_of_a_forum_topic_carries_the_topic() {
    let message = Message {
        topic_id: Some(MessageTopic::Forum(MessageTopicForum { forum_topic_id: 5 })),
        sender_id: MessageSender::User(MessageSenderUser { user_id: 1 }),
        ..message_in(9, 100)
    };

    let found = found_message(&resolver_with_forum(9), &message).unwrap();

    assert_eq!(found.topic_id, Some(5));
}

#[test]
fn a_topic_outside_a_forum_is_ignored() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver.0.upsert_chat(make_test_chat(7, "Bot"));
    let message = Message {
        topic_id: Some(MessageTopic::Forum(MessageTopicForum { forum_topic_id: 5 })),
        ..message_in(7, 100)
    };

    assert_eq!(found_message(&resolver, &message).unwrap().topic_id, None);
}

#[test]
fn a_located_message_is_described_with_its_chat_and_topic() {
    let message = Message {
        topic_id: Some(MessageTopic::Forum(MessageTopicForum { forum_topic_id: 5 })),
        ..message_in(9, 100)
    };

    let located = located_message(&resolver_with_forum(9), Ok(message)).unwrap();

    assert_eq!(located.chat.chat_id, 9);
    assert!(located.chat.is_forum);
    assert_eq!(located.message_id, 100);
    assert_eq!(located.topic_id, Some(5));
}

#[test]
fn a_message_tdlib_answers_404_for_is_not_found() {
    let missing = TdLibError::Request {
        code: 404,
        message: "Not Found".to_owned(),
    };

    assert_eq!(
        located_message(&CachedOnly(TdLibCache::new()), Err(missing)),
        Err(LocateMessageError::NotFound)
    );
}

#[test]
fn a_message_that_cannot_be_read_is_unavailable() {
    assert_eq!(
        located_message(&CachedOnly(TdLibCache::new()), Err(unknown())),
        Err(LocateMessageError::Unavailable)
    );
}

#[test]
fn a_located_message_of_a_chat_unknown_to_tdlib_is_unavailable() {
    assert_eq!(
        located_message(&CachedOnly(TdLibCache::new()), Ok(message_in(9, 100))),
        Err(LocateMessageError::Unavailable)
    );
}

#[test]
fn a_message_of_a_chat_unknown_to_tdlib_is_not_found() {
    let resolver = CachedOnly(TdLibCache::new());

    assert_eq!(found_message(&resolver, &message_in(9, 100)), None);
}

// ── in-chat search ──

fn found_in_chat(next_from_message_id: i64) -> FoundChatMessages {
    FoundChatMessages {
        total_count: 2,
        messages: vec![message_in(9, 200), message_in(9, 100)],
        next_from_message_id,
    }
}

#[test]
fn a_page_of_chat_messages_names_the_page_after_it() {
    let page = chat_messages_page(&resolver_with_forum(9), &found_in_chat(100));

    let ids: Vec<i64> = page.messages.iter().map(|m| m.message_id).collect();
    assert_eq!(ids, vec![200, 100]);
    assert_eq!(page.next_offset.as_deref(), Some("100"));
}

#[test]
fn a_zero_next_message_id_ends_the_chat_messages() {
    let page = chat_messages_page(&resolver_with_forum(9), &found_in_chat(0));

    assert_eq!(page.next_offset, None);
}

#[test]
fn a_secret_chat_is_found_as_a_secret_chat() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver.0.upsert_chat(Chat {
        r#type: TdChatType::Secret(tdlib_rs::types::ChatTypeSecret {
            secret_chat_id: 3,
            user_id: 1,
        }),
        ..make_test_chat(7, "Alice")
    });

    assert_eq!(
        found_chat(&resolver, 7).unwrap().chat_type,
        ChatType::Secret
    );
}

// ── username lookup ──

fn request_error(message: &str) -> TdLibError {
    TdLibError::Request {
        code: 400,
        message: message.to_owned(),
    }
}

#[test]
fn a_link_to_a_public_chat_names_its_username() {
    let link = InternalLinkType::PublicChat(InternalLinkTypePublicChat {
        chat_username: "alice".to_owned(),
        ..Default::default()
    });

    assert_eq!(public_chat_username(Ok(link)), Some("alice".to_owned()));
}

#[test]
fn any_other_link_names_no_username() {
    let link = InternalLinkType::Message(InternalLinkTypeMessage {
        url: "https://t.me/alice/10".to_owned(),
    });

    assert_eq!(public_chat_username(Ok(link)), None);
}

#[test]
fn text_that_is_no_link_names_no_username() {
    assert_eq!(public_chat_username(Err(request_error("Wrong link"))), None);
}

#[test]
fn the_chat_that_holds_a_username_is_found_even_when_tdlib_did_not_know_it() {
    let resolver = CachedOnly(TdLibCache::new());
    resolver.0.upsert_user(User {
        usernames: usernames("alice"),
        ..make_test_user(7, "Alice")
    });

    let found = looked_up_chat(&resolver, Ok(make_test_chat(7, "Alice")));

    assert_eq!(
        found,
        Ok(Some(FoundChat {
            chat_id: 7,
            title: "Alice".to_owned(),
            username: Some("alice".to_owned()),
            chat_type: ChatType::Private,
            is_forum: false,
        }))
    );
}

#[test]
fn a_username_nobody_holds_finds_no_chat() {
    let resolver = CachedOnly(TdLibCache::new());

    for message in [
        "USERNAME_NOT_OCCUPIED",
        "USERNAME_INVALID",
        "Username is invalid",
    ] {
        assert_eq!(
            looked_up_chat(&resolver, Err(request_error(message))),
            Ok(None),
            "{message}"
        );
    }
}

#[test]
fn a_failed_username_lookup_is_unavailable() {
    let resolver = CachedOnly(TdLibCache::new());
    let timeout = TdLibError::Timeout {
        message: "searchPublicChat".to_owned(),
    };

    assert_eq!(
        looked_up_chat(&resolver, Err(timeout)),
        Err(GlobalSearchError::Unavailable)
    );
}

#[test]
fn chats_of_found_contacts_follow_the_found_chats_without_repeating_them() {
    assert_eq!(merged_chat_ids(vec![5, 3], vec![3, 8, 9], 3), vec![5, 3, 8]);
}
