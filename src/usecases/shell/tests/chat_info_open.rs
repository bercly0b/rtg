//! `Enter` in the chat info popup opens the chat of its Chat block.

use super::{
    global_search::found_chat,
    message_jump::{around_loaded, jump_started},
    *,
};
use crate::domain::{
    chat::ChatType,
    chat_info_state::{
        tests::sample_chat_info, BotGroupAccess, BotInfo, ChatInfo, ChatInfoKind, ChatInfoSubject,
        ContactStatus, GroupInfo, GroupKind, SecretChatInfo, UserInfo,
    },
    message::MessageSender,
};

fn press(o: &mut TestOrchestrator, key: &str) {
    o.handle_event(AppEvent::InputKey(KeyInput::new(key, false)))
        .unwrap();
}

fn info(chat_id: i64, title: &str, kind: ChatInfoKind) -> ChatInfo {
    let mut info = sample_chat_info(title);
    info.kind = kind;
    info.chat.chat_id = chat_id;
    info
}

fn user(secret_chat: Option<SecretChatInfo>) -> ChatInfoKind {
    ChatInfoKind::User(Box::new(UserInfo {
        user_id: 7,
        usernames: vec![],
        phone: None,
        birthdate: None,
        personal_channel: None,
        badges: vec![],
        bio: None,
        contact: ContactStatus::default(),
        groups_in_common: None,
        paid_message_stars: None,
        blocked: None,
        note: None,
        account_info: None,
        business: None,
        secret_chat,
    }))
}

fn bot() -> ChatInfoKind {
    ChatInfoKind::Bot(BotInfo {
        user_id: 7,
        usernames: vec![],
        commands: vec![],
        groups: BotGroupAccess::CanJoin,
        inline_placeholder: None,
        privacy_policy_url: None,
        badges: vec![],
        blocked: None,
        about: None,
        description: None,
    })
}

fn group(kind: GroupKind) -> ChatInfoKind {
    ChatInfoKind::Group(GroupInfo {
        link: None,
        kind: Some(kind),
        admins: None,
        linked_channel: None,
        slow_mode_delay: None,
        joining: None,
        history_visible: None,
        has_protected_content: false,
        invite_link: None,
        badges: vec![],
        description: None,
        role: None,
        joined: None,
        location: None,
    })
}

/// Answers the popup that is loading with `info`.
fn load(o: &mut TestOrchestrator, info: ChatInfo) {
    let subject = o
        .state()
        .chat_info_popup()
        .and_then(|popup| popup.subject().cloned())
        .expect("a loading chat info popup");
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::ChatInfoLoaded {
            subject,
            result: Ok(info),
        },
    ]))
    .unwrap();
}

/// Chat 1 is open on a message of user 7, and the popup about them is
/// loaded with `info`.
fn sender_popup(chats: Vec<ChatSummary>, info: ChatInfo) -> TestOrchestrator {
    let mut msg = message(10, "text");
    msg.sender = Some(MessageSender::User(7));
    let mut o = orchestrator_with_open_chat(chats, 1, vec![msg]);
    press(&mut o, "I");
    load(&mut o, info);
    o
}

#[test]
fn enter_opens_the_chat_the_popup_is_about_from_the_chat_list() {
    let mut o = orchestrator_with_chats(vec![chat(1, "Alice")]);
    press(&mut o, "I");
    load(&mut o, info(1, "Alice", user(None)));

    press(&mut o, "enter");

    assert!(o.state().chat_info_popup().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().open_chat().chat_id(), Some(1));
    assert_eq!(o.state().open_chat().chat_title(), "Alice");
    assert_eq!(o.dispatcher.last_load_messages(), Some((1, None)));
}

#[test]
fn enter_on_a_sender_opens_their_private_chat_and_selects_it_in_the_list() {
    let mut o = sender_popup(
        vec![chat(1, "Group"), chat(7, "Bob")],
        info(7, "Bob", user(None)),
    );

    press(&mut o, "enter");

    assert!(o.state().chat_info_popup().is_none());
    assert_eq!(o.state().open_chat().chat_id(), Some(7));
    assert_eq!(o.state().open_chat().chat_type(), ChatType::Private);
    assert_eq!(o.state().chat_list().selected_chat().unwrap().chat_id, 7);
    assert_eq!(o.dispatcher.last_close_chat(), Some(1));
    assert_eq!(o.dispatcher.last_open_chat(), Some(7));
}

#[test]
fn enter_opens_a_chat_that_is_in_no_list_and_keeps_the_selection() {
    let mut o = sender_popup(vec![chat(1, "Group")], info(7, "Bob", user(None)));

    press(&mut o, "enter");

    assert_eq!(o.state().open_chat().chat_id(), Some(7));
    assert_eq!(o.state().open_chat().chat_title(), "Bob");
    assert_eq!(o.state().chat_list().selected_chat().unwrap().chat_id, 1);
}

#[test]
fn h_after_enter_returns_to_the_chat_list() {
    let mut o = sender_popup(vec![chat(1, "Group")], info(7, "Bob", user(None)));
    press(&mut o, "enter");

    press(&mut o, "h");

    assert_eq!(o.state().active_pane(), ActivePane::ChatList);
}

