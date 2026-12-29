use super::*;

pub fn make_test_chat(id: i64, title: &str) -> Chat {
    Chat {
        id,
        r#type: tdlib_rs::enums::ChatType::Private(tdlib_rs::types::ChatTypePrivate {
            user_id: id,
        }),
        title: title.to_owned(),
        photo: None,
        accent_color_id: 0,
        background_custom_emoji_id: 0,
        upgraded_gift_colors: None,
        profile_accent_color_id: 0,
        profile_background_custom_emoji_id: 0,
        permissions: tdlib_rs::types::ChatPermissions {
            can_send_basic_messages: false,
            can_send_audios: false,
            can_send_documents: false,
            can_send_photos: false,
            can_send_videos: false,
            can_send_video_notes: false,
            can_send_voice_notes: false,
            can_send_polls: false,
            can_send_other_messages: false,
            can_add_link_previews: false,
            can_change_info: false,
            can_invite_users: false,
            can_pin_messages: false,
            can_create_topics: false,
        },
        last_message: None,
        positions: vec![],
        chat_lists: vec![],
        message_sender_id: None,
        block_list: None,
        has_protected_content: false,
        is_translatable: false,
        is_marked_as_unread: false,
        view_as_topics: false,
        has_scheduled_messages: false,
        can_be_deleted_only_for_self: false,
        can_be_deleted_for_all_users: false,
        can_be_reported: false,
        default_disable_notification: false,
        unread_count: 0,
        last_read_inbox_message_id: 0,
        last_read_outbox_message_id: 0,
        unread_mention_count: 0,
        unread_reaction_count: 0,
        notification_settings: tdlib_rs::types::ChatNotificationSettings {
            use_default_mute_for: false,
            mute_for: 0,
            use_default_sound: true,
            sound_id: 0,
            use_default_show_preview: true,
            show_preview: false,
            use_default_mute_stories: false,
            mute_stories: false,
            use_default_story_sound: true,
            story_sound_id: 0,
            use_default_show_story_poster: true,
            show_story_poster: false,
            use_default_disable_pinned_message_notifications: true,
            disable_pinned_message_notifications: false,
            use_default_disable_mention_notifications: true,
            disable_mention_notifications: false,
        },
        available_reactions: tdlib_rs::enums::ChatAvailableReactions::Some(
            tdlib_rs::types::ChatAvailableReactionsSome {
                reactions: vec![],
                max_reaction_count: 0,
            },
        ),
        message_auto_delete_time: 0,
        emoji_status: None,
        background: None,
        theme: None,
        action_bar: None,
        business_bot_manage_bar: None,
        video_chat: tdlib_rs::types::VideoChat {
            group_call_id: 0,
            has_participants: false,
            default_participant_id: None,
        },
        pending_join_requests: None,
        reply_markup_message_id: 0,
        draft_message: None,
        client_data: String::new(),
    }
}

pub fn make_stranger_action_bar() -> tdlib_rs::enums::ChatActionBar {
    tdlib_rs::enums::ChatActionBar::ReportAddBlock(tdlib_rs::types::ChatActionBarReportAddBlock {
        can_unarchive: false,
        account_info: None,
    })
}

pub fn make_verification_status(
    is_scam: bool,
    is_fake: bool,
) -> tdlib_rs::types::VerificationStatus {
    tdlib_rs::types::VerificationStatus {
        is_verified: false,
        is_scam,
        is_fake,
        bot_verification_icon_custom_emoji_id: 0,
    }
}

pub fn make_test_supergroup(id: i64, is_forum: bool) -> Supergroup {
    Supergroup {
        id,
        usernames: None,
        date: 0,
        status: tdlib_rs::enums::ChatMemberStatus::Member(
            tdlib_rs::types::ChatMemberStatusMember {
                member_until_date: 0,
            },
        ),
        member_count: 0,
        boost_level: 0,
        has_automatic_translation: false,
        has_linked_chat: false,
        has_location: false,
        sign_messages: false,
        show_message_sender: false,
        join_to_send_messages: false,
        join_by_request: false,
        is_slow_mode_enabled: false,
        is_channel: false,
        is_broadcast_group: false,
        is_forum,
        is_direct_messages_group: false,
        is_administered_direct_messages_group: false,
        verification_status: None,
        has_direct_messages_group: false,
        has_forum_tabs: false,
        restriction_info: None,
        paid_message_star_count: 0,
        active_story_state: None,
    }
}

