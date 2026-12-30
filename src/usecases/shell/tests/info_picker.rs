use super::*;
use crate::{
    domain::{
        chat::ChatType,
        chat_info_state::{tests::sample_chat_info, ChatInfoPopupState, ChatInfoSubject},
        info_picker_state::InfoPickerEntry,
        message::{ForwardInfo, LinkTarget, MessageSender, TextLink},
    },
    usecases::background::CHAT_INFO_NOT_FOUND,
};

const SENDER: MessageSender = MessageSender::User(7);

fn message_from(sender: MessageSender, mentions: &[&str]) -> Message {
    let mut msg = message(10, "text");
    msg.sender = Some(sender);
    msg.sender_name = "Bob".to_owned();
    msg.links = mentions
        .iter()
        .enumerate()
        .map(|(offset, username)| TextLink {
            offset,
            length: 1,
            target: LinkTarget::Mention((*username).to_owned()),
        })
        .collect();
    msg
}

/// Chat 1 is open on a message Bob forwarded from Carol, and `I` was pressed.
fn orchestrator_after_i_on_a_forward(
    original_sender: Option<MessageSender>,
    mentions: &[&str],
) -> TestOrchestrator {
    let mut msg = message_from(SENDER, mentions);
    msg.forward_info = Some(ForwardInfo {
        sender_name: "Carol".to_owned(),
        sender: original_sender,
        origin: None,
    });
    let mut o = orchestrator_with_open_chat(vec![chat(1, "Group")], 1, vec![msg]);
    press(&mut o, "I");
    o
}

fn press(o: &mut TestOrchestrator, key: &str) {
    o.handle_event(AppEvent::InputKey(KeyInput::new(key, false)))
        .unwrap();
}

fn chat_info_loaded(
    o: &mut TestOrchestrator,
    subject: ChatInfoSubject,
    result: Result<crate::domain::chat_info_state::ChatInfo, BackgroundError>,
) {
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::ChatInfoLoaded { subject, result },
    ]))
    .unwrap();
}

fn mention(username: &str) -> ChatInfoSubject {
    ChatInfoSubject::Mention(username.to_owned())
}

/// Chat 1 is open on a message of Bob with these mentions, and `I` was pressed.
fn orchestrator_after_i(mentions: &[&str]) -> TestOrchestrator {
    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Group")],
        1,
        vec![message_from(SENDER, mentions)],
    );
    press(&mut o, "I");
    o
}

fn loading_subject(o: &TestOrchestrator) -> Option<ChatInfoSubject> {
    o.state().chat_info_popup()?.subject().cloned()
}

// ── I on a message ──

#[test]
fn i_on_a_message_without_mentions_opens_the_popup_about_its_sender() {
    let o = orchestrator_after_i(&[]);

    assert_eq!(loading_subject(&o), Some(ChatInfoSubject::User(7)));
    assert_eq!(o.state().chat_info_popup().unwrap().title(), "Bob");
    assert!(o.state().info_picker().is_none());
    assert!(o.state().message_info_popup().is_none());
    assert_eq!(
        o.dispatcher.last_chat_info_query().unwrap().subject,
        ChatInfoSubject::User(7)
    );
}

#[test]
fn i_on_a_message_sent_by_a_chat_opens_the_popup_about_that_chat() {
    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Group")],
        1,
        vec![message_from(MessageSender::Chat(-100), &[])],
    );

    press(&mut o, "I");

    assert_eq!(loading_subject(&o), Some(ChatInfoSubject::Chat(-100)));
}

#[test]
fn i_on_a_message_with_unknown_sender_does_nothing() {
    let mut msg = message(10, "text");
    msg.sender = None;
    let mut o = orchestrator_with_open_chat(vec![chat(1, "Group")], 1, vec![msg]);

    press(&mut o, "I");

    assert!(o.state().chat_info_popup().is_none());
    assert!(o.state().info_picker().is_none());
}

