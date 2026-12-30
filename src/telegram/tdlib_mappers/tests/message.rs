use tdlib_rs::enums::MessageContent;

use crate::domain::message::{
    ForwardInfo, MessageLocation, MessageMedia, MessageSender, MessageStatus,
};
use crate::telegram::tdlib_mappers::{
    extract_forward_info, extract_message_media, extract_message_text, extract_reply_info,
    map_tdlib_message_to_domain,
};

use super::{make_formatted_text, make_test_file, make_test_message};

#[test]
fn normalize_preview_text_collapses_whitespace() {
    use crate::telegram::tdlib_mappers::message_content::normalize_preview_text;

    assert_eq!(
        normalize_preview_text("hello  world"),
        Some("hello world".to_owned())
    );
    assert_eq!(
        normalize_preview_text("  multiple   spaces  "),
        Some("multiple spaces".to_owned())
    );
}

#[test]
fn normalize_preview_text_returns_none_for_empty() {
    use crate::telegram::tdlib_mappers::message_content::normalize_preview_text;

    assert_eq!(normalize_preview_text(""), None);
    assert_eq!(normalize_preview_text("   "), None);
}

#[test]
fn extract_message_media_identifies_text_as_none() {
    let content = MessageContent::MessageText(tdlib_rs::types::MessageText {
        text: tdlib_rs::types::FormattedText {
            text: "Hello".to_owned(),
            entities: vec![],
        },
        link_preview: None,
        link_preview_options: None,
    });
    assert_eq!(extract_message_media(&content), MessageMedia::None);
}

#[test]
fn extract_message_media_identifies_photo() {
    let content = MessageContent::MessagePhoto(tdlib_rs::types::MessagePhoto {
        photo: tdlib_rs::types::Photo {
            minithumbnail: None,
            sizes: vec![],
            has_stickers: false,
        },
        caption: tdlib_rs::types::FormattedText {
            text: String::new(),
            entities: vec![],
        },
        show_caption_above_media: false,
        has_spoiler: false,
        is_secret: false,
    });
    assert_eq!(extract_message_media(&content), MessageMedia::Photo);
}

#[test]
fn extract_message_media_identifies_voice() {
    let content = MessageContent::MessageVoiceNote(tdlib_rs::types::MessageVoiceNote {
        voice_note: tdlib_rs::types::VoiceNote {
            duration: 10,
            waveform: String::new(),
            mime_type: "audio/ogg".to_owned(),
            speech_recognition_result: None,
            voice: tdlib_rs::types::File {
                id: 1,
                size: 1000,
                expected_size: 1000,
                local: tdlib_rs::types::LocalFile {
                    path: String::new(),
                    can_be_downloaded: false,
                    can_be_deleted: false,
                    is_downloading_active: false,
                    is_downloading_completed: false,
                    download_offset: 0,
                    downloaded_prefix_size: 0,
                    downloaded_size: 0,
                },
                remote: tdlib_rs::types::RemoteFile {
                    id: String::new(),
                    unique_id: String::new(),
                    is_uploading_active: false,
                    is_uploading_completed: false,
                    uploaded_size: 0,
                },
            },
        },
        caption: tdlib_rs::types::FormattedText {
            text: String::new(),
            entities: vec![],
        },
        is_listened: false,
    });
    assert_eq!(extract_message_media(&content), MessageMedia::Voice);
}

#[test]
fn extract_message_text_returns_text_from_message_text() {
    let content = MessageContent::MessageText(tdlib_rs::types::MessageText {
        text: tdlib_rs::types::FormattedText {
            text: "Hello, world!".to_owned(),
            entities: vec![],
        },
        link_preview: None,
        link_preview_options: None,
    });
    assert_eq!(extract_message_text(&content, |_| None), "Hello, world!");
}

#[test]
fn extract_message_text_returns_caption_from_photo() {
    let content = MessageContent::MessagePhoto(tdlib_rs::types::MessagePhoto {
        photo: tdlib_rs::types::Photo {
            minithumbnail: None,
            sizes: vec![],
            has_stickers: false,
        },
        caption: tdlib_rs::types::FormattedText {
            text: "Photo caption".to_owned(),
            entities: vec![],
        },
        show_caption_above_media: false,
        has_spoiler: false,
        is_secret: false,
    });
    assert_eq!(extract_message_text(&content, |_| None), "Photo caption");
}

