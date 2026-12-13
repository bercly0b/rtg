use super::*;

#[test]
fn default_keymap_resolves_single_keys() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("j", false, KeyContext::ChatList),
        ResolveResult::Action(Action::SelectNextChat, 1)
    );
    assert_eq!(
        km.resolve("j", false, KeyContext::Messages),
        ResolveResult::Action(Action::ScrollNextMessage, 1)
    );
}

#[test]
fn chat_info_is_on_the_same_key_in_the_chat_list_and_in_messages() {
    let mut km = Keymap::default();
    for context in [KeyContext::ChatList, KeyContext::Messages] {
        assert_eq!(
            km.resolve("I", false, context),
            ResolveResult::Action(Action::ShowChatInfo, 1)
        );
    }
    assert_eq!(
        km.resolve("m", false, KeyContext::Messages),
        ResolveResult::Action(Action::ShowMessageInfo, 1)
    );
}

#[test]
fn dd_sequence_resolved() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("d", false, KeyContext::Messages),
        ResolveResult::Pending
    );
    assert_eq!(
        km.resolve("d", false, KeyContext::Messages),
        ResolveResult::Action(Action::DeleteMessage, 1)
    );
}

#[test]
fn dd_sequence_cancelled_by_other_key() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("d", false, KeyContext::Messages),
        ResolveResult::Pending
    );
    assert_eq!(
        km.resolve("j", false, KeyContext::Messages),
        ResolveResult::Action(Action::ScrollNextMessage, 1)
    );
    assert!(!km.has_pending());
}

#[test]
fn multiplier_is_discarded_when_an_input_action_interrupts_a_sequence() {
    let mut km = Keymap::default();
    let context = KeyContext::Messages;

    assert_eq!(km.resolve("3", false, context), ResolveResult::Pending);
    assert_eq!(km.resolve("d", false, context), ResolveResult::Pending);
    assert_eq!(
        km.resolve("i", false, context),
        ResolveResult::Action(Action::EnterMessageInput, 1)
    );
    assert_eq!(
        km.resolve("j", false, context),
        ResolveResult::Action(Action::ScrollNextMessage, 1)
    );
}

#[test]
fn every_nonzero_digit_can_start_a_count() {
    let mut km = Keymap::default();
    for digit in 1..=9 {
        assert_eq!(
            km.resolve(&digit.to_string(), false, KeyContext::ChatList),
            ResolveResult::Pending,
            "first digit: {digit}"
        );
        assert_eq!(
            km.resolve("j", false, KeyContext::ChatList),
            ResolveResult::Action(Action::SelectNextChat, digit)
        );
    }
}

#[test]
fn zero_only_extends_an_existing_count() {
    let mut km = Keymap::default();
    let ctx = KeyContext::ChatList;
    assert_eq!(km.resolve("0", false, ctx), ResolveResult::Unmatched);
    assert_eq!(km.resolve("2", false, ctx), ResolveResult::Pending);
    assert_eq!(km.resolve("0", false, ctx), ResolveResult::Pending);
    assert_eq!(
        km.resolve("j", false, ctx),
        ResolveResult::Action(Action::SelectNextChat, 20)
    );
}

#[test]
fn count_expires_before_navigation() {
    let mut km = Keymap::default();
    let ctx = KeyContext::ChatList;
    assert_eq!(km.resolve("5", false, ctx), ResolveResult::Pending);
    assert!(km.pending_since.is_some());
    km.pending_since = Some(Instant::now() - Duration::from_secs(1));
    assert_eq!(
        km.resolve("j", false, ctx),
        ResolveResult::Action(Action::SelectNextChat, 1)
    );
}

#[test]
fn next_digit_restarts_the_count_timeout() {
    let mut km = Keymap::default();
    let ctx = KeyContext::ChatList;
    assert_eq!(km.resolve("1", false, ctx), ResolveResult::Pending);
    let before_second_digit = Instant::now();
    km.pending_since = Some(before_second_digit - Duration::from_millis(100));
    assert_eq!(km.resolve("2", false, ctx), ResolveResult::Pending);
    assert!(km.pending_since.unwrap() >= before_second_digit);
    assert_eq!(
        km.resolve("j", false, ctx),
        ResolveResult::Action(Action::SelectNextChat, 12)
    );
}

