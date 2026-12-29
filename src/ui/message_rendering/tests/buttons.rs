use ratatui::style::{Color, Modifier};

use super::*;
use crate::domain::message::{ButtonAction, MessageButton};
use crate::ui::message_rendering::{build_message_list_elements, buttons_marker, element_to_text};

fn message_with_buttons() -> Message {
    let mut message = msg(1, "Bot", "Pick one", FEB_14_2026_10AM, false);
    message.buttons = vec![vec![MessageButton {
        label: "Next".to_owned(),
        action: ButtonAction::Callback {
            data: "bmV4dA==".to_owned(),
        },
    }]];
    message
}

fn line_text(line: &ratatui::text::Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

#[test]
fn message_with_buttons_ends_with_the_marker_on_its_own_line() {
    let elements = build_message_list_elements(&[message_with_buttons()]);

    let text = element_to_text(&elements[1], 80, "[(b)uttons]");

    let last = text.lines.last().unwrap();
    assert_eq!(line_text(last), "      [(b)uttons]");
    let marker_style = last.spans.last().unwrap().style;
    assert_eq!(marker_style.fg, Some(Color::Yellow));
    assert!(marker_style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn message_without_buttons_has_no_marker() {
    let elements =
        build_message_list_elements(&[msg(1, "Alice", "Hello", FEB_14_2026_10AM, false)]);

    let text = element_to_text(&elements[1], 80, "[(b)uttons]");

    assert!(text
        .lines
        .iter()
        .all(|line| !line_text(line).contains("uttons")));
}

#[test]
fn marker_names_the_key_bound_to_the_button_picker() {
    assert_eq!(buttons_marker(Some("b")), "[(b)uttons]");
    assert_eq!(buttons_marker(Some("x")), "[buttons (x)]");
    assert_eq!(buttons_marker(None), "[buttons]");
}