#[test]
fn map_tdlib_message_to_domain_creates_correct_message() {
    let td_message = make_test_message(123, "Hello from TDLib", false);
    let message =
        map_tdlib_message_to_domain(&td_message, "John Doe".to_owned(), None, None, |_: i64| {
            None
        });

    assert_eq!(message.id, 123);
    assert_eq!(message.sender_name, "John Doe");
    assert_eq!(message.text, "Hello from TDLib");
    assert!(!message.is_outgoing);
    assert_eq!(message.media, MessageMedia::None);
}

#[test]
fn map_tdlib_message_to_domain_handles_outgoing() {
    let td_message = make_test_message(456, "My message", true);
    let message =
        map_tdlib_message_to_domain(&td_message, "Me".to_owned(), None, None, |_: i64| None);

    assert!(message.is_outgoing);
}

#[test]
fn message_tdlib_has_not_sent_yet_is_being_sent() {
    let mut td_message = make_test_message(456, "My message", true);
    td_message.sending_state = Some(tdlib_rs::enums::MessageSendingState::Pending(
        tdlib_rs::types::MessageSendingStatePending { sending_id: 0 },
    ));

    let message =
        map_tdlib_message_to_domain(&td_message, "Me".to_owned(), None, None, |_: i64| None);

    assert_eq!(message.status, MessageStatus::Sending);
}

#[test]
fn message_telegram_refused_is_not_sent() {
    let mut td_message = make_test_message(456, "My message", true);
    td_message.sending_state = Some(tdlib_rs::enums::MessageSendingState::Failed(
        tdlib_rs::types::MessageSendingStateFailed::default(),
    ));

    let message =
        map_tdlib_message_to_domain(&td_message, "Me".to_owned(), None, None, |_: i64| None);

    assert_eq!(message.status, MessageStatus::NotSent);
}

#[test]
fn sent_message_is_delivered() {
    let td_message = make_test_message(456, "My message", true);

    let message =
        map_tdlib_message_to_domain(&td_message, "Me".to_owned(), None, None, |_: i64| None);

    assert_eq!(message.status, MessageStatus::Delivered);
}

#[test]
fn map_tdlib_message_includes_file_info() {
    let mut td_msg = make_test_message(1, "", false);
    td_msg.content = MessageContent::MessageVoiceNote(tdlib_rs::types::MessageVoiceNote {
        voice_note: tdlib_rs::types::VoiceNote {
            duration: 3,
            waveform: String::new(),
            mime_type: "audio/ogg".to_owned(),
            speech_recognition_result: None,
            voice: make_test_file(7, "/tmp/v.ogg", true),
        },
        caption: tdlib_rs::types::FormattedText {
            text: String::new(),
            entities: vec![],
        },
        is_listened: false,
    });

    let msg = map_tdlib_message_to_domain(&td_msg, "User".to_owned(), None, None, |_: i64| None);
    assert_eq!(msg.media, MessageMedia::Voice);
    let fi = msg.file_info.expect("voice message should have file_info");
    assert_eq!(fi.file_id, 7);
    assert_eq!(fi.local_path, Some("/tmp/v.ogg".to_owned()));
}

// ── reaction count tests ──

#[test]
fn message_without_interaction_info_has_zero_reactions() {
    let td_msg = make_test_message(1, "Hello", false);
    let msg = map_tdlib_message_to_domain(&td_msg, "User".to_owned(), None, None, |_: i64| None);
    assert_eq!(msg.reaction_count, 0);
}