#[test]
fn unbound_key_clears_the_count() {
    let mut km = Keymap::default();
    let ctx = KeyContext::ChatList;
    assert_eq!(km.resolve("5", false, ctx), ResolveResult::Pending);
    assert_eq!(km.resolve("z", false, ctx), ResolveResult::Unmatched);
    assert_eq!(
        km.resolve("j", false, ctx),
        ResolveResult::Action(Action::SelectNextChat, 1)
    );
}

#[test]
fn count_is_capped_at_1024_even_when_input_exceeds_u64() {
    let mut km = Keymap::default();
    let ctx = KeyContext::ChatList;
    for (count, expected) in [
        ("1023", 1023),
        ("1024", 1024),
        ("1025", 1024),
        ("18446744073709551616", 1024),
    ] {
        for digit in count.chars() {
            assert_eq!(
                km.resolve(&digit.to_string(), false, ctx),
                ResolveResult::Pending
            );
        }
        assert_eq!(
            km.resolve("j", false, ctx),
            ResolveResult::Action(Action::SelectNextChat, expected),
            "count: {count}"
        );
    }
}

#[test]
fn dd_sequence_timeout() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("d", false, KeyContext::Messages),
        ResolveResult::Pending
    );
    km.pending_since = Some(Instant::now() - Duration::from_secs(2));
    assert_eq!(
        km.resolve("d", false, KeyContext::Messages),
        ResolveResult::Pending
    );
}

#[test]
fn global_bindings_available_in_all_contexts() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("q", false, KeyContext::ChatList),
        ResolveResult::Action(Action::Quit, 1)
    );
    assert_eq!(
        km.resolve("q", false, KeyContext::Messages),
        ResolveResult::Action(Action::Quit, 1)
    );
}

#[test]
fn shift_u_installs_an_update_in_every_context() {
    let mut km = Keymap::default();
    for context in [
        KeyContext::ChatList,
        KeyContext::ForumTopicList,
        KeyContext::Messages,
    ] {
        assert_eq!(
            km.resolve("U", false, context),
            ResolveResult::Action(Action::InstallUpdate, 1),
            "{context:?}"
        );
    }
}

#[test]
fn context_specific_binding_overrides_global() {
    let mut km = Keymap::default();
    // "r" in ChatList context maps to MarkChatAsRead, not a global action
    assert_eq!(
        km.resolve("r", false, KeyContext::ChatList),
        ResolveResult::Action(Action::MarkChatAsRead, 1)
    );
}

#[test]
fn unmatched_key_returns_unmatched() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("z", false, KeyContext::ChatList),
        ResolveResult::Unmatched
    );
}

#[test]
fn reset_pending_clears_state() {
    let mut km = Keymap::default();
    km.resolve("d", false, KeyContext::Messages);
    assert!(km.has_pending());
    km.reset_pending();
    assert!(!km.has_pending());
}

#[test]
fn shift_a_attaches_a_file_in_messages_only() {
    let mut km = Keymap::default();

    assert_eq!(
        km.resolve("A", false, KeyContext::Messages),
        ResolveResult::Action(Action::AttachFile, 1)
    );
    assert_eq!(
        km.resolve("a", false, KeyContext::Messages),
        ResolveResult::Unmatched
    );
    assert_eq!(Action::from_name("attach_file"), Some(Action::AttachFile));
}

#[test]
fn gg_sequence_resolved_in_chat_list() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("g", false, KeyContext::ChatList),
        ResolveResult::Pending
    );
    assert_eq!(
        km.resolve("g", false, KeyContext::ChatList),
        ResolveResult::Action(Action::SelectFirstChat, 1)
    );
}

#[test]
fn gg_sequence_not_in_messages() {
    let mut km = Keymap::default();
    km.resolve("g", false, KeyContext::Messages);
    assert_eq!(
        km.resolve("g", false, KeyContext::Messages),
        ResolveResult::Unmatched
    );
}

#[test]
fn gd_jumps_to_the_replied_or_forwarded_message() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("g", false, KeyContext::Messages),
        ResolveResult::Pending
    );
    assert_eq!(
        km.resolve("d", false, KeyContext::Messages),
        ResolveResult::Action(Action::JumpToReplyOrForward, 1)
    );
}

#[test]
fn shift_g_scrolls_to_last_message() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("G", false, KeyContext::Messages),
        ResolveResult::Action(Action::ScrollToLastMessage, 1)
    );
}

#[test]
fn d_in_chat_list_is_unmatched() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("d", false, KeyContext::ChatList),
        ResolveResult::Unmatched
    );
}

