use tdlib_rs::enums::MessageSender;
use tdlib_rs::types::{MessageSenderChat, MessageSenderUser};

use super::FakeResolver;
use crate::telegram::tdlib_auth::chat_list::ChatDataResolver;
use crate::telegram::tdlib_auth::message_resolution::{
    map_message, reply_preview, resolve_sender_name,
};
use crate::telegram::tdlib_cache::tests::{
    make_test_chat, make_test_topic_message, make_test_user,
};

fn user_sender(user_id: i64) -> MessageSender {
    MessageSender::User(MessageSenderUser { user_id })
}

fn chat_sender(chat_id: i64) -> MessageSender {
    MessageSender::Chat(MessageSenderChat { chat_id })
}

#[test]
fn cached_user_sender_is_named_without_a_request() {
    let resolver = FakeResolver::new().with_cached_user(make_test_user(1, "Alice"));

    assert_eq!(resolve_sender_name(&resolver, &user_sender(1)), "Alice");
    assert_eq!(resolver.get_user_call_count(), 0);
}

#[test]
fn cached_chat_sender_is_named_without_a_request() {
    let resolver = FakeResolver::new().with_cached_chat(make_test_chat(-100, "News"));

    assert_eq!(resolve_sender_name(&resolver, &chat_sender(-100)), "News");
    assert_eq!(resolver.get_chat_call_count(), 0);
}

#[test]
fn uncached_user_sender_is_requested_once_and_cached() {
    let resolver = FakeResolver::new().with_tdlib_user(make_test_user(1, "Alice"));

    assert_eq!(resolve_sender_name(&resolver, &user_sender(1)), "Alice");
    assert_eq!(resolve_sender_name(&resolver, &user_sender(1)), "Alice");

    assert_eq!(resolver.get_user_call_count(), 1);
    assert!(resolver.cache().get_user(1).is_some());
}

#[test]
fn uncached_chat_sender_is_requested_once_and_cached() {
    let resolver = FakeResolver::new().with_tdlib_chat(make_test_chat(-100, "News"));

    assert_eq!(resolve_sender_name(&resolver, &chat_sender(-100)), "News");
    assert_eq!(resolve_sender_name(&resolver, &chat_sender(-100)), "News");

    assert_eq!(resolver.get_chat_call_count(), 1);
    assert!(resolver.cache().get_chat(-100).is_some());
}

#[test]
fn user_sender_tdlib_cannot_resolve_is_unknown() {
    let resolver = FakeResolver::new();

    assert_eq!(resolve_sender_name(&resolver, &user_sender(1)), "Unknown");
}

#[test]
fn chat_sender_tdlib_cannot_resolve_is_channel() {
    let resolver = FakeResolver::new();

    assert_eq!(
        resolve_sender_name(&resolver, &chat_sender(-100)),
        "Channel"
    );
}

#[test]
fn reply_preview_of_someone_elses_message_names_its_sender() {
    let resolver = FakeResolver::new().with_cached_user(make_test_user(1, "Alice"));
    let target = make_test_topic_message(10);

    assert_eq!(
        reply_preview(&resolver, &target),
        ("Alice".to_owned(), "test".to_owned(), false)
    );
}

#[test]
fn reply_preview_of_own_message_is_from_you() {
    let resolver = FakeResolver::new().with_cached_user(make_test_user(1, "Alice"));
    let mut target = make_test_topic_message(10);
    target.is_outgoing = true;

    assert_eq!(
        reply_preview(&resolver, &target),
        ("You".to_owned(), "test".to_owned(), true)
    );
}

#[test]
fn mapped_message_carries_the_resolved_sender_and_the_text() {
    let resolver = FakeResolver::new().with_tdlib_user(make_test_user(1, "Alice"));

    let message = map_message(&resolver, &make_test_topic_message(10));

    assert_eq!(message.id, 10);
    assert_eq!(message.sender_name, "Alice");
    assert_eq!(message.text, "test");
    assert_eq!(message.reply_to, None);
    assert_eq!(message.forward_info, None);
}
