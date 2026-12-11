use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Padding, Paragraph},
    Frame,
};

use crate::domain::{local_time::LocalTime, pinned_messages_state::PinnedMessagesState};

use super::{global_search_popup::message_row, popup_utils, styles};

const FOOTER: &str = "j/k navigate, Enter open, q or Esc close";
const LOADING: &str = "Loading…";
/// Rows under the list: the status line and the footer.
const CHROME_ROWS: usize = 2;
const BORDER_ROWS: usize = 2;
/// A message takes two lines: who and when, then the text.
const ROW_LINES: usize = 2;

pub fn render_pinned_messages(frame: &mut Frame<'_>, area: Rect, state: &PinnedMessagesState) {
    let largest = popup_utils::centered_rect(area, 80, 70);
    let popup_area =
        popup_utils::centered(area, largest.width, popup_height(state, largest.height));
    let block = Block::default()
        .title(title(state))
        .borders(Borders::ALL)
        .border_style(styles::help_popup_border_style())
        .padding(Padding::horizontal(1));
    let inner = block.inner(popup_area);

    let lines = build_lines(
        state,
        usize::from(inner.width),
        usize::from(inner.height).saturating_sub(CHROME_ROWS),
        LocalTime::now(),
    );

    frame.render_widget(Clear, popup_area);
    frame.render_widget(Paragraph::new(lines).block(block), popup_area);
}

/// The popup is as tall as its messages need, up to `max_height`.
fn popup_height(state: &PinnedMessagesState, max_height: u16) -> u16 {
    let rows = state.messages().len() * ROW_LINES + CHROME_ROWS + BORDER_ROWS;
    popup_utils::saturating_u16(rows).min(max_height)
}

fn title(state: &PinnedMessagesState) -> String {
    match state.topic_name() {
        Some(topic_name) => format!(" Pinned in {topic_name} "),
        None => " Pinned messages ".to_owned(),
    }
}