pub fn make_test_forum_topic(topic_id: i32, unread_count: i32) -> ForumTopic {
    ForumTopic {
        info: tdlib_rs::types::ForumTopicInfo {
            chat_id: 0,
            forum_topic_id: topic_id,
            name: format!("Topic {topic_id}"),
            icon: tdlib_rs::types::ForumTopicIcon {
                color: 0,
                custom_emoji_id: 0,
            },
            creation_date: 0,
            creator_id: tdlib_rs::enums::MessageSender::User(tdlib_rs::types::MessageSenderUser {
                user_id: 0,
            }),
            is_general: false,
            is_outgoing: false,
            is_closed: false,
            is_hidden: false,
            is_name_implicit: false,
        },
        last_message: None,
        order: i64::from(topic_id),
        is_pinned: false,
        unread_count,
        last_read_inbox_message_id: 0,
        last_read_outbox_message_id: 0,
        unread_mention_count: 0,
        unread_reaction_count: 0,
        notification_settings: tdlib_rs::types::ChatNotificationSettings {
            use_default_mute_for: true,
            mute_for: 0,
            use_default_sound: true,
            sound_id: 0,
            use_default_show_preview: true,
            show_preview: false,
            use_default_mute_stories: true,
            mute_stories: false,
            use_default_story_sound: true,
            story_sound_id: 0,
            use_default_show_story_poster: true,
            show_story_poster: false,
            use_default_disable_pinned_message_notifications: true,
            disable_pinned_message_notifications: false,
            use_default_disable_mention_notifications: true,
            disable_mention_notifications: false,
        },
        draft_message: None,
    }
}

pub fn make_test_user(id: i64, first_name: &str) -> User {
    User {
        id,
        first_name: first_name.to_owned(),
        last_name: String::new(),
        usernames: None,
        phone_number: String::new(),
        status: tdlib_rs::enums::UserStatus::Empty,
        profile_photo: None,
        accent_color_id: 0,
        background_custom_emoji_id: 0,
        upgraded_gift_colors: None,
        profile_accent_color_id: 0,
        profile_background_custom_emoji_id: 0,
        emoji_status: None,
        is_contact: false,
        is_mutual_contact: false,
        is_close_friend: false,
        verification_status: None,
        is_premium: false,
        is_support: false,
        restriction_info: None,
        active_story_state: None,
        restricts_new_chats: false,
        paid_message_star_count: 0,
        have_access: true,
        r#type: tdlib_rs::enums::UserType::Regular,
        language_code: String::new(),
        added_to_attachment_menu: false,
    }
}

#[test]
fn upsert_and_get_chat() {
    let cache = TdLibCache::new();
    let chat = make_test_chat(42, "Test Chat");

    cache.upsert_chat(chat);

    let cached = cache.get_chat(42).expect("chat should be cached");
    assert_eq!(cached.id, 42);
    assert_eq!(cached.title, "Test Chat");
}

#[test]
fn upsert_replaces_existing_chat() {
    let cache = TdLibCache::new();
    cache.upsert_chat(make_test_chat(1, "Old"));
    cache.upsert_chat(make_test_chat(1, "New"));

    let cached = cache.get_chat(1).expect("chat should be cached");
    assert_eq!(cached.title, "New");
    assert_eq!(cache.chat_count(), 1);
}

#[test]
fn get_unknown_chat_returns_none() {
    let cache = TdLibCache::new();
    assert!(cache.get_chat(999).is_none());
}

#[test]
fn upsert_and_get_user() {
    let cache = TdLibCache::new();
    let user = make_test_user(7, "Alice");

    cache.upsert_user(user);

    let cached = cache.get_user(7).expect("user should be cached");
    assert_eq!(cached.first_name, "Alice");
}

#[test]
fn get_unknown_user_returns_none() {
    let cache = TdLibCache::new();
    assert!(cache.get_user(999).is_none());
}

