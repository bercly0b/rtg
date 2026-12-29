use super::*;
use crate::domain::{
    chat_info_state::ChatInfoSubject,
    message::{ButtonAction, MessageButton, UnsupportedButton},
};
use crate::usecases::message_buttons::CallbackQuery;

fn button(label: &str, action: ButtonAction) -> MessageButton {
    MessageButton {
        label: label.to_owned(),
        action,
    }
}

fn callback(label: &str) -> MessageButton {
    button(
        label,
        ButtonAction::Callback {
            data: format!("data-{label}"),
        },
    )
}

fn message_with_buttons(id: i64, buttons: Vec<Vec<MessageButton>>) -> Message {
    let mut msg = message(id, "Pick one");
    msg.buttons = buttons;
    msg
}

fn press(o: &mut TestOrchestrator, key: &str) {
    o.handle_event(AppEvent::InputKey(KeyInput::new(key, false)))
        .unwrap();
}

/// Chat 1 is open on message 10 with `buttons`, and `b` was pressed.
fn orchestrator_with_picker(buttons: Vec<Vec<MessageButton>>) -> TestOrchestrator {
    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Bot")],
        1,
        vec![message_with_buttons(10, buttons)],
    );
    press(&mut o, "b");
    o
}

/// Two pages of items over a row with the page arrows.
fn paged_buttons(items: [&str; 2]) -> Vec<Vec<MessageButton>> {
    vec![
        items.iter().map(|label| callback(label)).collect(),
        vec![callback("prev"), callback("next")],
    ]
}

fn selected_label(o: &TestOrchestrator) -> String {
    let picker = o.state().button_picker().expect("button picker is open");
    picker.selected().unwrap().label.clone()
}

fn answer(o: &mut TestOrchestrator, result: Result<String, BackgroundError>) {
    o.handle_event(AppEvent::BackgroundTasksCompleted(vec![
        BackgroundTaskResult::CallbackQueryAnswered { result },
    ]))
    .unwrap();
}

fn update(o: &mut TestOrchestrator, update: ChatUpdate) {
    o.handle_event(AppEvent::ChatUpdateReceived {
        updates: vec![update],
    })
    .unwrap();
}

// ── opening and closing ──

#[test]
fn b_opens_the_button_picker_of_the_selected_message() {
    let o = orchestrator_with_picker(paged_buttons(["one", "two"]));

    let picker = o.state().button_picker().expect("button picker is open");
    assert_eq!(picker.rows(), paged_buttons(["one", "two"]).as_slice());
    assert_eq!(selected_label(&o), "one");
}

#[test]
fn b_on_a_message_without_buttons_says_so() {
    let mut o = orchestrator_with_open_chat(vec![chat(1, "Bot")], 1, vec![message(10, "hello")]);

    press(&mut o, "b");

    assert!(o.state().button_picker().is_none());
    assert_eq!(
        o.state().active_notification(),
        Some("Message has no buttons")
    );
}

#[test]
fn esc_q_and_b_close_the_picker() {
    for key in ["esc", "q", "b"] {
        let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));

        press(&mut o, key);

        assert!(o.state().button_picker().is_none(), "{key} closes");
        assert!(o.state().is_running());
    }
}

#[test]
fn h_j_k_l_move_the_selection_over_the_grid() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));

    press(&mut o, "l");
    assert_eq!(selected_label(&o), "two");
    press(&mut o, "j");
    assert_eq!(selected_label(&o), "next");
    press(&mut o, "h");
    assert_eq!(selected_label(&o), "prev");
    press(&mut o, "k");
    assert_eq!(selected_label(&o), "one");
}

// ── pressing a button ──

#[test]
fn enter_on_a_callback_button_asks_the_bot_and_keeps_the_picker_open() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));

    press(&mut o, "enter");

    assert_eq!(
        o.dispatcher.callback_queries(),
        vec![CallbackQuery {
            chat_id: 1,
            message_id: 10,
            data: "data-one".to_owned(),
        }]
    );
    assert_eq!(
        o.state().active_notification(),
        Some("Waiting for the bot's answer...")
    );
    assert!(o.state().button_picker().is_some());
}

#[test]
fn wait_for_the_bot_stays_in_the_status_line_until_the_answer() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));
    press(&mut o, "enter");
    let long_ago = std::time::Instant::now() - std::time::Duration::from_secs(60);

    o.state_mut().age_notification(long_ago);

    assert_eq!(
        o.state().active_notification(),
        Some("Waiting for the bot's answer...")
    );
}

#[test]
fn text_of_the_bot_answer_goes_to_the_status_line() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));
    press(&mut o, "enter");

    answer(&mut o, Ok("Saved".to_owned()));

    assert_eq!(o.state().active_notification(), Some("Saved"));
    assert!(o.state().button_picker().is_some());
}

#[test]
fn answer_without_text_ends_the_wait() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));
    press(&mut o, "enter");

    answer(&mut o, Ok(String::new()));

    assert_eq!(o.state().active_notification(), None);
}

#[test]
fn answer_without_text_keeps_a_newer_notification() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));
    press(&mut o, "enter");
    o.state_mut().set_notification("Saved: photo.jpg");

    answer(&mut o, Ok(String::new()));

    assert_eq!(o.state().active_notification(), Some("Saved: photo.jpg"));
}