#[test]
fn enter_and_l_both_open_chat() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("enter", false, KeyContext::ChatList),
        ResolveResult::Action(Action::OpenChat, 1)
    );
    assert_eq!(
        km.resolve("l", false, KeyContext::ChatList),
        ResolveResult::Action(Action::OpenChat, 1)
    );
}

#[test]
fn forum_topic_list_navigation_keys_resolve() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("j", false, KeyContext::ForumTopicList),
        ResolveResult::Action(Action::SelectNextTopic, 1)
    );
    assert_eq!(
        km.resolve("k", false, KeyContext::ForumTopicList),
        ResolveResult::Action(Action::SelectPreviousTopic, 1)
    );
}

#[test]
fn forum_topic_list_open_keys_resolve_to_open_forum_topic() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("enter", false, KeyContext::ForumTopicList),
        ResolveResult::Action(Action::OpenForumTopic, 1)
    );
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("l", false, KeyContext::ForumTopicList),
        ResolveResult::Action(Action::OpenForumTopic, 1)
    );
}

#[test]
fn h_in_forum_topic_list_returns_to_root_chat_list() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("h", false, KeyContext::ForumTopicList),
        ResolveResult::Action(Action::BackFromForum, 1)
    );
}

#[test]
fn gg_in_forum_topic_list_selects_first_topic() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("g", false, KeyContext::ForumTopicList),
        ResolveResult::Pending
    );
    assert_eq!(
        km.resolve("g", false, KeyContext::ForumTopicList),
        ResolveResult::Action(Action::SelectFirstTopic, 1)
    );
}

#[test]
fn open_chat_action_is_not_resolved_in_forum_topic_list_context() {
    let mut km = Keymap::default();
    // `l` resolves to OpenForumTopic, never OpenChat, in ForumTopicList ctx.
    match km.resolve("l", false, KeyContext::ForumTopicList) {
        ResolveResult::Action(Action::OpenForumTopic, 1) => {}
        other => panic!("expected OpenForumTopic, got {other:?}"),
    }
}

#[test]
fn f_shows_chat_folders_in_chat_list_and_forwards_in_messages() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("f", false, KeyContext::ChatList),
        ResolveResult::Action(Action::ShowChatFolders, 1)
    );
    assert_eq!(
        km.resolve("f", false, KeyContext::ForumTopicList),
        ResolveResult::Unmatched
    );
    assert_eq!(
        km.resolve("f", false, KeyContext::Messages),
        ResolveResult::Action(Action::ForwardMessage, 1)
    );
}

#[test]
fn shift_a_toggles_chat_archive_only_in_chat_list() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("A", false, KeyContext::ChatList),
        ResolveResult::Action(Action::ToggleChatArchive, 1)
    );
    assert_eq!(
        km.resolve("A", false, KeyContext::ForumTopicList),
        ResolveResult::Unmatched
    );
    assert_eq!(
        km.resolve("A", false, KeyContext::Messages),
        ResolveResult::Action(Action::AttachFile, 1)
    );
}

#[test]
fn reload_forum_topics_resolves_in_forum_context() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("R", false, KeyContext::ForumTopicList),
        ResolveResult::Action(Action::ReloadForumTopics, 1)
    );
}

#[test]
fn shift_l_toggles_the_layout_in_every_context() {
    let mut km = Keymap::default();
    for context in [
        KeyContext::ChatList,
        KeyContext::ForumTopicList,
        KeyContext::Messages,
    ] {
        assert_eq!(
            km.resolve("L", false, context),
            ResolveResult::Action(Action::ToggleLayout, 1),
            "{context:?}"
        );
    }
}

#[test]
fn slash_starts_quick_search_and_s_starts_the_search_of_its_panel() {
    let mut km = Keymap::default();
    assert_eq!(
        km.resolve("/", false, KeyContext::ChatList),
        ResolveResult::Action(Action::QuickSearch, 1)
    );
    assert_eq!(
        km.resolve("s", false, KeyContext::ChatList),
        ResolveResult::Action(Action::GlobalSearch, 1)
    );
    assert_eq!(
        km.resolve("s", false, KeyContext::ForumTopicList),
        ResolveResult::Unmatched
    );
    assert_eq!(
        km.resolve("s", false, KeyContext::Messages),
        ResolveResult::Action(Action::InChatSearch, 1)
    );
}

#[test]
fn quick_search_has_no_alias_under_its_old_name() {
    assert_eq!(Action::from_name("quick_search"), Some(Action::QuickSearch));
    assert_eq!(Action::from_name("search_chats"), None);
}