#[test]
fn message_with_reactions_sums_total_counts() {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.interaction_info = Some(tdlib_rs::types::MessageInteractionInfo {
        view_count: 0,
        forward_count: 0,
        reply_info: None,
        reactions: Some(tdlib_rs::types::MessageReactions {
            reactions: vec![
                tdlib_rs::types::MessageReaction {
                    r#type: tdlib_rs::enums::ReactionType::Emoji(
                        tdlib_rs::types::ReactionTypeEmoji {
                            emoji: "\u{1f44d}".to_owned(),
                        },
                    ),
                    total_count: 2,
                    is_chosen: false,
                    used_sender_id: None,
                    recent_sender_ids: vec![],
                },
                tdlib_rs::types::MessageReaction {
                    r#type: tdlib_rs::enums::ReactionType::Emoji(
                        tdlib_rs::types::ReactionTypeEmoji {
                            emoji: "\u{2764}".to_owned(),
                        },
                    ),
                    total_count: 1,
                    is_chosen: false,
                    used_sender_id: None,
                    recent_sender_ids: vec![],
                },
            ],
            are_tags: false,
            paid_reactors: vec![],
            can_get_added_reactions: false,
        }),
    });

    let msg = map_tdlib_message_to_domain(&td_msg, "User".to_owned(), None, None, |_: i64| None);
    assert_eq!(msg.reaction_count, 3);
}

// ── forward info extraction tests ──

#[test]
fn extract_forward_info_returns_none_when_no_forward() {
    let td_msg = make_test_message(1, "Hello", false);
    let result = extract_forward_info(&td_msg, |_| None, |_| None);
    assert!(result.is_none());
}

#[test]
fn extract_forward_info_from_user_origin() {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.forward_info = Some(tdlib_rs::types::MessageForwardInfo {
        origin: tdlib_rs::enums::MessageOrigin::User(tdlib_rs::types::MessageOriginUser {
            sender_user_id: 42,
        }),
        date: 0,
        source: None,
        public_service_announcement_type: String::new(),
    });

    let result = extract_forward_info(
        &td_msg,
        |uid| {
            if uid == 42 {
                Some("Alice".to_owned())
            } else {
                None
            }
        },
        |_| None,
    );

    let fwd = result.expect("should have forward_info");
    assert_eq!(fwd.sender_name, "Alice");
}

#[test]
fn extract_forward_info_from_hidden_user() {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.forward_info = Some(tdlib_rs::types::MessageForwardInfo {
        origin: tdlib_rs::enums::MessageOrigin::HiddenUser(
            tdlib_rs::types::MessageOriginHiddenUser {
                sender_name: "Hidden Person".to_owned(),
            },
        ),
        date: 0,
        source: None,
        public_service_announcement_type: String::new(),
    });

    let result = extract_forward_info(&td_msg, |_| None, |_| None);
    let fwd = result.expect("should have forward_info");
    assert_eq!(fwd.sender_name, "Hidden Person");
}

#[test]
fn extract_forward_info_from_channel_origin() {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.forward_info = Some(tdlib_rs::types::MessageForwardInfo {
        origin: tdlib_rs::enums::MessageOrigin::Channel(tdlib_rs::types::MessageOriginChannel {
            chat_id: 999,
            message_id: 1,
            author_signature: "fallback".to_owned(),
        }),
        date: 0,
        source: None,
        public_service_announcement_type: String::new(),
    });

    let result = extract_forward_info(
        &td_msg,
        |_| None,
        |cid| {
            if cid == 999 {
                Some("News Channel".to_owned())
            } else {
                None
            }
        },
    );

    let fwd = result.expect("should have forward_info");
    assert_eq!(fwd.sender_name, "News Channel");
}

#[test]
fn extract_forward_info_channel_falls_back_to_signature() {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.forward_info = Some(tdlib_rs::types::MessageForwardInfo {
        origin: tdlib_rs::enums::MessageOrigin::Channel(tdlib_rs::types::MessageOriginChannel {
            chat_id: 999,
            message_id: 1,
            author_signature: "Author Sig".to_owned(),
        }),
        date: 0,
        source: None,
        public_service_announcement_type: String::new(),
    });

    let result = extract_forward_info(&td_msg, |_| None, |_| None);
    let fwd = result.expect("should have forward_info");
    assert_eq!(fwd.sender_name, "Author Sig");
}