/// The popup content: `list_height` rows of messages scrolled to keep the
/// selected one in view, the status line and the footer.
fn build_lines(
    state: &PinnedMessagesState,
    width: usize,
    list_height: usize,
    now: LocalTime,
) -> Vec<Line<'static>> {
    let selected = state.selected_index();
    let rows: Vec<(usize, String)> = state
        .messages()
        .iter()
        .enumerate()
        .flat_map(|(index, message)| {
            message_row(message, true, width, now).map(|text| (index, text))
        })
        .collect();
    let first_selected = rows
        .iter()
        .position(|(index, _)| Some(*index) == selected)
        .unwrap_or(0);
    let last_selected = rows
        .iter()
        .rposition(|(index, _)| Some(*index) == selected)
        .unwrap_or(0);
    let offset = first_selected
        .saturating_sub(list_height / 2)
        .max((last_selected + 1).saturating_sub(list_height))
        .min(rows.len().saturating_sub(list_height));

    let mut lines: Vec<Line<'static>> = rows
        .into_iter()
        .skip(offset)
        .take(list_height)
        .map(|(index, text)| {
            let style = if Some(index) == selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                styles::chat_info_popup_value_style()
            };
            Line::from(Span::styled(text, style))
        })
        .collect();
    lines.resize(list_height, Line::from(""));

    lines.push(Line::from(Span::styled(
        if state.is_loading() { LOADING } else { "" },
        styles::chat_info_popup_value_style(),
    )));
    lines.push(Line::from(Span::styled(
        FOOTER,
        styles::help_popup_footer_style(),
    )));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        chat::ChatType,
        global_search_state::{FoundChat, FoundMessage, FoundMessagesPage, SearchedChat},
    };

    const WIDTH: usize = 40;

    fn now() -> LocalTime {
        LocalTime::from_local(2026, 11, 16, 18, 0)
    }

    fn message(sender: &str, sent: LocalTime, preview: &str) -> FoundMessage {
        FoundMessage {
            chat: FoundChat {
                chat_id: 1,
                title: "Rust chat".to_owned(),
                username: None,
                chat_type: ChatType::Group,
                is_forum: false,
            },
            message_id: sent.unix_seconds(),
            topic_id: None,
            sender_name: sender.to_owned(),
            timestamp_ms: sent.unix_millis(),
            preview: preview.to_owned(),
        }
    }

    fn loading(topic_name: Option<&str>) -> PinnedMessagesState {
        PinnedMessagesState::loading(
            SearchedChat {
                chat_id: 1,
                topic_id: topic_name.map(|_| 7),
            },
            topic_name.map(str::to_owned),
        )
    }

    fn loaded(messages: Vec<FoundMessage>, next_offset: Option<&str>) -> PinnedMessagesState {
        let mut state = loading(None);
        state.apply_page(FoundMessagesPage {
            messages,
            next_offset: next_offset.map(str::to_owned),
        });
        state
    }

    fn two_pinned() -> PinnedMessagesState {
        loaded(
            vec![
                message(
                    "You",
                    LocalTime::from_local(2026, 11, 16, 9, 5),
                    "the rules",
                ),
                message(
                    "Bob",
                    LocalTime::from_local(2026, 11, 12, 9, 5),
                    "meeting\nnotes",
                ),
            ],
            None,
        )
    }

    fn line_text(line: &Line<'_>) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    fn texts(state: &PinnedMessagesState, list_height: usize) -> Vec<String> {
        build_lines(state, WIDTH, list_height, now())
            .iter()
            .map(|line| line_text(line).trim_end().to_owned())
            .collect()
    }

    fn highlighted(state: &PinnedMessagesState, list_height: usize) -> Vec<String> {
        build_lines(state, WIDTH, list_height, now())
            .iter()
            .filter(|line| {
                line.spans
                    .first()
                    .is_some_and(|span| span.style.bg == Some(Color::White))
            })
            .map(|line| line_text(line).trim_end().to_owned())
            .collect()
    }

    #[test]
    fn the_title_names_the_topic_when_one_is_open() {
        assert_eq!(title(&loading(None)), " Pinned messages ");
        assert_eq!(title(&loading(Some("Backend"))), " Pinned in Backend ");
    }

    #[test]
    fn the_popup_is_as_tall_as_its_messages_up_to_the_most_it_may_take() {
        let one = loaded(vec![message("Bob", now(), "one")], None);
        let many = loaded(
            (0..30).map(|_| message("Bob", now(), "one")).collect(),
            None,
        );

        assert_eq!(popup_height(&loading(None), 20), 4);
        assert_eq!(popup_height(&one, 20), 6);
        assert_eq!(popup_height(&two_pinned(), 20), 8);
        assert_eq!(popup_height(&many, 20), 20);
    }

    #[test]
    fn a_loading_popup_says_so_under_an_empty_list() {
        assert_eq!(texts(&loading(None), 2), ["", "", LOADING, FOOTER]);
    }

    #[test]
    fn a_message_is_its_sender_and_date_over_its_text() {
        assert_eq!(
            texts(&two_pinned(), 4),
            [
                "  You                              09:05",
                "    the rules",
                "  Bob                             12 Nov",
                "    meeting notes",
                "",
                FOOTER,
            ]
        );
    }

    #[test]
    fn both_lines_of_the_selected_message_are_highlighted() {
        let mut state = two_pinned();
        state.select_next();

        assert_eq!(
            highlighted(&state, 4),
            [
                "  Bob                             12 Nov",
                "    meeting notes"
            ]
        );
    }

    #[test]
    fn the_list_scrolls_to_keep_the_selected_message_in_view() {
        let mut state = two_pinned();
        state.select_next();

        assert_eq!(
            texts(&state, 2),
            [
                "  Bob                             12 Nov",
                "    meeting notes",
                "",
                FOOTER,
            ]
        );
    }

    #[test]
    fn loading_the_next_page_is_shown_under_the_loaded_messages() {
        let mut state = loaded(vec![message("Bob", now(), "one")], Some("5"));
        state.request_more();

        assert_eq!(texts(&state, 2)[2], LOADING);
    }
}