#[test]
fn i_on_a_message_with_a_mention_shows_the_info_picker() {
    let o = orchestrator_after_i(&["alice", "bob"]);

    let picker = o.state().info_picker().expect("info picker is open");
    assert_eq!(
        picker.entries(),
        [
            InfoPickerEntry::Subject {
                label: "Bob".to_owned(),
                subject: ChatInfoSubject::User(7),
            },
            InfoPickerEntry::Subject {
                label: "@alice".to_owned(),
                subject: mention("alice"),
            },
            InfoPickerEntry::Subject {
                label: "@bob".to_owned(),
                subject: mention("bob"),
            },
        ]
    );
    assert_eq!(picker.selected_index(), Some(0));
    assert!(o.state().chat_info_popup().is_none());
    assert!(o.dispatcher.last_chat_info_query().is_none());
}

#[test]
fn i_on_a_forwarded_message_shows_the_info_picker_on_the_sender() {
    let o = orchestrator_after_i_on_a_forward(Some(MessageSender::User(8)), &[]);

    let picker = o.state().info_picker().expect("info picker is open");
    assert_eq!(picker.entries().len(), 2);
    assert_eq!(picker.selected_index(), Some(0));
    assert!(o.state().chat_info_popup().is_none());
    assert!(o.dispatcher.last_chat_info_query().is_none());
}

#[test]
fn i_on_a_message_forwarded_from_a_hidden_account_shows_the_info_picker() {
    let o = orchestrator_after_i_on_a_forward(None, &[]);

    assert_eq!(o.state().info_picker().unwrap().entries().len(), 2);
    assert!(o.state().chat_info_popup().is_none());
}

#[test]
fn i_on_a_message_forwarded_from_its_own_sender_opens_the_popup_at_once() {
    let o = orchestrator_after_i_on_a_forward(Some(SENDER), &[]);

    assert!(o.state().info_picker().is_none());
    assert_eq!(loading_subject(&o), Some(ChatInfoSubject::User(7)));
    assert_eq!(o.state().chat_info_popup().unwrap().title(), "Bob");
}

#[test]
fn i_closes_the_popup_opened_from_a_message() {
    let mut o = orchestrator_after_i(&[]);

    press(&mut o, "I");

    assert!(o.state().chat_info_popup().is_none());
}

// ── I without a selected message ──

fn assert_popup_about_chat(o: &TestOrchestrator, chat_id: i64, title: &str) {
    assert_eq!(loading_subject(o), Some(ChatInfoSubject::Chat(chat_id)));
    assert_eq!(o.state().chat_info_popup().unwrap().title(), title);
    assert!(o.state().info_picker().is_none());
    assert_eq!(
        o.dispatcher.last_chat_info_query().unwrap().subject,
        ChatInfoSubject::Chat(chat_id)
    );
}

#[test]
fn i_in_an_empty_private_chat_opens_the_popup_about_that_chat() {
    let mut o = orchestrator_with_open_chat(vec![chat(1, "Alice")], 1, vec![]);

    press(&mut o, "I");

    assert_popup_about_chat(&o, 1, "Alice");
}

#[test]
fn i_in_an_empty_group_or_channel_opens_the_popup_about_that_chat() {
    for (chat_type, title) in [(ChatType::Group, "Group"), (ChatType::Channel, "Channel")] {
        let mut summary = chat(-100, title);
        summary.chat_type = chat_type;
        let mut o = orchestrator_with_open_chat(vec![summary], -100, vec![]);

        press(&mut o, "I");

        assert_popup_about_chat(&o, -100, title);
    }
}

#[test]
fn i_in_an_empty_topic_opens_the_popup_about_the_forum() {
    let mut o = orchestrator_with_chats(vec![forum_chat(100, "Topics")]);
    press(&mut o, "enter");
    inject_forum_topics(&mut o, 100, vec![topic(100, 7, "Backend", 1000)]);
    press(&mut o, "enter");
    inject_messages(&mut o, 100, vec![]);

    press(&mut o, "I");

    assert_popup_about_chat(&o, 100, "Topics");
}