#[test]
fn extract_forward_info_from_chat_origin() {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.forward_info = Some(tdlib_rs::types::MessageForwardInfo {
        origin: tdlib_rs::enums::MessageOrigin::Chat(tdlib_rs::types::MessageOriginChat {
            sender_chat_id: 555,
            author_signature: "Sig".to_owned(),
        }),
        date: 0,
        source: None,
        public_service_announcement_type: String::new(),
    });

    let result = extract_forward_info(
        &td_msg,
        |_| None,
        |cid| {
            if cid == 555 {
                Some("Group Chat".to_owned())
            } else {
                None
            }
        },
    );

    let fwd = result.expect("should have forward_info");
    assert_eq!(fwd.sender_name, "Group Chat");
}

#[test]
fn extract_forward_info_chat_falls_back_to_signature() {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.forward_info = Some(tdlib_rs::types::MessageForwardInfo {
        origin: tdlib_rs::enums::MessageOrigin::Chat(tdlib_rs::types::MessageOriginChat {
            sender_chat_id: 555,
            author_signature: "Chat Sig".to_owned(),
        }),
        date: 0,
        source: None,
        public_service_announcement_type: String::new(),
    });

    let result = extract_forward_info(&td_msg, |_| None, |_| None);
    let fwd = result.expect("should have forward_info");
    assert_eq!(fwd.sender_name, "Chat Sig");
}

fn forwarded_from(origin: tdlib_rs::enums::MessageOrigin) -> ForwardInfo {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.forward_info = Some(tdlib_rs::types::MessageForwardInfo {
        origin,
        date: 0,
        source: None,
        public_service_announcement_type: String::new(),
    });
    extract_forward_info(&td_msg, |_| None, |_| None).expect("should have forward_info")
}

#[test]
fn original_sender_is_the_user_the_group_or_the_channel_of_the_origin() {
    use tdlib_rs::{enums::MessageOrigin, types};

    let user = forwarded_from(MessageOrigin::User(types::MessageOriginUser {
        sender_user_id: 42,
    }));
    let group = forwarded_from(MessageOrigin::Chat(types::MessageOriginChat {
        sender_chat_id: 555,
        author_signature: "Sig".to_owned(),
    }));
    let channel = forwarded_from(MessageOrigin::Channel(types::MessageOriginChannel {
        chat_id: 999,
        message_id: 1,
        author_signature: "Sig".to_owned(),
    }));

    assert_eq!(user.sender, Some(MessageSender::User(42)));
    assert_eq!(group.sender, Some(MessageSender::Chat(555)));
    assert_eq!(channel.sender, Some(MessageSender::Chat(999)));
}

#[test]
fn original_sender_with_a_hidden_account_is_known_by_name_only() {
    use tdlib_rs::{enums::MessageOrigin, types};

    let hidden = forwarded_from(MessageOrigin::HiddenUser(types::MessageOriginHiddenUser {
        sender_name: "Hidden Person".to_owned(),
    }));

    assert_eq!(hidden.sender, None);
    assert_eq!(hidden.sender_name, "Hidden Person");
}

// ── reply info extraction tests ──

const MY_USER_ID: i64 = 7;

fn make_reply_message(
    origin: Option<tdlib_rs::enums::MessageOrigin>,
    content: Option<MessageContent>,
    quote: Option<&str>,
) -> tdlib_rs::types::Message {
    let mut td_msg = make_test_message(2, "My answer", false);
    td_msg.reply_to = Some(tdlib_rs::enums::MessageReplyTo::Message(
        tdlib_rs::types::MessageReplyToMessage {
            chat_id: 100,
            message_id: 1,
            quote: quote.map(|text| tdlib_rs::types::TextQuote {
                text: make_formatted_text(text, vec![]),
                position: 0,
                is_manual: true,
            }),
            checklist_task_id: 0,
            origin,
            origin_send_date: 0,
            content,
        },
    ));
    td_msg
}

fn user_origin(user_id: i64) -> Option<tdlib_rs::enums::MessageOrigin> {
    Some(tdlib_rs::enums::MessageOrigin::User(
        tdlib_rs::types::MessageOriginUser {
            sender_user_id: user_id,
        },
    ))
}

fn text_content(text: &str) -> Option<MessageContent> {
    Some(make_test_message(1, text, false).content)
}

fn resolve_alice(user_id: i64) -> Option<String> {
    (user_id == 42).then(|| "Alice".to_owned())
}