#[test]
fn update_chat_last_message_modifies_cached_chat() {
    let cache = TdLibCache::new();
    cache.upsert_chat(make_test_chat(1, "Chat"));

    cache.update_chat_last_message(1, None, vec![]);

    let cached = cache.get_chat(1).expect("chat should be cached");
    assert!(cached.last_message.is_none());
    assert!(cached.positions.is_empty());
}

#[test]
fn cached_chat_stays_compact() {
    assert!(std::mem::size_of::<CachedChat>() <= 512);
}

#[test]
fn upsert_chat_keeps_what_readers_need_of_the_last_message() {
    let cache = TdLibCache::new();
    let mut chat = make_test_chat(1, "Chat");
    chat.last_message = Some(make_test_topic_message(77));
    cache.upsert_chat(chat);

    let last_message = cache.get_chat(1).unwrap().last_message.unwrap();

    assert_eq!(last_message.id, 77);
    assert_eq!(last_message.date, 1_700_000_000);
    assert!(!last_message.is_outgoing);
    assert_eq!(last_message.sender_user_id, Some(1));
    assert_eq!(last_message.preview.as_deref(), Some("test"));
}

#[test]
fn last_message_sent_on_behalf_of_a_chat_has_no_sender_user() {
    let cache = TdLibCache::new();
    let mut message = make_test_topic_message(77);
    message.sender_id =
        tdlib_rs::enums::MessageSender::Chat(tdlib_rs::types::MessageSenderChat { chat_id: 1 });
    let mut chat = make_test_chat(1, "Channel");
    chat.last_message = Some(message);
    cache.upsert_chat(chat);

    let last_message = cache.get_chat(1).unwrap().last_message.unwrap();

    assert_eq!(last_message.sender_user_id, None);
}

#[test]
fn update_chat_last_message_replaces_the_cached_last_message() {
    let cache = TdLibCache::new();
    cache.upsert_chat(make_test_chat(1, "Chat"));

    cache.update_chat_last_message(1, Some(make_test_topic_message(78)), vec![]);

    let last_message = cache.get_chat(1).unwrap().last_message.unwrap();
    assert_eq!(last_message.id, 78);
    assert_eq!(last_message.preview.as_deref(), Some("test"));
}

#[test]
fn update_chat_last_message_noop_for_unknown_chat() {
    let cache = TdLibCache::new();
    cache.update_chat_last_message(999, None, vec![]);
    assert!(cache.get_chat(999).is_none());
}

#[test]
fn update_chat_read_inbox_modifies_unread_count() {
    let cache = TdLibCache::new();
    cache.upsert_chat(make_test_chat(1, "Chat"));

    cache.update_chat_read_inbox(1, 5);

    let cached = cache.get_chat(1).expect("chat should be cached");
    assert_eq!(cached.unread_count, 5);
}

#[test]
fn update_chat_read_outbox_modifies_read_id() {
    let cache = TdLibCache::new();
    cache.upsert_chat(make_test_chat(1, "Chat"));

    cache.update_chat_read_outbox(1, 200);

    let cached = cache.get_chat(1).expect("chat should be cached");
    assert_eq!(cached.last_read_outbox_message_id, 200);
}

#[test]
fn update_chat_action_bar_sets_and_clears_the_bar() {
    let cache = TdLibCache::new();
    cache.upsert_chat(make_test_chat(1, "Ivan"));

    cache.update_chat_action_bar(1, Some(make_stranger_action_bar()));
    assert!(cache.get_chat(1).unwrap().has_report_add_block_bar);

    cache.update_chat_action_bar(1, None);
    assert!(!cache.get_chat(1).unwrap().has_report_add_block_bar);
}

#[test]
fn update_chat_action_bar_noop_for_unknown_chat() {
    let cache = TdLibCache::new();

    cache.update_chat_action_bar(999, Some(make_stranger_action_bar()));

    assert!(cache.get_chat(999).is_none());
}

#[test]
fn upsert_user_returns_the_replaced_user() {
    let cache = TdLibCache::new();

    assert!(cache.upsert_user(make_test_user(1, "Old")).is_none());
    let replaced = cache.upsert_user(make_test_user(1, "New"));

    assert_eq!(replaced.unwrap().first_name, "Old");
}