#[test]
fn i_while_messages_are_loading_opens_the_popup_about_the_open_chat() {
    let mut o = orchestrator_with_chats(vec![chat(1, "Alice")]);
    press(&mut o, "enter");

    press(&mut o, "I");

    assert_popup_about_chat(&o, 1, "Alice");
}

#[test]
fn i_after_messages_failed_to_load_opens_the_popup_about_the_open_chat() {
    let mut o = orchestrator_with_chats(vec![chat(1, "Alice")]);
    press(&mut o, "enter");
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::MessagesLoaded {
            chat_id: 1,
            topic_id: None,
            result: Err(BackgroundError::new("MESSAGES_UNAVAILABLE")),
        },
    ]))
    .unwrap();

    press(&mut o, "I");

    assert_popup_about_chat(&o, 1, "Alice");
}

#[test]
fn i_after_a_failed_load_over_cached_messages_opens_the_popup_about_the_open_chat() {
    let cache = StubCacheSource::with_messages(vec![(1, vec![message_from(SENDER, &[])])]);
    let mut o = make_orchestrator_with_cache(vec![chat(1, "Alice")], cache);
    press(&mut o, "enter");
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::MessagesLoaded {
            chat_id: 1,
            topic_id: None,
            result: Err(BackgroundError::new("MESSAGES_UNAVAILABLE")),
        },
    ]))
    .unwrap();

    press(&mut o, "I");

    assert_popup_about_chat(&o, 1, "Alice");
}

// ── info picker ──

#[test]
fn picker_enter_opens_the_popup_about_the_sender() {
    let mut o = orchestrator_after_i(&["alice"]);

    press(&mut o, "enter");

    assert!(o.state().info_picker().is_none());
    assert_eq!(loading_subject(&o), Some(ChatInfoSubject::User(7)));
}

#[test]
fn picker_i_opens_the_popup_about_the_selected_mention() {
    let mut o = orchestrator_after_i(&["alice"]);

    press(&mut o, "j");
    press(&mut o, "I");

    assert!(o.state().info_picker().is_none());
    assert_eq!(loading_subject(&o), Some(mention("alice")));
    assert_eq!(o.state().chat_info_popup().unwrap().title(), "@alice");
    assert_eq!(
        o.dispatcher.last_chat_info_query().unwrap().subject,
        mention("alice")
    );
    assert!(o.state().active_notification().is_none());
    assert!(o.dispatcher.dispatched_mentions().is_empty());
}

#[test]
fn picker_opens_the_popup_about_the_original_sender_under_their_name() {
    for (original_sender, subject) in [
        (MessageSender::User(8), ChatInfoSubject::User(8)),
        (MessageSender::Chat(-100), ChatInfoSubject::Chat(-100)),
    ] {
        let mut o = orchestrator_after_i_on_a_forward(Some(original_sender), &["alice"]);

        press(&mut o, "j");
        press(&mut o, "enter");

        assert!(o.state().info_picker().is_none());
        assert_eq!(loading_subject(&o), Some(subject.clone()));
        assert_eq!(o.state().chat_info_popup().unwrap().title(), "Carol");
        assert_eq!(
            o.dispatcher.last_chat_info_query().unwrap().subject,
            subject
        );
    }
}

#[test]
fn picker_lists_mentions_after_the_original_sender() {
    let mut o = orchestrator_after_i_on_a_forward(Some(MessageSender::User(8)), &["alice"]);

    press(&mut o, "j");
    press(&mut o, "j");
    press(&mut o, "enter");

    assert_eq!(loading_subject(&o), Some(mention("alice")));
}

#[test]
fn picker_stays_open_on_a_hidden_original_sender_and_says_why() {
    for key in ["enter", "I"] {
        let mut o = orchestrator_after_i_on_a_forward(None, &[]);

        press(&mut o, "j");
        press(&mut o, key);

        assert_eq!(
            o.state().info_picker().unwrap().selected_index(),
            Some(1),
            "key {key}"
        );
        assert!(o.state().chat_info_popup().is_none(), "key {key}");
        assert!(o.dispatcher.last_chat_info_query().is_none(), "key {key}");
        assert_eq!(
            o.state().active_notification(),
            Some("Carol hides their account in forwards"),
            "key {key}"
        );
    }
}