#[test]
fn extract_reply_info_returns_none_when_no_reply() {
    let td_msg = make_test_message(1, "Hello", false);
    let result = extract_reply_info(&td_msg, |_| None, |_| None, Some(MY_USER_ID));
    assert!(result.is_none());
}

#[test]
fn extract_reply_info_ignores_story_replies() {
    let mut td_msg = make_test_message(1, "Nice story", false);
    td_msg.reply_to = Some(tdlib_rs::enums::MessageReplyTo::Story(
        tdlib_rs::types::MessageReplyToStory {
            story_poster_chat_id: 100,
            story_id: 5,
        },
    ));

    let result = extract_reply_info(&td_msg, |_| None, |_| None, Some(MY_USER_ID));
    assert!(result.is_none());
}

#[test]
fn extract_reply_info_from_user_origin() {
    let td_msg = make_reply_message(user_origin(42), text_content("Original"), None);

    let reply = extract_reply_info(&td_msg, resolve_alice, |_| None, Some(MY_USER_ID))
        .expect("should have reply_info");

    assert_eq!(reply.sender_name, "Alice");
    assert_eq!(reply.text, "Original");
    assert!(!reply.is_outgoing);
}

#[test]
fn extract_reply_info_unresolved_user_falls_back_to_id() {
    let td_msg = make_reply_message(user_origin(43), text_content("Original"), None);

    let reply = extract_reply_info(&td_msg, resolve_alice, |_| None, Some(MY_USER_ID))
        .expect("should have reply_info");

    assert_eq!(reply.sender_name, "User#43");
    assert!(!reply.is_outgoing);
}

#[test]
fn extract_reply_info_to_own_message_shows_you() {
    let td_msg = make_reply_message(user_origin(MY_USER_ID), text_content("Mine"), None);

    let reply = extract_reply_info(
        &td_msg,
        |_| Some("My Full Name".to_owned()),
        |_| None,
        Some(MY_USER_ID),
    )
    .expect("should have reply_info");

    assert_eq!(reply.sender_name, "You");
    assert!(reply.is_outgoing);
}

#[test]
fn extract_reply_info_without_my_user_id_never_shows_you() {
    let td_msg = make_reply_message(user_origin(MY_USER_ID), text_content("Mine"), None);

    let reply =
        extract_reply_info(&td_msg, |_| None, |_| None, None).expect("should have reply_info");

    assert_eq!(reply.sender_name, format!("User#{MY_USER_ID}"));
    assert!(!reply.is_outgoing);
}

#[test]
fn extract_reply_info_from_chat_origin() {
    let origin = Some(tdlib_rs::enums::MessageOrigin::Chat(
        tdlib_rs::types::MessageOriginChat {
            sender_chat_id: 555,
            author_signature: "Sig".to_owned(),
        },
    ));
    let td_msg = make_reply_message(origin, text_content("Announcement"), None);

    let resolved = extract_reply_info(
        &td_msg,
        |_| None,
        |cid| (cid == 555).then(|| "Group Chat".to_owned()),
        Some(MY_USER_ID),
    )
    .expect("should have reply_info");
    let unresolved = extract_reply_info(&td_msg, |_| None, |_| None, Some(MY_USER_ID))
        .expect("should have reply_info");

    assert_eq!(resolved.sender_name, "Group Chat");
    assert_eq!(unresolved.sender_name, "Sig");
    assert!(!resolved.is_outgoing);
}

#[test]
fn extract_reply_info_from_channel_origin() {
    let origin = Some(tdlib_rs::enums::MessageOrigin::Channel(
        tdlib_rs::types::MessageOriginChannel {
            chat_id: 999,
            message_id: 1,
            author_signature: "Author Sig".to_owned(),
        },
    ));
    let td_msg = make_reply_message(origin, text_content("Post"), None);

    let resolved = extract_reply_info(
        &td_msg,
        |_| None,
        |cid| (cid == 999).then(|| "News Channel".to_owned()),
        Some(MY_USER_ID),
    )
    .expect("should have reply_info");
    let unresolved = extract_reply_info(&td_msg, |_| None, |_| None, Some(MY_USER_ID))
        .expect("should have reply_info");

    assert_eq!(resolved.sender_name, "News Channel");
    assert_eq!(unresolved.sender_name, "Author Sig");
    assert!(!resolved.is_outgoing);
}

