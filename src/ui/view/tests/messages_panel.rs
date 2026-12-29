use ratatui::{backend::TestBackend, style::Color, Terminal};

use crate::domain::{
    chat::ChatType, chat_subtitle::ChatSubtitle, shell_state::ActivePane, shell_state::ShellState,
};

use super::super::messages_panel;

fn title_to_string(line: &ratatui::text::Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

fn make_message() -> crate::domain::message::Message {
    crate::domain::message::Message {
        buttons: Vec::new(),
        id: 1,
        sender_name: "User".to_owned(),
        text: "msg".to_owned(),
        timestamp_ms: 1000,
        is_outgoing: false,
        media: crate::domain::message::MessageMedia::None,
        status: crate::domain::message::MessageStatus::Delivered,
        file_info: None,
        call_info: None,
        reply_to: None,
        forward_info: None,
        reaction_count: 0,
        links: Vec::new(),
        is_edited: false,
        sender: None,
        is_service: false,
    }
}

fn state_with_open_chat(title: &str, chat_type: ChatType) -> ShellState {
    let mut state = ShellState::default();
    state
        .open_chat_mut()
        .set_loading(1, title.to_owned(), chat_type);
    state.open_chat_mut().set_ready(vec![make_message()]);
    state
}

fn header_rows(state: &ShellState) -> (String, String) {
    let header = messages_panel::open_chat_header(state.open_chat(), true)
        .expect("an open chat has a panel header");
    (
        header.title.content.into_owned(),
        header.subtitle.content.into_owned(),
    )
}

fn render_messages_panel(state: &mut ShellState) -> Vec<String> {
    render_messages_panel_sized(state, 40, 12)
}

fn render_messages_panel_sized(state: &mut ShellState, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| {
            messages_panel::render_messages_panel(
                frame,
                frame.area(),
                state,
                ActivePane::Messages,
                "[(b)uttons]",
            )
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect()
}

#[test]
fn no_open_chat_has_no_panel_header() {
    let mut state = ShellState::default();

    assert!(messages_panel::open_chat_header(state.open_chat(), true).is_none());

    let rows = render_messages_panel_sized(&mut state, 40, 20);
    assert!(rows[0].trim().is_empty(), "got: {rows:?}");
    assert!(!rows.concat().contains("Messages"), "got: {rows:?}");
}

#[test]
fn header_names_the_chat_and_leaves_the_second_row_empty_without_a_status() {
    let state = state_with_open_chat("General", ChatType::Private);

    assert_eq!(header_rows(&state), ("General".to_owned(), String::new()));
}

#[test]
fn header_shows_the_status_on_the_second_row() {
    let mut state = state_with_open_chat("Alice", ChatType::Private);
    state
        .open_chat_mut()
        .set_chat_subtitle(ChatSubtitle::Online);

    assert_eq!(
        header_rows(&state),
        ("Alice".to_owned(), "online".to_owned())
    );
}

#[test]
fn header_shows_updating_instead_of_the_status_while_refreshing() {
    let mut state = state_with_open_chat("Alice", ChatType::Private);
    state
        .open_chat_mut()
        .set_chat_subtitle(ChatSubtitle::Online);
    state.open_chat_mut().set_refreshing(true);

    assert_eq!(
        header_rows(&state),
        ("Alice".to_owned(), "updating...".to_owned())
    );
}

#[test]
fn header_shows_typing_instead_of_the_status_in_its_own_style() {
    let mut state = state_with_open_chat("Alice", ChatType::Private);
    state
        .open_chat_mut()
        .set_chat_subtitle(ChatSubtitle::Online);
    state
        .open_chat_mut()
        .typing_state_mut()
        .add_action(42, "Alice".into(), "typing".into());

    let header = messages_panel::open_chat_header(state.open_chat(), true).unwrap();

    assert_eq!(header.title.content, "Alice");
    assert_eq!(header.subtitle.content, "typing...");
    assert_eq!(header.subtitle.style.fg, Some(Color::Blue));
}

#[test]
fn header_names_who_is_typing_in_a_group() {
    let mut state = state_with_open_chat("Team", ChatType::Group);
    state
        .open_chat_mut()
        .typing_state_mut()
        .add_action(42, "Bob".into(), "typing".into());

    assert_eq!(
        header_rows(&state),
        ("Team".to_owned(), "Bob is typing...".to_owned())
    );
}

#[test]
fn header_of_an_open_topic_names_the_topic_and_then_its_forum() {
    let mut state = ShellState::default();
    state
        .open_chat_mut()
        .set_loading_with_topic(1, Some(7), "Forum".to_owned(), ChatType::Group);
    assert_eq!(header_rows(&state), ("Forum".to_owned(), String::new()));

    state
        .open_chat_mut()
        .set_topic_title("Releases".to_owned(), "Forum".to_owned());
    assert_eq!(
        header_rows(&state),
        ("Releases".to_owned(), "Forum".to_owned())
    );

    state
        .open_chat_mut()
        .typing_state_mut()
        .add_action(42, "Bob".into(), "typing".into());
    assert_eq!(header_rows(&state).1, "Bob is typing...");

    state.open_chat_mut().set_ready(vec![make_message()]);
    state.open_chat_mut().set_refreshing(true);
    assert_eq!(header_rows(&state).1, "updating...");
}

#[test]
fn header_title_follows_focus_and_the_status_stays_muted() {
    let mut state = state_with_open_chat("Alice", ChatType::Private);
    state
        .open_chat_mut()
        .set_chat_subtitle(ChatSubtitle::Online);

    let active = messages_panel::open_chat_header(state.open_chat(), true).unwrap();
    let inactive = messages_panel::open_chat_header(state.open_chat(), false).unwrap();

    assert_eq!(active.title.style.fg, Some(Color::Green));
    assert_eq!(inactive.title.style.fg, Some(Color::DarkGray));
    assert_eq!(active.subtitle.style.fg, Some(Color::DarkGray));
    assert_eq!(inactive.subtitle.style.fg, Some(Color::DarkGray));
}

#[test]
fn header_is_the_same_while_the_chat_is_loading_or_failed() {
    let mut state = ShellState::default();
    state
        .open_chat_mut()
        .set_loading(1, "Alice".to_owned(), ChatType::Private);
    let loading = render_messages_panel(&mut state);
    state.open_chat_mut().set_error();
    let failed = render_messages_panel(&mut state);

    for rows in [loading, failed] {
        assert!(rows[0].starts_with(" Alice "), "got: {rows:?}");
        assert!(rows[2].starts_with('\u{2500}'), "got: {rows:?}");
    }
}

#[test]
fn messages_start_below_the_header_and_its_line() {
    let mut state = state_with_open_chat("Alice", ChatType::Private);
    state
        .open_chat_mut()
        .set_chat_subtitle(ChatSubtitle::Online);

    let rows = render_messages_panel(&mut state);

    assert!(rows[0].starts_with(" Alice "), "got: {rows:?}");
    assert!(rows[1].starts_with(" online "), "got: {rows:?}");
    assert!(rows[2].starts_with('\u{2500}'), "got: {rows:?}");
    assert!(
        rows[3..].iter().any(|row| !row.trim().is_empty()),
        "got: {rows:?}"
    );
}

#[test]
fn logo_lines_share_one_display_width() {
    let widths: Vec<usize> = messages_panel::RTG_LOGO_LINES
        .iter()
        .map(|line| line.chars().count())
        .collect();
    assert!(
        widths.windows(2).all(|w| w[0] == w[1]),
        "logo lines must share a uniform width, got {widths:?}"
    );
}

#[test]
fn empty_placeholder_includes_logo_version_and_slogan() {
    let lines = messages_panel::empty_placeholder_lines();
    let texts: Vec<String> = lines.iter().map(title_to_string).collect();

    assert_eq!(texts.len(), messages_panel::RTG_LOGO_LINES.len() + 2);
    for logo_line in messages_panel::RTG_LOGO_LINES {
        assert!(texts.iter().any(|t| t == logo_line));
    }
    assert!(texts.iter().any(|t| *t
        == format!(
            "rtg v{} — {}",
            env!("CARGO_PKG_VERSION"),
            messages_panel::RTG_SLOGAN
        )));
}

#[test]
fn pinned_messages_get_a_row_and_a_line_under_the_header() {
    let mut state = state_with_open_chat("Alice", ChatType::Private);
    state.open_chat_mut().set_pinned_message_count(3);

    let rows = render_messages_panel(&mut state);

    assert_eq!(rows[0].trim_end(), " Alice");
    assert_eq!(rows[2], "\u{2500}".repeat(40));
    assert_eq!(rows[3].trim_end(), " 3 pinned messages");
    assert_eq!(rows[4], "\u{2500}".repeat(40));
    assert!(rows[5..].concat().contains("msg"), "got: {rows:?}");
}

#[test]
fn a_single_pinned_message_is_named_in_the_singular() {
    let mut state = state_with_open_chat("Alice", ChatType::Private);
    state.open_chat_mut().set_pinned_message_count(1);

    let rows = render_messages_panel(&mut state);

    assert_eq!(rows[3].trim_end(), " 1 pinned message");
}

#[test]
fn the_header_has_no_pinned_row_without_pinned_messages_or_before_they_are_counted() {
    let mut state = state_with_open_chat("Alice", ChatType::Private);
    let uncounted = render_messages_panel(&mut state);

    state.open_chat_mut().set_pinned_message_count(0);
    let none = render_messages_panel(&mut state);

    for rows in [uncounted, none] {
        assert!(!rows.concat().contains("pinned"), "got: {rows:?}");
        assert_ne!(rows[4], "\u{2500}".repeat(40));
    }
}

#[test]
fn message_with_buttons_is_marked_in_the_message_list() {
    use crate::domain::message::{ButtonAction, MessageButton};

    let mut message = make_message();
    message.buttons = vec![vec![MessageButton {
        label: "Next".to_owned(),
        action: ButtonAction::Callback {
            data: String::new(),
        },
    }]];
    let mut state = ShellState::default();
    state
        .open_chat_mut()
        .set_loading(1, "Bot".to_owned(), ChatType::Private);
    state.open_chat_mut().set_ready(vec![message]);

    let rows = render_messages_panel(&mut state);

    assert!(rows.iter().any(|row| row.contains("[(b)uttons]")));
}
