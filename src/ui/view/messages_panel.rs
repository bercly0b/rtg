use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Padding, Paragraph},
    Frame,
};

use crate::domain::{
    local_time::LocalTime,
    open_chat_state::{OpenChatUiState, SCROLL_MARGIN},
    shell_state::{ActivePane, ShellState},
};

use crate::ui::chat_message_list::{ChatMessageList, ChatMessageListState};
use crate::ui::message_rendering::{
    build_message_list_elements, element_to_text, message_index_to_element_index,
};
use crate::ui::styles;

use super::panel_header::{render_panel_header, PanelHeader};
use super::{panel_title_style, render_horizontal_separator};

pub(super) fn render_messages_panel(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &mut ShellState,
    active_pane: ActivePane,
    buttons_marker: &str,
) {
    let is_active = active_pane == ActivePane::Messages;

    let open_chat = state.open_chat();
    let ui_state = open_chat.ui_state();
    let area = match open_chat_header(open_chat, is_active) {
        Some(header) => render_panel_header(frame, area, header),
        None => area,
    };
    let area = match open_chat.pinned_message_count() {
        Some(count) if count > 0 => render_pin_indicator(frame, area, count),
        _ => area,
    };

    let block = || Block::new().padding(Padding::horizontal(1));

    match ui_state {
        OpenChatUiState::Empty => {
            frame.render_widget(block(), area);

            let inner = block().inner(area);
            let lines = empty_placeholder_lines();
            let content_height = (lines.len() as u16).min(inner.height);
            let top = inner.height.saturating_sub(content_height) / 2;
            let logo_area = Rect {
                x: inner.x,
                y: inner.y + top,
                width: inner.width,
                height: content_height,
            };

            let panel = Paragraph::new(lines).alignment(Alignment::Center);
            frame.render_widget(panel, logo_area);
        }
        OpenChatUiState::Loading => {
            let panel = Paragraph::new("Loading messages...").block(block());
            frame.render_widget(panel, area);
        }
        OpenChatUiState::Error => {
            let panel =
                Paragraph::new("Failed to load messages. Press Enter to retry.").block(block());
            frame.render_widget(panel, area);
        }
        OpenChatUiState::Ready => {
            let messages = state.open_chat().messages();
            if messages.is_empty() {
                let panel = Paragraph::new("No messages in this chat").block(block());
                frame.render_widget(panel, area);
            } else {
                let elements = build_message_list_elements(messages);

                let element_index = state
                    .open_chat()
                    .selected_index()
                    .and_then(|msg_idx| message_index_to_element_index(&elements, msg_idx));

                let highlight = if is_active {
                    styles::highlight_style()
                } else {
                    Style::default()
                };

                let element_index = if is_active { element_index } else { None };

                let content_width = area.width.saturating_sub(2) as usize;

                let texts: Vec<ratatui::text::Text<'static>> = elements
                    .iter()
                    .map(|e| element_to_text(e, content_width, buttons_marker))
                    .collect();

                let list = ChatMessageList::new(texts)
                    .block(block())
                    .highlight_style(highlight)
                    .scroll_padding(SCROLL_MARGIN);

                let scroll_offset = state.open_chat().scroll_offset();
                let mut list_state = ChatMessageListState::new(scroll_offset, element_index);
                frame.render_stateful_widget(list, area, &mut list_state);

                // Persist the offset computed by the widget for the next frame.
                // Only update when active to prevent scroll drift when the pane
                // is inactive and has no selected item.
                if is_active {
                    state.open_chat_mut().set_scroll_offset(list_state.offset());
                }
            }
        }
    }
}

/// Draws the pin indicator and the line under it at the top of `area` and
/// returns what is left of the area.
fn render_pin_indicator(frame: &mut Frame<'_>, area: Rect, count: u32) -> Rect {
    let [indicator_area, separator_area, content_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(area);

    let noun = if count == 1 { "message" } else { "messages" };
    let indicator = Paragraph::new(Line::styled(
        format!("{count} pinned {noun}"),
        styles::panel_subtitle_style(),
    ))
    .block(Block::new().padding(Padding::horizontal(1)));
    frame.render_widget(indicator, indicator_area);
    render_horizontal_separator(frame, separator_area);

    content_area
}

/// The RTG paper plane drawn with characters. All lines share the same display
/// width so centered alignment keeps the shape intact.
pub(super) const RTG_LOGO_LINES: [&str; 15] = [
    "                                >>> ",
    "                           >///////>",
    "                      >//////////// ",
    "                 >>//////////////// ",
    "             >/////////>   >//////> ",
    "        >///////////>    >////////  ",
    "   >/////////////>     >/////////>  ",
    ">/////////////>      >///////////>  ",
    "   >///////>       >/////////////>  ",
    "                 ////////////////   ",
    "                ////////////////>   ",
    "                 >//////////////>   ",
    "                     >//////////    ",
    "                        >//////>    ",
    "                          >>//>     ",
];

pub(super) const RTG_SLOGAN: &str = "a quiet Telegram client";

/// Lines shown on the empty messages panel before a chat is opened: the RTG
/// logo, then the current version and a tagline on one line.
pub(super) fn empty_placeholder_lines() -> Vec<Line<'static>> {
    let logo_style = Style::default()
        .fg(Color::DarkGray)
        .add_modifier(Modifier::BOLD);

    let mut lines: Vec<Line<'static>> = RTG_LOGO_LINES
        .iter()
        .map(|line| Line::styled((*line).to_owned(), logo_style))
        .collect();

    lines.push(Line::default());
    lines.push(Line::styled(
        format!("rtg v{} — {RTG_SLOGAN}", env!("CARGO_PKG_VERSION")),
        Style::default().fg(Color::DarkGray),
    ));

    lines
}

/// The panel header of the open chat, or `None` while no chat is open. The
/// second row tells what is going on in the chat right now and falls back to
/// what the chat is: its status, or the forum of an open topic.
pub(super) fn open_chat_header(
    open_chat: &crate::domain::open_chat_state::OpenChatState,
    is_active: bool,
) -> Option<PanelHeader> {
    if !open_chat.is_open() {
        return None;
    }

    let title = Span::styled(
        open_chat.chat_title().to_owned(),
        panel_title_style(is_active),
    );
    let subtitle_style = styles::panel_subtitle_style();

    let typing_label = open_chat.typing_state().format_label(open_chat.chat_type());
    let subtitle = if open_chat.is_refreshing() {
        Span::styled("updating...", subtitle_style)
    } else if !typing_label.is_empty() {
        Span::styled(typing_label, styles::typing_style())
    } else if let Some(forum_title) = open_chat.forum_title() {
        Span::styled(forum_title.to_owned(), subtitle_style)
    } else {
        Span::styled(
            open_chat.chat_subtitle().format(LocalTime::now()),
            subtitle_style,
        )
    };

    Some(PanelHeader { title, subtitle })
}