#[test]
fn extract_reply_info_from_hidden_user_origin() {
    let origin = Some(tdlib_rs::enums::MessageOrigin::HiddenUser(
        tdlib_rs::types::MessageOriginHiddenUser {
            sender_name: "Hidden Person".to_owned(),
        },
    ));
    let td_msg = make_reply_message(origin, text_content("Secret"), None);

    let reply = extract_reply_info(&td_msg, |_| None, |_| None, Some(MY_USER_ID))
        .expect("should have reply_info");

    assert_eq!(reply.sender_name, "Hidden Person");
    assert!(!reply.is_outgoing);
}

#[test]
fn extract_reply_info_without_origin_has_empty_sender() {
    let td_msg = make_reply_message(None, None, None);

    let reply = extract_reply_info(&td_msg, |_| None, |_| None, Some(MY_USER_ID))
        .expect("should have reply_info");

    assert_eq!(reply.sender_name, "");
    assert_eq!(reply.text, "");
    assert!(!reply.is_outgoing);
}

#[test]
fn extract_reply_info_falls_back_to_quote_without_content() {
    let td_msg = make_reply_message(user_origin(42), None, Some("quoted part"));

    let reply = extract_reply_info(&td_msg, resolve_alice, |_| None, Some(MY_USER_ID))
        .expect("should have reply_info");

    assert_eq!(reply.text, "quoted part");
}

#[test]
fn extract_reply_info_prefers_content_over_quote() {
    let td_msg = make_reply_message(
        user_origin(42),
        text_content("full original"),
        Some("quoted part"),
    );

    let reply = extract_reply_info(&td_msg, resolve_alice, |_| None, Some(MY_USER_ID))
        .expect("should have reply_info");

    assert_eq!(reply.text, "full original");
}

// ── service message tests ──

#[test]
fn service_message_chat_add_members_displays_text() {
    let content = MessageContent::MessageChatAddMembers(tdlib_rs::types::MessageChatAddMembers {
        member_user_ids: vec![1, 2],
    });
    assert_eq!(extract_message_media(&content), MessageMedia::None);
    assert_eq!(
        extract_message_text(&content, |_| None),
        "added User#1, User#2"
    );
}

#[test]
fn service_message_chat_change_title_displays_text() {
    let content = MessageContent::MessageChatChangeTitle(tdlib_rs::types::MessageChatChangeTitle {
        title: "New Title".to_owned(),
    });
    assert_eq!(extract_message_media(&content), MessageMedia::None);
    assert_eq!(
        extract_message_text(&content, |_| None),
        "changed title to \"New Title\""
    );
}

#[test]
fn service_message_chat_change_photo_displays_text() {
    let content = MessageContent::MessageChatChangePhoto(tdlib_rs::types::MessageChatChangePhoto {
        photo: tdlib_rs::types::ChatPhoto {
            id: 0,
            added_date: 0,
            minithumbnail: None,
            sizes: vec![],
            animation: None,
            small_animation: None,
            sticker: None,
        },
    });
    assert_eq!(extract_message_media(&content), MessageMedia::None);
    assert_eq!(
        extract_message_text(&content, |_| None),
        "changed group photo"
    );
}

#[test]
fn service_message_join_by_link_displays_text() {
    let content = MessageContent::MessageChatJoinByLink;
    assert_eq!(extract_message_media(&content), MessageMedia::None);
    assert_eq!(extract_message_text(&content, |_| None), "joined via link");
}

#[test]
fn service_message_pin_displays_text() {
    let content =
        MessageContent::MessagePinMessage(tdlib_rs::types::MessagePinMessage { message_id: 42 });
    assert_eq!(extract_message_media(&content), MessageMedia::None);
    assert_eq!(extract_message_text(&content, |_| None), "pinned a message");
}

#[test]
fn service_message_delete_photo_displays_text() {
    let content = MessageContent::MessageChatDeletePhoto;
    assert_eq!(extract_message_media(&content), MessageMedia::None);
    assert_eq!(
        extract_message_text(&content, |_| None),
        "removed group photo"
    );
}

