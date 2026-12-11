use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, Padding, Paragraph},
    Frame,
};

use super::render_horizontal_separator;
use super::text_utils::truncate_to_display_width;

const PANEL_HEADER_TEXT_HEIGHT: u16 = 2;

pub(super) struct PanelHeader {
    pub title: Span<'static>,
    pub subtitle: Span<'static>,
}

/// Draws the panel header and the line under it at the top of `area` and
/// returns what is left of the area for the panel's content.
pub(super) fn render_panel_header(frame: &mut Frame<'_>, area: Rect, header: PanelHeader) -> Rect {
    let [header_area, separator_area, content_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(PANEL_HEADER_TEXT_HEIGHT),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(area);

    let width = header_area.width.saturating_sub(2) as usize;
    let lines: Vec<Line<'static>> = [header.title, header.subtitle]
        .into_iter()
        .map(|span| {
            let (text, _) = truncate_to_display_width(&span.content, width);
            Line::from(Span::styled(text, span.style))
        })
        .collect();

    let paragraph = Paragraph::new(lines).block(Block::new().padding(Padding::horizontal(1)));
    frame.render_widget(paragraph, header_area);
    render_horizontal_separator(frame, separator_area);

    content_area
}

/// Says how many `noun`s of a list hold something unread.
pub(super) fn unread_label(count: usize, noun: &str) -> String {
    match count {
        0 => format!("no unread {noun}s"),
        1 => format!("1 unread {noun}"),
        _ => format!("{count} unread {noun}s"),
    }
}