#[test]
fn picker_k_moves_the_selection_back() {
    let mut o = orchestrator_after_i(&["alice"]);

    press(&mut o, "j");
    press(&mut o, "k");

    assert_eq!(o.state().info_picker().unwrap().selected_index(), Some(0));
}

#[test]
fn picker_q_and_esc_close_without_opening() {
    for key in ["q", "esc"] {
        let mut o = orchestrator_after_i(&["alice"]);

        press(&mut o, key);

        assert!(o.state().info_picker().is_none(), "key {key}");
        assert!(o.state().chat_info_popup().is_none(), "key {key}");
        assert!(o.state().is_running(), "key {key}");
        assert!(o.state().open_chat().is_open(), "key {key}");
    }
}

// ── answers ──

#[test]
fn loaded_info_replaces_the_loading_popup() {
    let mut o = orchestrator_after_i(&[]);

    chat_info_loaded(
        &mut o,
        ChatInfoSubject::User(7),
        Ok(sample_chat_info("Bob Smith")),
    );

    assert_eq!(o.state().chat_info_popup().unwrap().title(), "Bob Smith");
    assert_eq!(loading_subject(&o), None);
}

#[test]
fn unoccupied_mention_closes_the_popup_with_a_notification() {
    let mut o = orchestrator_after_i(&["alice"]);
    press(&mut o, "j");
    press(&mut o, "enter");

    chat_info_loaded(
        &mut o,
        mention("alice"),
        Err(BackgroundError::new(CHAT_INFO_NOT_FOUND)),
    );

    assert!(o.state().chat_info_popup().is_none());
    assert_eq!(o.state().active_notification(), Some("@alice not found"));
}

#[test]
fn failed_lookup_shows_the_error_state() {
    let mut o = orchestrator_after_i(&["alice"]);
    press(&mut o, "j");
    press(&mut o, "enter");

    chat_info_loaded(
        &mut o,
        mention("alice"),
        Err(BackgroundError::new("CHAT_INFO_UNAVAILABLE")),
    );

    assert_eq!(
        o.state().chat_info_popup(),
        Some(&ChatInfoPopupState::Error {
            title: "@alice".to_owned()
        })
    );
}

#[test]
fn failed_load_of_the_original_sender_shows_the_error_state() {
    let mut o = orchestrator_after_i_on_a_forward(Some(MessageSender::User(8)), &[]);
    press(&mut o, "j");
    press(&mut o, "enter");

    chat_info_loaded(
        &mut o,
        ChatInfoSubject::User(8),
        Err(BackgroundError::new("CHAT_INFO_UNAVAILABLE")),
    );

    assert_eq!(
        o.state().chat_info_popup(),
        Some(&ChatInfoPopupState::Error {
            title: "Carol".to_owned()
        })
    );
}

#[test]
fn answer_arriving_after_the_popup_was_closed_is_dropped() {
    let mut o = orchestrator_after_i(&["alice"]);
    press(&mut o, "j");
    press(&mut o, "enter");
    press(&mut o, "esc");

    chat_info_loaded(&mut o, mention("alice"), Ok(sample_chat_info("Alice")));
    chat_info_loaded(
        &mut o,
        mention("alice"),
        Err(BackgroundError::new(CHAT_INFO_NOT_FOUND)),
    );

    assert!(o.state().chat_info_popup().is_none());
    assert!(o.state().active_notification().is_none());
}

#[test]
fn answer_about_another_subject_is_dropped() {
    let mut o = orchestrator_after_i(&[]);

    chat_info_loaded(&mut o, mention("alice"), Ok(sample_chat_info("Alice")));

    assert_eq!(loading_subject(&o), Some(ChatInfoSubject::User(7)));
}