#[test]
fn service_message_screenshot_taken_displays_text() {
    let content = MessageContent::MessageScreenshotTaken;
    assert_eq!(extract_message_media(&content), MessageMedia::None);
    assert_eq!(
        extract_message_text(&content, |_| None),
        "took a screenshot"
    );
}

#[test]
fn service_message_mapped_to_domain_shows_text_not_media() {
    let mut td_msg = make_test_message(1, "", false);
    td_msg.content =
        MessageContent::MessageChatAddMembers(tdlib_rs::types::MessageChatAddMembers {
            member_user_ids: vec![2],
        });

    let msg = map_tdlib_message_to_domain(&td_msg, "User".to_owned(), None, None, |_: i64| None);
    assert_eq!(msg.media, MessageMedia::None);
    assert_eq!(msg.text, "added User#2");
    assert_eq!(msg.display_content(), "added User#2");
    assert!(msg.is_service);
}

#[test]
fn service_message_sender_adding_self_reads_as_joined() {
    let mut td_msg = make_test_message(1, "", false);
    td_msg.content =
        MessageContent::MessageChatAddMembers(tdlib_rs::types::MessageChatAddMembers {
            member_user_ids: vec![1],
        });

    let msg = map_tdlib_message_to_domain(&td_msg, "Paul".to_owned(), None, None, |_: i64| {
        Some("Paul".to_owned())
    });
    assert_eq!(msg.text, "joined the group");
    assert!(msg.is_service);
}

#[test]
fn service_message_sender_removing_self_reads_as_left() {
    let mut td_msg = make_test_message(1, "", false);
    td_msg.content =
        MessageContent::MessageChatDeleteMember(tdlib_rs::types::MessageChatDeleteMember {
            user_id: 1,
        });

    let msg = map_tdlib_message_to_domain(&td_msg, "Paul".to_owned(), None, None, |_: i64| {
        Some("Paul".to_owned())
    });
    assert_eq!(msg.text, "left the group");
    assert!(msg.is_service);
}

#[test]
fn service_message_sender_adding_self_and_others_keeps_added_wording() {
    let mut td_msg = make_test_message(1, "", false);
    td_msg.content =
        MessageContent::MessageChatAddMembers(tdlib_rs::types::MessageChatAddMembers {
            member_user_ids: vec![1, 2],
        });

    let msg = map_tdlib_message_to_domain(&td_msg, "User".to_owned(), None, None, |_: i64| None);
    assert_eq!(msg.text, "added User#1, User#2");
}

#[test]
fn service_message_sender_removing_other_keeps_removed_wording() {
    let mut td_msg = make_test_message(1, "", false);
    td_msg.content =
        MessageContent::MessageChatDeleteMember(tdlib_rs::types::MessageChatDeleteMember {
            user_id: 2,
        });

    let msg = map_tdlib_message_to_domain(&td_msg, "User".to_owned(), None, None, |_: i64| None);
    assert_eq!(msg.text, "removed User#2");
}

#[test]
fn service_message_add_members_resolves_names() {
    let content = MessageContent::MessageChatAddMembers(tdlib_rs::types::MessageChatAddMembers {
        member_user_ids: vec![10, 20],
    });
    let text = extract_message_text(&content, |id| match id {
        10 => Some("Alice".to_owned()),
        20 => Some("Bob".to_owned()),
        _ => None,
    });
    assert_eq!(text, "added Alice, Bob");
}

#[test]
fn service_message_delete_member_resolves_name() {
    let content =
        MessageContent::MessageChatDeleteMember(tdlib_rs::types::MessageChatDeleteMember {
            user_id: 42,
        });
    let text = extract_message_text(&content, |id| {
        if id == 42 {
            Some("Charlie".to_owned())
        } else {
            None
        }
    });
    assert_eq!(text, "removed Charlie");
}