#[test]
fn update_user_status_modifies_cached_user() {
    let cache = TdLibCache::new();
    cache.upsert_user(make_test_user(7, "Alice"));

    cache.update_user_status(
        7,
        tdlib_rs::enums::UserStatus::Online(tdlib_rs::types::UserStatusOnline { expires: 9999 }),
    );

    let cached = cache.get_user(7).expect("user should be cached");
    assert!(matches!(
        cached.status,
        tdlib_rs::enums::UserStatus::Online(_)
    ));
}

#[test]
fn update_chat_position_replaces_existing() {
    let cache = TdLibCache::new();
    let mut chat = make_test_chat(1, "Chat");
    chat.positions.push(ChatPosition {
        list: tdlib_rs::enums::ChatList::Main,
        order: 100,
        is_pinned: false,
        source: None,
    });
    cache.upsert_chat(chat);

    cache.update_chat_position(
        1,
        ChatPosition {
            list: tdlib_rs::enums::ChatList::Main,
            order: 200,
            is_pinned: true,
            source: None,
        },
    );

    let cached = cache.get_chat(1).expect("chat should be cached");
    assert_eq!(cached.positions.len(), 1);
    assert_eq!(cached.positions[0].order, 200);
    assert!(cached.positions[0].is_pinned);
}

#[test]
fn update_chat_position_removes_on_zero_order() {
    let cache = TdLibCache::new();
    let mut chat = make_test_chat(1, "Chat");
    chat.positions.push(ChatPosition {
        list: tdlib_rs::enums::ChatList::Main,
        order: 100,
        is_pinned: false,
        source: None,
    });
    cache.upsert_chat(chat);

    cache.update_chat_position(
        1,
        ChatPosition {
            list: tdlib_rs::enums::ChatList::Main,
            order: 0,
            is_pinned: false,
            source: None,
        },
    );

    let cached = cache.get_chat(1).expect("chat should be cached");
    assert!(cached.positions.is_empty());
}

#[test]
fn upsert_and_get_supergroup() {
    let cache = TdLibCache::new();
    cache.upsert_supergroup(make_test_supergroup(101, true));

    let cached = cache
        .get_supergroup(101)
        .expect("supergroup should be cached");
    assert!(cached.is_forum);
}

#[test]
fn upsert_replaces_existing_supergroup() {
    let cache = TdLibCache::new();
    cache.upsert_supergroup(make_test_supergroup(1, false));
    cache.upsert_supergroup(make_test_supergroup(1, true));

    let cached = cache
        .get_supergroup(1)
        .expect("supergroup should be cached");
    assert!(cached.is_forum);
}

#[test]
fn get_unknown_supergroup_returns_none() {
    let cache = TdLibCache::new();
    assert!(cache.get_supergroup(999).is_none());
}

fn unread_topic_with_read_position(topic_id: i32, last_read: i64, last_msg: i64) -> ForumTopic {
    let mut topic = make_test_forum_topic(topic_id, 1);
    topic.last_read_inbox_message_id = last_read;
    topic.last_message = Some(make_test_topic_message(last_msg));
    topic
}

pub fn make_test_topic_message(id: i64) -> tdlib_rs::types::Message {
    use tdlib_rs::enums::{MessageContent, MessageSender};
    tdlib_rs::types::Message {
        id,
        sender_id: MessageSender::User(tdlib_rs::types::MessageSenderUser { user_id: 1 }),
        chat_id: 0,
        sending_state: None,
        scheduling_state: None,
        is_outgoing: false,
        is_pinned: false,
        is_from_offline: false,
        can_be_saved: true,
        has_timestamped_media: false,
        is_channel_post: false,
        is_paid_star_suggested_post: false,
        is_paid_ton_suggested_post: false,
        contains_unread_mention: false,
        date: 1_700_000_000,
        edit_date: 0,
        forward_info: None,
        import_info: None,
        interaction_info: None,
        unread_reactions: vec![],
        fact_check: None,
        suggested_post_info: None,
        reply_to: None,
        topic_id: None,
        self_destruct_type: None,
        self_destruct_in: 0.0,
        auto_delete_in: 0.0,
        via_bot_user_id: 0,
        sender_business_bot_user_id: 0,
        sender_boost_count: 0,
        paid_message_star_count: 0,
        author_signature: String::new(),
        media_album_id: 0,
        effect_id: 0,
        restriction_info: None,
        summary_language_code: String::new(),
        content: MessageContent::MessageText(tdlib_rs::types::MessageText {
            text: tdlib_rs::types::FormattedText {
                text: "test".to_owned(),
                entities: vec![],
            },
            link_preview: None,
            link_preview_options: None,
        }),
        reply_markup: None,
    }
}

