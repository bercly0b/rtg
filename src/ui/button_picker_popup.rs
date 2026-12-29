use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Padding, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::domain::{button_picker_state::ButtonPickerState, message::MessageButton};

use super::{message_rendering::truncate_to_width, popup_utils, styles};

const TITLE: &str = " Buttons ";
const FOOTER: [&str; 2] = [
    "h/j/k/l navigate, Enter press",
    "Press b, q or Esc to close",
];
/// The brackets around a label and a space on each side of it.
const BUTTON_CHROME_WIDTH: usize = 4;
const BUTTON_GAP: &str = " ";
/// The hint and the footer, with an empty line above each.
const LINES_UNDER_GRID: usize = 3 + FOOTER.len();

pub fn render_button_picker(frame: &mut Frame<'_>, area: Rect, state: &ButtonPickerState) {
    let block = Block::default()
        .title(TITLE)
        .borders(Borders::ALL)
        .border_style(styles::chat_info_popup_border_style())
        .padding(Padding::new(2, 2, 1, 1));

    let max_width = usize::from(popup_utils::max_content_width(area, &block));
    let max_rows =
        usize::from(popup_utils::max_content_height(area, &block)).saturating_sub(LINES_UNDER_GRID);
    let paragraph = Paragraph::new(build_lines(state, max_width, max_rows));
    let popup_area = popup_utils::content_sized_rect(area, TITLE, &block, &paragraph);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph.block(block), popup_area);
}

/// The grid of buttons, a line about the selected one and the footer, none
/// wider than `max_width`. A grid of more than `max_rows` rows shows the rows
/// around the selected one.
fn build_lines(state: &ButtonPickerState, max_width: usize, max_rows: usize) -> Vec<Line<'static>> {
    let width = content_width(state.rows()).min(max_width);
    let (selected_row, selected_column) = state.selected_position();
    let first_row = selected_row
        .saturating_sub(max_rows / 2)
        .min(state.rows().len().saturating_sub(max_rows));

    let mut lines: Vec<Line<'static>> = state
        .rows()
        .iter()
        .enumerate()
        .skip(first_row)
        .take(max_rows)
        .map(|(index, row)| {
            let selected = (index == selected_row).then_some(selected_column);
            build_row(row, selected, width)
        })
        .collect();

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        truncate_to_width(&state.selected().map(hint).unwrap_or_default(), width),
        styles::chat_info_popup_label_style(),
    )));
    lines.push(Line::from(""));
    lines.extend(FOOTER.iter().map(|line| {
        Line::from(Span::styled(
            truncate_to_width(line, width),
            styles::help_popup_footer_style(),
        ))
    }));
    lines
}

/// What the line under the grid says about `button`: its whole label and
/// what pressing it does.
fn hint(button: &MessageButton) -> String {
    format!("{} — {}", button.label, button.action.hint())
}

/// The width that shows every label, every hint and the footer whole. Hints
/// count so that the popup keeps its width while the selection moves.
fn content_width(rows: &[Vec<MessageButton>]) -> usize {
    let row_width = |row: &Vec<MessageButton>| {
        let widest_label = row.iter().map(|b| b.label.width()).max().unwrap_or(0);
        row.len() * (widest_label + BUTTON_CHROME_WIDTH)
            + row.len().saturating_sub(1) * BUTTON_GAP.len()
    };
    let grid = rows.iter().map(row_width).max().unwrap_or(0);
    let hints = rows.iter().flatten().map(|b| hint(b).width()).max();
    let footer = FOOTER.iter().map(|line| line.width()).max();
    grid.max(hints.unwrap_or(0)).max(footer.unwrap_or(0))
}

/// Lays the buttons of one row over `width`, which they share equally.
fn build_row(row: &[MessageButton], selected: Option<usize>, width: usize) -> Line<'static> {
    let gaps = row.len().saturating_sub(1) * BUTTON_GAP.len();
    let shared = width.saturating_sub(gaps);
    let (button_width, spare) = match row.len() {
        0 => (0, 0),
        count => (shared / count, shared % count),
    };

    let mut spans = Vec::with_capacity(row.len() * 2);
    for (index, button) in row.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw(BUTTON_GAP));
        }
        let width = button_width + usize::from(index < spare);
        spans.push(Span::styled(
            button_text(&button.label, width),
            button_style(button, selected == Some(index)),
        ));
    }
    Line::from(spans)
}

/// The label in brackets, centred in `width` columns and cut to them.
fn button_text(label: &str, width: usize) -> String {
    let inner = width.saturating_sub(2);
    let label = truncate_to_width(label, inner);
    let padding = inner.saturating_sub(label.width());
    let left = padding / 2;
    format!(
        "[{}{label}{}]",
        " ".repeat(left),
        " ".repeat(padding - left)
    )
}