#[test]
fn sender_is_the_user_or_the_chat_tdlib_names() {
    use crate::domain::message::MessageSender;

    let from_user = make_test_message(1, "hi", false);
    let mut from_chat = make_test_message(2, "post", false);
    from_chat.sender_id =
        tdlib_rs::enums::MessageSender::Chat(tdlib_rs::types::MessageSenderChat { chat_id: -100 });

    let map = |msg| map_tdlib_message_to_domain(msg, String::new(), None, None, |_: i64| None);

    assert_eq!(map(&from_user).sender, Some(MessageSender::User(1)));
    assert_eq!(map(&from_chat).sender, Some(MessageSender::Chat(-100)));
}

// ── where a reply and a forward point ──

fn forwarded_message(
    origin: tdlib_rs::enums::MessageOrigin,
    source: Option<tdlib_rs::types::ForwardSource>,
) -> tdlib_rs::types::Message {
    let mut td_msg = make_test_message(1, "Hello", false);
    td_msg.forward_info = Some(tdlib_rs::types::MessageForwardInfo {
        origin,
        date: 0,
        source,
        public_service_announcement_type: String::new(),
    });
    td_msg
}

fn forward_source(chat_id: i64, message_id: i64) -> Option<tdlib_rs::types::ForwardSource> {
    Some(tdlib_rs::types::ForwardSource {
        chat_id,
        message_id,
        ..Default::default()
    })
}

fn channel_origin(chat_id: i64, message_id: i64) -> tdlib_rs::enums::MessageOrigin {
    tdlib_rs::enums::MessageOrigin::Channel(tdlib_rs::types::MessageOriginChannel {
        chat_id,
        message_id,
        author_signature: String::new(),
    })
}

fn hidden_user_origin() -> tdlib_rs::enums::MessageOrigin {
    tdlib_rs::enums::MessageOrigin::HiddenUser(tdlib_rs::types::MessageOriginHiddenUser {
        sender_name: "Hidden".to_owned(),
    })
}

fn location(chat_id: i64, message_id: i64) -> Option<MessageLocation> {
    Some(MessageLocation {
        chat_id,
        message_id,
    })
}

#[test]
fn a_reply_points_at_the_message_it_answers() {
    let td_msg = make_reply_message(None, None, None);

    let reply = extract_reply_info(&td_msg, |_| None, |_| None, None).unwrap();

    assert_eq!(reply.target, location(100, 1));
}

#[test]
fn a_reply_to_a_message_in_an_unknown_chat_points_nowhere() {
    let mut td_msg = make_reply_message(user_origin(42), text_content("Hi"), None);
    if let Some(tdlib_rs::enums::MessageReplyTo::Message(info)) = td_msg.reply_to.as_mut() {
        info.chat_id = 0;
        info.message_id = 0;
    }

    let reply = extract_reply_info(&td_msg, |_| None, |_| None, None).unwrap();

    assert_eq!(reply.target, None);
}

#[test]
fn a_forwarded_channel_post_points_at_the_post() {
    let td_msg = forwarded_message(channel_origin(999, 5), None);

    let forward = extract_forward_info(&td_msg, |_| None, |_| None).unwrap();

    assert_eq!(forward.origin, location(999, 5));
}

#[test]
fn a_forward_from_a_user_points_nowhere() {
    let td_msg = forwarded_message(hidden_user_origin(), None);

    let forward = extract_forward_info(&td_msg, |_| None, |_| None).unwrap();

    assert_eq!(forward.origin, None);
}

#[test]
fn a_forward_from_a_user_points_at_the_source_tdlib_names() {
    let td_msg = forwarded_message(hidden_user_origin(), forward_source(77, 9));

    let forward = extract_forward_info(&td_msg, |_| None, |_| None).unwrap();

    assert_eq!(forward.origin, location(77, 9));
}

#[test]
fn an_unknown_forward_source_points_nowhere() {
    let td_msg = forwarded_message(hidden_user_origin(), forward_source(0, 0));

    let forward = extract_forward_info(&td_msg, |_| None, |_| None).unwrap();

    assert_eq!(forward.origin, None);
}

#[test]
fn a_forwarded_channel_post_points_at_the_post_rather_than_at_its_source() {
    let td_msg = forwarded_message(channel_origin(999, 5), forward_source(77, 9));

    let forward = extract_forward_info(&td_msg, |_| None, |_| None).unwrap();

    assert_eq!(forward.origin, location(999, 5));
}