#[test]
fn seed_counts_unread_topics() {
    let cache = TdLibCache::new();
    cache.seed_forum_topics(
        10,
        &[
            make_test_forum_topic(1, 3),
            make_test_forum_topic(2, 0),
            make_test_forum_topic(3, 1),
        ],
    );

    assert_eq!(cache.unread_forum_topic_count(10), Some(2));
}

#[test]
fn unseeded_chat_has_no_unread_topic_count() {
    let cache = TdLibCache::new();
    assert_eq!(cache.unread_forum_topic_count(10), None);
}

#[test]
fn seed_unread_topic_without_last_message_still_counts() {
    let mut topic = make_test_forum_topic(1, 5);
    topic.last_message = None;
    topic.last_read_inbox_message_id = 100;

    let cache = TdLibCache::new();
    cache.seed_forum_topics(10, &[topic]);

    assert_eq!(cache.unread_forum_topic_count(10), Some(1));
}

#[test]
fn apply_read_clears_topic_unread() {
    let cache = TdLibCache::new();
    cache.seed_forum_topics(10, &[unread_topic_with_read_position(1, 100, 150)]);
    assert_eq!(cache.unread_forum_topic_count(10), Some(1));

    cache.apply_forum_topic_read(10, 1, 150);

    assert_eq!(cache.unread_forum_topic_count(10), Some(0));
}

#[test]
fn apply_read_below_watermark_keeps_topic_unread() {
    let cache = TdLibCache::new();
    cache.seed_forum_topics(10, &[unread_topic_with_read_position(1, 100, 150)]);

    cache.apply_forum_topic_read(10, 1, 120);

    assert_eq!(cache.unread_forum_topic_count(10), Some(1));
}

#[test]
fn apply_read_never_regresses() {
    let cache = TdLibCache::new();
    cache.seed_forum_topics(10, &[unread_topic_with_read_position(1, 100, 150)]);

    cache.apply_forum_topic_read(10, 1, 150);
    // A lagging server push with an older read position must not resurrect
    // the optimistic local read.
    cache.apply_forum_topic_read(10, 1, 110);

    assert_eq!(cache.unread_forum_topic_count(10), Some(0));
}

#[test]
fn apply_read_ignored_for_unseeded_chat() {
    let cache = TdLibCache::new();
    cache.apply_forum_topic_read(10, 1, 150);

    assert_eq!(cache.unread_forum_topic_count(10), None);
}

#[test]
fn incoming_message_marks_read_topic_unread() {
    let cache = TdLibCache::new();
    cache.seed_forum_topics(10, &[make_test_forum_topic(1, 0)]);
    assert_eq!(cache.unread_forum_topic_count(10), Some(0));

    cache.note_incoming_topic_message(10, 1, 200);

    assert_eq!(cache.unread_forum_topic_count(10), Some(1));
}

#[test]
fn incoming_message_in_unknown_topic_counts_as_unread() {
    let cache = TdLibCache::new();
    cache.seed_forum_topics(10, &[make_test_forum_topic(1, 0)]);

    cache.note_incoming_topic_message(10, 99, 200);

    assert_eq!(cache.unread_forum_topic_count(10), Some(1));
}

#[test]
fn incoming_message_ignored_for_unseeded_chat() {
    let cache = TdLibCache::new();
    cache.note_incoming_topic_message(10, 1, 200);

    assert_eq!(cache.unread_forum_topic_count(10), None);
}

#[test]
fn reseed_replaces_previous_topic_state() {
    let cache = TdLibCache::new();
    cache.seed_forum_topics(
        10,
        &[make_test_forum_topic(1, 4), make_test_forum_topic(2, 1)],
    );
    assert_eq!(cache.unread_forum_topic_count(10), Some(2));

    // Topic 2 deleted, topic 1 read in the fresh snapshot.
    cache.seed_forum_topics(10, &[make_test_forum_topic(1, 0)]);

    assert_eq!(cache.unread_forum_topic_count(10), Some(0));
}

