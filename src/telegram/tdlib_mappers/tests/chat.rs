use tdlib_rs::enums::ChatList;

use tdlib_rs::types::Chat;

use crate::domain::chat::{OutgoingReadStatus, WarningMark};
use crate::telegram::tdlib_cache::tests::{
    make_stranger_action_bar, make_test_topic_message, make_verification_status,
};
use crate::telegram::tdlib_cache::CachedChat;
use crate::telegram::tdlib_mappers::{map_chat_to_summary, map_warning_mark};

#[test]
fn chat_summary_uses_deleted_placeholder_when_title_empty() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "");

    let summary = map_chat_to_summary(
        &td_chat.into(),
        &ChatList::Main,
        None,
        None,
        false,
        false,
        None,
    );
    assert_eq!(summary.title, "Deleted");
}

#[test]
fn chat_summary_maps_unread_reaction_count() {
    let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Test");
    td_chat.unread_reaction_count = 5;

    let summary = map_chat_to_summary(
        &td_chat.into(),
        &ChatList::Main,
        None,
        None,
        false,
        false,
        None,
    );
    assert_eq!(summary.unread_reaction_count, 5);
}

#[test]
fn chat_summary_maps_zero_unread_reaction_count() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Test");

    let summary = map_chat_to_summary(
        &td_chat.into(),
        &ChatList::Main,
        None,
        None,
        false,
        false,
        None,
    );
    assert_eq!(summary.unread_reaction_count, 0);
}

#[test]
fn chat_summary_carries_is_forum_flag() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Topics");

    let chat = CachedChat::from(td_chat);
    let with_topics = map_chat_to_summary(&chat, &ChatList::Main, None, None, false, true, None);
    let without_topics =
        map_chat_to_summary(&chat, &ChatList::Main, None, None, false, false, None);

    assert!(with_topics.is_forum);
    assert!(!without_topics.is_forum);
}

#[test]
fn chat_summary_is_archived_by_archive_position_in_any_list() {
    use tdlib_rs::types::{ChatListFolder, ChatPosition};

    let position = |list| ChatPosition {
        list,
        order: 100,
        is_pinned: false,
        source: None,
    };
    let folder = ChatList::Folder(ChatListFolder { chat_folder_id: 3 });
    let mut archived = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Old");
    archived.positions = vec![position(ChatList::Archive), position(folder.clone())];
    let mut in_main = crate::telegram::tdlib_cache::tests::make_test_chat(2, "New");
    in_main.positions = vec![position(ChatList::Main), position(folder.clone())];

    let map =
        |chat: Chat| map_chat_to_summary(&chat.into(), &folder, None, None, false, false, None);

    assert!(map(archived).is_archived);
    assert!(!map(in_main).is_archived);
}

#[test]
fn chat_summary_carries_warning_mark() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Test");

    let summary = map_chat_to_summary(
        &td_chat.into(),
        &ChatList::Main,
        None,
        None,
        false,
        false,
        Some(WarningMark::Fake),
    );

    assert_eq!(summary.warning_mark, Some(WarningMark::Fake));
}

#[test]
fn chat_without_marks_from_telegram_has_no_warning_mark() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Alice");
    let verified = tdlib_rs::types::VerificationStatus {
        is_verified: true,
        ..make_verification_status(false, false)
    };

    let chat = CachedChat::from(td_chat);
    assert_eq!(map_warning_mark(&chat, None), None);
    assert_eq!(map_warning_mark(&chat, Some(&verified)), None);
}

#[test]
fn scam_and_fake_chats_get_their_warning_marks() {
    let chat = CachedChat::from(crate::telegram::tdlib_cache::tests::make_test_chat(
        1,
        "Crypto Bonus",
    ));

    assert_eq!(
        map_warning_mark(&chat, Some(&make_verification_status(true, false))),
        Some(WarningMark::Scam)
    );
    assert_eq!(
        map_warning_mark(&chat, Some(&make_verification_status(false, true))),
        Some(WarningMark::Fake)
    );
}

#[test]
fn chat_with_report_add_block_action_bar_is_with_a_stranger() {
    let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Ivan");
    td_chat.action_bar = Some(make_stranger_action_bar());

    assert_eq!(
        map_warning_mark(&td_chat.into(), None),
        Some(WarningMark::Stranger)
    );
}

#[test]
fn other_action_bars_give_no_warning_mark() {
    use tdlib_rs::enums::ChatActionBar;
    use tdlib_rs::types::ChatActionBarReportSpam;

    let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Ivan");
    for action_bar in [
        ChatActionBar::ReportSpam(ChatActionBarReportSpam {
            can_unarchive: false,
        }),
        ChatActionBar::AddContact,
        ChatActionBar::SharePhoneNumber,
        ChatActionBar::InviteMembers,
    ] {
        td_chat.action_bar = Some(action_bar);
        assert_eq!(map_warning_mark(&td_chat.clone().into(), None), None);
    }
}

#[test]
fn warning_mark_precedence_is_scam_then_fake_then_stranger() {
    let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Ivan");
    td_chat.action_bar = Some(make_stranger_action_bar());
    let chat = CachedChat::from(td_chat);

    assert_eq!(
        map_warning_mark(&chat, Some(&make_verification_status(true, true))),
        Some(WarningMark::Scam)
    );
    assert_eq!(
        map_warning_mark(&chat, Some(&make_verification_status(false, true))),
        Some(WarningMark::Fake)
    );
}

#[test]
fn chat_summary_takes_preview_and_time_from_the_last_message() {
    let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Test");
    td_chat.last_message = Some(make_test_topic_message(77));

    let summary = map_chat_to_summary(
        &td_chat.into(),
        &ChatList::Main,
        None,
        None,
        false,
        false,
        None,
    );

    assert_eq!(summary.last_message_preview.as_deref(), Some("test"));
    assert_eq!(summary.last_message_unix_ms, Some(1_700_000_000_000));
    assert_eq!(summary.last_message_id, Some(77));
    assert_eq!(summary.outgoing_status, OutgoingReadStatus::NotOutgoing);
}

#[test]
fn outgoing_last_message_is_read_up_to_the_read_outbox_id() {
    let outgoing = |last_read_outbox_message_id| {
        let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Test");
        let mut message = make_test_topic_message(77);
        message.is_outgoing = true;
        td_chat.last_message = Some(message);
        td_chat.last_read_outbox_message_id = last_read_outbox_message_id;
        map_chat_to_summary(
            &td_chat.into(),
            &ChatList::Main,
            None,
            None,
            false,
            false,
            None,
        )
        .outgoing_status
    };

    assert_eq!(outgoing(77), OutgoingReadStatus::Outgoing { is_read: true });
    assert_eq!(
        outgoing(76),
        OutgoingReadStatus::Outgoing { is_read: false }
    );
}