fn button_style(button: &MessageButton, is_selected: bool) -> Style {
    match (is_selected, button.action.is_supported()) {
        (true, true) => Style::default()
            .fg(Color::Black)
            .bg(Color::White)
            .add_modifier(Modifier::BOLD),
        (true, false) => Style::default().fg(Color::Black).bg(Color::DarkGray),
        (false, true) => styles::chat_info_popup_value_style(),
        (false, false) => Style::default().fg(Color::DarkGray),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::message::{ButtonAction, UnsupportedButton};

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
                data: String::new(),
            },
        )
    }

    fn picker(rows: Vec<Vec<MessageButton>>) -> ButtonPickerState {
        ButtonPickerState::new(1, 10, rows)
    }

    fn line_text(line: &Line<'_>) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    #[test]
    fn buttons_of_a_row_share_the_width_equally() {
        let yes_no = build_row(&[callback("Yes"), callback("No")], None, 21);
        let cancel = build_row(&[callback("Cancel")], None, 21);

        assert_eq!(line_text(&yes_no), "[  Yes   ] [   No   ]");
        assert_eq!(line_text(&cancel), "[      Cancel       ]");
    }

    #[test]
    fn spare_columns_go_to_the_first_buttons_of_a_row() {
        let row = build_row(&[callback("a"), callback("b"), callback("c")], None, 16);

        assert_eq!(line_text(&row), "[ a ] [ b ] [c ]");
        assert_eq!(row.width(), 16);
    }

    #[test]
    fn label_that_does_not_fit_is_cut() {
        let row = build_row(&[callback("A very long label")], None, 9);

        assert_eq!(line_text(&row), "[A very…]");
    }

    #[test]
    fn grid_keeps_the_rows_of_the_bot_over_the_hint_and_the_footer() {
        // The hint of the link button is the widest line: 32 columns.
        let state = picker(vec![
            vec![callback("One"), callback("Two")],
            vec![button(
                "Site",
                ButtonAction::Url("https://example.com".to_owned()),
            )],
        ]);

        let lines: Vec<String> = build_lines(&state, 80, usize::MAX)
            .iter()
            .map(line_text)
            .collect();

        assert_eq!(
            lines,
            vec![
                "[     One      ] [     Two     ]",
                "[             Site             ]",
                "",
                "One — signal to the bot",
                "",
                "h/j/k/l navigate, Enter press",
                "Press b, q or Esc to close",
            ]
        );
    }

    #[test]
    fn hint_tells_the_whole_label_and_the_action_of_the_selected_button() {
        let mut state = picker(vec![vec![
            callback("One"),
            button("Site", ButtonAction::Url("https://example.com".to_owned())),
        ]]);
        state.select_right();

        let lines = build_lines(&state, 80, usize::MAX);

        assert_eq!(line_text(&lines[2]), "Site — link: https://example.com");
    }

    #[test]
    fn only_the_selected_button_is_highlighted() {
        let mut state = picker(vec![vec![callback("One"), callback("Two")]]);
        state.select_right();

        let lines = build_lines(&state, 80, usize::MAX);

        let backgrounds: Vec<Option<Color>> =
            lines[0].spans.iter().map(|span| span.style.bg).collect();
        assert_eq!(backgrounds, vec![None, None, Some(Color::White)]);
    }

    #[test]
    fn button_rtg_cannot_press_is_muted_even_when_selected() {
        let app = button("App", ButtonAction::Unsupported(UnsupportedButton::WebApp));
        let state = picker(vec![vec![app, callback("One")]]);

        let lines = build_lines(&state, 80, usize::MAX);

        let muted = lines[0].spans[0].style;
        assert_eq!(muted.bg, Some(Color::DarkGray));
        assert_ne!(lines[0].spans[2].style.fg, Some(Color::DarkGray));
        assert_eq!(line_text(&lines[2]), "App — web app: not supported");
    }

    #[test]
    fn nothing_is_wider_than_the_popup_may_be() {
        let state = picker(vec![vec![
            callback("A very long label"),
            button(
                "Site",
                ButtonAction::Url("https://example.com/a/very/long/path".to_owned()),
            ),
        ]]);

        let lines = build_lines(&state, 20, usize::MAX);

        assert!(lines.iter().all(|line| line.width() <= 20));
        assert_eq!(line_text(&lines[0]), "[A very …] [ Site  ]");
        assert_eq!(line_text(&lines[2]), "A very long label —…");
    }

    fn grid_rows(state: &ButtonPickerState, max_rows: usize) -> Vec<String> {
        let lines = build_lines(state, 80, max_rows);
        let grid_len = lines.len() - 5;
        lines[..grid_len].iter().map(line_text).collect()
    }

    fn first_labels(rows: &[String]) -> Vec<String> {
        rows.iter()
            .map(|row| row.trim_matches(['[', ']', ' ']).to_owned())
            .collect()
    }

    #[test]
    fn rows_that_do_not_fit_scroll_with_the_selection() {
        let rows = (1..=6).map(|n| vec![callback(&n.to_string())]).collect();
        let mut state = picker(rows);

        assert_eq!(first_labels(&grid_rows(&state, 3)), ["1", "2", "3"]);

        for _ in 0..3 {
            state.select_down();
        }
        assert_eq!(first_labels(&grid_rows(&state, 3)), ["3", "4", "5"]);

        state.select_down();
        state.select_down();
        assert_eq!(first_labels(&grid_rows(&state, 3)), ["4", "5", "6"]);
    }
}