#[test]
fn clone_shares_underlying_data() {
    let cache = TdLibCache::new();
    let cache2 = cache.clone();

    cache.upsert_chat(make_test_chat(1, "Shared"));
    assert!(cache2.get_chat(1).is_some());
}

#[test]
fn user_name_formats_a_cached_user() {
    let cache = TdLibCache::new();
    cache.upsert_user(make_test_user(7, "Alice"));

    assert_eq!(cache.user_name(7).as_deref(), Some("Alice"));
}

#[test]
fn user_name_is_none_for_an_unknown_user() {
    assert_eq!(TdLibCache::new().user_name(7), None);
}

fn make_usernames(active: &[&str]) -> tdlib_rs::types::Usernames {
    tdlib_rs::types::Usernames {
        active_usernames: active.iter().map(|name| (*name).to_owned()).collect(),
        disabled_usernames: vec!["disabled".to_owned()],
        editable_username: String::new(),
        collectible_usernames: vec![],
    }
}

#[test]
fn cached_user_stays_compact() {
    assert!(std::mem::size_of::<CachedUser>() <= 128);
}

#[test]
fn cached_supergroup_stays_compact() {
    assert!(std::mem::size_of::<CachedSupergroup>() <= 64);
}

#[test]
fn upsert_user_keeps_what_readers_need() {
    let cache = TdLibCache::new();
    let mut user = make_test_user(7, "Alice");
    user.last_name = "Smith".to_owned();
    user.usernames = Some(make_usernames(&["alice", "alice_alt"]));
    user.status =
        tdlib_rs::enums::UserStatus::Offline(tdlib_rs::types::UserStatusOffline { was_online: 42 });
    user.verification_status = Some(make_verification_status(true, false));
    cache.upsert_user(user);

    let cached = cache.get_user(7).unwrap();

    assert_eq!(cached.last_name, "Smith");
    assert_eq!(cached.username.as_deref(), Some("alice"));
    assert!(matches!(
        cached.status,
        tdlib_rs::enums::UserStatus::Offline(ref offline) if offline.was_online == 42
    ));
    assert!(!cached.is_bot);
    assert!(cached.is_scam);
    assert!(!cached.is_fake);
}

#[test]
fn cached_user_without_active_usernames_has_no_username() {
    let mut user = make_test_user(7, "Alice");
    user.usernames = Some(make_usernames(&[]));

    assert_eq!(CachedUser::from(user).username, None);
}

#[test]
fn cached_user_tells_a_bot() {
    let mut user = make_test_user(7, "Helper");
    user.r#type = tdlib_rs::enums::UserType::Bot(Default::default());
    user.verification_status = Some(make_verification_status(false, true));

    let cached = CachedUser::from(user);

    assert!(cached.is_bot);
    assert!(cached.is_fake);
    assert!(!cached.is_scam);
}

#[test]
fn cached_user_display_name() {
    let mut user = make_test_user(7, "Alice");
    user.last_name = "Smith".to_owned();
    assert_eq!(CachedUser::from(user).display_name(), "Alice Smith");

    assert_eq!(
        CachedUser::from(make_test_user(8, "")).display_name(),
        "Deleted"
    );
}

#[test]
fn upsert_supergroup_keeps_what_readers_need() {
    let cache = TdLibCache::new();
    let mut supergroup = make_test_supergroup(101, true);
    supergroup.usernames = Some(make_usernames(&["news", "news_alt"]));
    supergroup.verification_status = Some(make_verification_status(false, true));
    cache.upsert_supergroup(supergroup);

    let cached = cache.get_supergroup(101).unwrap();

    assert!(cached.is_forum);
    assert_eq!(cached.username.as_deref(), Some("news"));
    assert!(!cached.is_scam);
    assert!(cached.is_fake);
}

#[test]
fn cached_supergroup_without_marks_or_username() {
    let cached = CachedSupergroup::from(make_test_supergroup(101, false));

    assert_eq!(cached.username, None);
    assert!(!cached.is_scam);
    assert!(!cached.is_fake);
}
