use tdlib_rs::enums::ChatList;

use crate::domain::chat::WarningMark;
use crate::telegram::tdlib_cache::tests::{make_stranger_action_bar, make_verification_status};
use crate::telegram::tdlib_mappers::{map_chat_to_summary, map_warning_mark};

#[test]
fn chat_summary_uses_deleted_placeholder_when_title_empty() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "");

    let summary = map_chat_to_summary(&td_chat, &ChatList::Main, None, None, false, false, None);
    assert_eq!(summary.title, "Deleted");
}

#[test]
fn chat_summary_maps_unread_reaction_count() {
    let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Test");
    td_chat.unread_reaction_count = 5;

    let summary = map_chat_to_summary(&td_chat, &ChatList::Main, None, None, false, false, None);
    assert_eq!(summary.unread_reaction_count, 5);
}

#[test]
fn chat_summary_maps_zero_unread_reaction_count() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Test");

    let summary = map_chat_to_summary(&td_chat, &ChatList::Main, None, None, false, false, None);
    assert_eq!(summary.unread_reaction_count, 0);
}

#[test]
fn chat_summary_carries_is_forum_flag() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Topics");

    let with_topics = map_chat_to_summary(&td_chat, &ChatList::Main, None, None, false, true, None);
    let without_topics =
        map_chat_to_summary(&td_chat, &ChatList::Main, None, None, false, false, None);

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

    let map = |chat| map_chat_to_summary(chat, &folder, None, None, false, false, None);

    assert!(map(&archived).is_archived);
    assert!(!map(&in_main).is_archived);
}

#[test]
fn chat_summary_carries_warning_mark() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Test");

    let summary = map_chat_to_summary(
        &td_chat,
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

    assert_eq!(map_warning_mark(&td_chat, None), None);
    assert_eq!(map_warning_mark(&td_chat, Some(&verified)), None);
}

#[test]
fn scam_and_fake_chats_get_their_warning_marks() {
    let td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Crypto Bonus");

    assert_eq!(
        map_warning_mark(&td_chat, Some(&make_verification_status(true, false))),
        Some(WarningMark::Scam)
    );
    assert_eq!(
        map_warning_mark(&td_chat, Some(&make_verification_status(false, true))),
        Some(WarningMark::Fake)
    );
}

#[test]
fn chat_with_report_add_block_action_bar_is_with_a_stranger() {
    let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Ivan");
    td_chat.action_bar = Some(make_stranger_action_bar());

    assert_eq!(
        map_warning_mark(&td_chat, None),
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
        assert_eq!(map_warning_mark(&td_chat, None), None);
    }
}

#[test]
fn warning_mark_precedence_is_scam_then_fake_then_stranger() {
    let mut td_chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "Ivan");
    td_chat.action_bar = Some(make_stranger_action_bar());

    assert_eq!(
        map_warning_mark(&td_chat, Some(&make_verification_status(true, true))),
        Some(WarningMark::Scam)
    );
    assert_eq!(
        map_warning_mark(&td_chat, Some(&make_verification_status(false, true))),
        Some(WarningMark::Fake)
    );
}