#[test]
fn missing_bot_answer_is_reported() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));
    press(&mut o, "enter");

    answer(&mut o, Err(BackgroundError::new("CALLBACK_QUERY_FAILED")));

    assert_eq!(
        o.state().active_notification(),
        Some("The bot did not answer")
    );
}

#[test]
fn enter_on_a_url_button_opens_the_link_and_closes_the_picker() {
    let mut o = orchestrator_with_picker(vec![vec![button(
        "Site",
        ButtonAction::Url("https://example.com".to_owned()),
    )]]);

    press(&mut o, "enter");

    assert_eq!(o.opener.opened_urls(), vec!["https://example.com"]);
    assert!(o.state().button_picker().is_none());
}

#[test]
fn enter_on_a_copy_button_copies_its_text_and_closes_the_picker() {
    let mut o = orchestrator_with_picker(vec![vec![button(
        "Code",
        ButtonAction::CopyText("1234".to_owned()),
    )]]);
    let mut copied = None;

    let ctx = &mut o.as_ctx();
    crate::usecases::shell::button_picker::handle_button_picker_key(
        &mut ctx.shell,
        ctx.opener,
        "enter",
        |text| {
            copied = Some(text);
            Ok::<(), String>(())
        },
    )
    .unwrap();

    assert_eq!(copied.as_deref(), Some("1234"));
    assert_eq!(o.state().active_notification(), Some("Copied to clipboard"));
    assert!(o.state().button_picker().is_none());
}

#[test]
fn enter_on_a_user_button_opens_the_chat_info_of_the_user() {
    let mut o = orchestrator_with_picker(vec![vec![button(
        "Author",
        ButtonAction::User {
            user_id: 7,
            name: "Alice".to_owned(),
        },
    )]]);

    press(&mut o, "enter");

    assert!(o.state().button_picker().is_none());
    let popup = o
        .state()
        .chat_info_popup()
        .expect("chat info popup is open");
    assert_eq!(popup.subject(), Some(&ChatInfoSubject::User(7)));
    assert_eq!(popup.title(), "Alice");
    assert_eq!(
        o.dispatcher.last_chat_info_query().map(|q| q.subject),
        Some(ChatInfoSubject::User(7))
    );
}

#[test]
fn enter_on_an_unsupported_button_tells_why_nothing_happens() {
    let mut o = orchestrator_with_picker(vec![vec![button(
        "App",
        ButtonAction::Unsupported(UnsupportedButton::WebApp),
    )]]);

    press(&mut o, "enter");

    assert_eq!(
        o.state().active_notification(),
        Some("Not supported: web app")
    );
    assert!(o.state().button_picker().is_some());
    assert!(o.dispatcher.callback_queries().is_empty());
}

// ── the bot changes the buttons ──

#[test]
fn changed_buttons_repaint_the_open_picker_and_keep_the_selection_in_place() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));
    press(&mut o, "j");
    press(&mut o, "l");
    press(&mut o, "enter");

    update(
        &mut o,
        ChatUpdate::MessageButtonsChanged {
            chat_id: 1,
            message_id: 10,
            buttons: paged_buttons(["three", "four"]),
        },
    );

    let picker = o.state().button_picker().expect("button picker stays open");
    assert_eq!(picker.rows(), paged_buttons(["three", "four"]).as_slice());
    assert_eq!(selected_label(&o), "next");
}

#[test]
fn changed_buttons_reach_the_message_while_the_picker_is_closed() {
    let mut o = orchestrator_with_open_chat(
        vec![chat(1, "Bot")],
        1,
        vec![message_with_buttons(10, paged_buttons(["one", "two"]))],
    );

    update(
        &mut o,
        ChatUpdate::MessageButtonsChanged {
            chat_id: 1,
            message_id: 10,
            buttons: paged_buttons(["three", "four"]),
        },
    );
    press(&mut o, "b");

    assert_eq!(selected_label(&o), "three");
}

#[test]
fn buttons_of_another_message_leave_the_picker_alone() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));

    update(
        &mut o,
        ChatUpdate::MessageButtonsChanged {
            chat_id: 1,
            message_id: 11,
            buttons: Vec::new(),
        },
    );

    assert_eq!(selected_label(&o), "one");
}

#[test]
fn removed_buttons_close_the_picker() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));

    update(
        &mut o,
        ChatUpdate::MessageButtonsChanged {
            chat_id: 1,
            message_id: 10,
            buttons: Vec::new(),
        },
    );

    assert!(o.state().button_picker().is_none());
    assert_eq!(
        o.state().active_notification(),
        Some("Message buttons are no longer available")
    );
}

#[test]
fn deleted_message_closes_the_picker() {
    let mut o = orchestrator_with_picker(paged_buttons(["one", "two"]));

    update(
        &mut o,
        ChatUpdate::MessagesDeleted {
            chat_id: 1,
            message_ids: vec![10],
        },
    );

    assert!(o.state().button_picker().is_none());
    assert_eq!(
        o.state().active_notification(),
        Some("Message buttons are no longer available")
    );
}