#[test]
fn the_opened_chat_takes_its_type_from_the_info_template() {
    let secret = SecretChatInfo {
        state: None,
        key_hash: vec![],
    };
    let cases = [
        (user(Some(secret)), ChatType::Secret),
        (bot(), ChatType::Private),
        (group(GroupKind::Supergroup), ChatType::Group),
        (sample_chat_info("").kind, ChatType::Channel),
    ];

    for (kind, chat_type) in cases {
        let mut o = sender_popup(vec![chat(1, "Group")], info(7, "Bob", kind));

        press(&mut o, "enter");

        assert_eq!(o.state().open_chat().chat_id(), Some(7));
        assert_eq!(o.state().open_chat().chat_type(), chat_type);
    }
}

#[test]
fn enter_on_a_forum_opens_its_topic_list() {
    let mut o = sender_popup(
        vec![chat(1, "Group")],
        info(100, "Topics", group(GroupKind::Forum)),
    );

    press(&mut o, "enter");

    assert!(o.state().chat_info_popup().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::ChatList);
    assert_eq!(o.state().forum_topic_list().unwrap().parent_chat_id(), 100);
    assert_eq!(o.dispatcher.last_forum_topics_chat_id(), Some(100));
}

#[test]
fn enter_on_the_open_chat_focuses_its_messages_without_reloading() {
    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Alice")],
        1,
        vec![message(10, "a"), message(11, "b")],
    );
    press(&mut o, "k");
    let selected = o.state().open_chat().selected_message().map(|m| m.id);
    press(&mut o, "h");
    press(&mut o, "I");
    load(&mut o, info(1, "Alice", user(None)));
    let loads = o.dispatcher.messages_dispatch_count();

    press(&mut o, "enter");

    assert!(o.state().chat_info_popup().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.dispatcher.messages_dispatch_count(), loads);
    assert_eq!(
        o.state().open_chat().selected_message().map(|m| m.id),
        selected
    );
}

#[test]
fn enter_in_the_open_chat_keeps_a_history_that_is_away_from_the_latest_messages() {
    let mut o = jump_started(found_chat(2, "Bob"), 500, None);
    let mut window: Vec<Message> = (476..=524).map(|id| message(id, "msg")).collect();
    for msg in &mut window {
        msg.sender = Some(MessageSender::User(7));
    }
    around_loaded(&mut o, 2, 500, Ok(window));
    assert!(!o.state().open_chat().at_latest());
    let selected = o.state().open_chat().selected_message().map(|m| m.id);
    press(&mut o, "I");
    load(&mut o, info(2, "Bob", user(None)));
    let opens = o.dispatcher.open_chat_dispatch_count();

    press(&mut o, "enter");

    assert!(o.state().chat_info_popup().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().open_chat().ui_state(), OpenChatUiState::Ready);
    assert_eq!(
        o.state().open_chat().selected_message().map(|m| m.id),
        selected
    );
    assert_eq!(o.dispatcher.open_chat_dispatch_count(), opens);
}

/// Topic 7 of forum 100 is open on a message of user 7, and the popup about
/// them is loaded with `info`.
fn topic_sender_popup(info: ChatInfo) -> TestOrchestrator {
    let mut o = orchestrator_with_chats(vec![forum_chat(100, "Topics")]);
    press(&mut o, "enter");
    inject_forum_topics(&mut o, 100, vec![topic(100, 7, "Backend", 1000)]);
    press(&mut o, "enter");
    let mut msg = message(10, "text");
    msg.sender = Some(MessageSender::User(7));
    inject_messages(&mut o, 100, vec![msg]);
    press(&mut o, "I");
    load(&mut o, info);
    o
}

#[test]
fn enter_in_a_forum_topic_leaves_the_forum_for_the_chat() {
    let mut o = topic_sender_popup(info(7, "Bob", user(None)));

    press(&mut o, "enter");

    assert!(o.state().forum_topic_list().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().open_chat().chat_id(), Some(7));
    assert_eq!(o.state().open_chat().topic_id(), None);
}

#[test]
fn enter_on_the_forum_of_the_open_topic_only_closes_the_popup() {
    let mut o = topic_sender_popup(info(100, "Topics", group(GroupKind::Forum)));
    let topic_loads = o.dispatcher.forum_topics_dispatch_count();

    press(&mut o, "enter");

    assert!(o.state().chat_info_popup().is_none());
    assert_eq!(o.state().active_pane(), ActivePane::Messages);
    assert_eq!(o.state().open_chat().chat_id(), Some(100));
    assert_eq!(o.state().open_chat().topic_id(), Some(7));
    assert_eq!(o.dispatcher.forum_topics_dispatch_count(), topic_loads);
}

#[test]
fn enter_does_nothing_while_the_popup_is_loading() {
    let mut o = orchestrator_with_chats(vec![chat(1, "Alice")]);
    press(&mut o, "I");

    press(&mut o, "enter");

    assert!(o.state().chat_info_popup().is_some());
    assert_eq!(o.state().active_pane(), ActivePane::ChatList);
    assert_eq!(o.dispatcher.open_chat_dispatch_count(), 0);
}

#[test]
fn enter_does_nothing_when_the_popup_failed_to_load() {
    let mut o = orchestrator_with_chats(vec![chat(1, "Alice")]);
    press(&mut o, "I");
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::ChatInfoLoaded {
            subject: ChatInfoSubject::Chat(1),
            result: Err(BackgroundError::new("CHAT_INFO_UNAVAILABLE")),
        },
    ]))
    .unwrap();

    press(&mut o, "enter");

    assert!(o.state().chat_info_popup().is_some());
    assert_eq!(o.dispatcher.open_chat_dispatch_count(), 0);
}
