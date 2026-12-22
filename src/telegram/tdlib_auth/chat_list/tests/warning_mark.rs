use super::*;

use crate::domain::chat::WarningMark;
use crate::telegram::tdlib_cache::tests::{
    make_stranger_action_bar, make_test_supergroup, make_verification_status,
};

fn summary_mark(resolver: &FakeResolver, chat_id: i64) -> Option<WarningMark> {
    build_summaries_from_ids(resolver, &MAIN_LIST, vec![chat_id], NO_FORCE)[0].warning_mark
}

#[test]
fn private_chat_with_scam_user_is_marked_scam() {
    let mut user = make_test_user(1, "Crypto Bonus");
    user.verification_status = Some(make_verification_status(true, false));
    let resolver = FakeResolver::new()
        .with_cached_chat(make_test_chat(1, "Crypto Bonus"))
        .with_cached_user(user);

    assert_eq!(summary_mark(&resolver, 1), Some(WarningMark::Scam));
}

#[test]
fn private_chat_with_stranger_is_marked_until_the_action_bar_goes() {
    let mut chat = make_test_chat(1, "Ivan");
    chat.action_bar = Some(make_stranger_action_bar());
    let resolver = FakeResolver::new()
        .with_cached_chat(chat)
        .with_cached_user(make_test_user(1, "Ivan"));

    assert_eq!(summary_mark(&resolver, 1), Some(WarningMark::Stranger));

    resolver.cache.update_chat_action_bar(1, None);

    assert_eq!(summary_mark(&resolver, 1), None);
}

#[test]
fn fake_user_who_is_a_stranger_is_marked_fake() {
    let mut chat = make_test_chat(1, "Support");
    chat.action_bar = Some(make_stranger_action_bar());
    let mut user = make_test_user(1, "Support");
    user.verification_status = Some(make_verification_status(false, true));
    let resolver = FakeResolver::new()
        .with_cached_chat(chat)
        .with_cached_user(user);

    assert_eq!(summary_mark(&resolver, 1), Some(WarningMark::Fake));
}

#[test]
fn supergroup_marked_fake_by_telegram_is_marked_fake() {
    let mut supergroup = make_test_supergroup(100, false);
    supergroup.verification_status = Some(make_verification_status(false, true));
    let resolver = FakeResolver::new().with_cached_chat(make_supergroup_chat(10, 100, "Airdrop"));
    resolver.cache.upsert_supergroup(supergroup);

    assert_eq!(summary_mark(&resolver, 10), Some(WarningMark::Fake));
}

#[test]
fn ordinary_chats_have_no_warning_mark() {
    let resolver = FakeResolver::new()
        .with_cached_chat(make_test_chat(1, "Alice"))
        .with_cached_user(make_test_user(1, "Alice"))
        .with_cached_chat(make_group_chat(2, "Family"))
        .with_cached_chat(make_supergroup_chat(10, 100, "News"));
    resolver
        .cache
        .upsert_supergroup(make_test_supergroup(100, false));

    for chat_id in [1, 2, 10] {
        assert_eq!(summary_mark(&resolver, chat_id), None);
    }
}
