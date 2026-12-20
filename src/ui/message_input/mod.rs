//! Message input field rendering.

use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Padding, Paragraph},
    Frame,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::domain::{
    message_input_state::{EditContext, ForwardContext, MessageInputState, ReplyContext},
    shell_state::ActivePane,
};

use super::{message_rendering::truncate_to_width, styles};

/// Default placeholder text shown when the input is not focused and empty.
pub const PLACEHOLDER_TEXT: &str = "Press 'i' to type a message...";

/// Placeholder shown instead of the default prompt when the open forum topic
/// is closed and the user cannot post.
pub const TOPIC_CLOSED_PLACEHOLDER: &str = "Topic is closed";

/// Placeholder shown instead of the default prompt when the open chat is a
/// broadcast channel and the user cannot post.
pub const CHANNEL_READONLY_PLACEHOLDER: &str = "Channel is read-only";

/// Prompt symbol shown before the input text.
const PROMPT_SYMBOL: &str = "> ";

/// Returns the number of extra lines needed for the context preview (0 or 1).
pub fn reply_preview_height(input_state: &MessageInputState) -> u16 {
    if input_state.reply_to().is_some()
        || input_state.editing().is_some()
        || input_state.forward().is_some()
    {
        1
    } else {
        0
    }
}

/// Renders the message input field, including a reply preview line if active.
pub fn render_message_input(
    frame: &mut Frame<'_>,
    area: Rect,
    input_state: &MessageInputState,
    active_pane: ActivePane,
    placeholder: &str,
) {
    let is_focused = active_pane == ActivePane::MessageInput;

    let mut lines: Vec<Line<'static>> = Vec::new();

    // Context preview line (reply, editing or forward)
    if let Some(editing) = input_state.editing() {
        let effective_width = area.width.saturating_sub(2) as usize;
        lines.push(build_editing_preview_line(editing, effective_width));
    } else if let Some(forward) = input_state.forward() {
        let effective_width = area.width.saturating_sub(2) as usize;
        lines.push(build_forward_preview_line(forward, effective_width));
    } else if let Some(reply) = input_state.reply_to() {
        let effective_width = area.width.saturating_sub(2) as usize; // padding
        lines.push(build_reply_preview_line(reply, effective_width));
    }

    let reply_lines = lines.len() as u16;

    let effective_width = area.width.saturating_sub(2) as usize;

    let (input_lines, cursor_row, cursor_col) =
        wrap_input_with_cursor(input_state, is_focused, effective_width, placeholder);
    let visible_rows = area.height.saturating_sub(reply_lines);
    let first_row = first_visible_row(cursor_row, input_lines.len(), visible_rows);
    let cursor_row = cursor_row.saturating_sub(first_row);
    lines.extend(
        input_lines
            .into_iter()
            .skip(usize::from(first_row))
            .take(usize::from(visible_rows)),
    );

    let paragraph = Paragraph::new(ratatui::text::Text::from(lines))
        .block(Block::new().padding(Padding::horizontal(1)));

    frame.render_widget(paragraph, area);

    if is_focused {
        let cursor_x = area.x.saturating_add(1).saturating_add(cursor_col);
        let cursor_y = area
            .y
            .saturating_add(reply_lines)
            .saturating_add(cursor_row);
        frame.set_cursor_position((cursor_x, cursor_y));
    }
}

/// The first row to show of a text of `total_rows` that does not fit into
/// `visible_rows`: the view follows the cursor and keeps it in the middle, so
/// the rows on both sides of it are in sight.
fn first_visible_row(cursor_row: u16, total_rows: usize, visible_rows: u16) -> u16 {
    let hidden_rows = total_rows.saturating_sub(usize::from(visible_rows));
    let centred = cursor_row.saturating_sub(visible_rows / 2);
    centred.min(u16::try_from(hidden_rows).unwrap_or(u16::MAX))
}

fn wrap_input_with_cursor(
    input_state: &MessageInputState,
    is_focused: bool,
    max_width: usize,
    placeholder: &str,
) -> (Vec<Line<'static>>, u16, u16) {
    if !is_focused {
        let text_style = if input_state.is_empty() {
            styles::input_placeholder_style()
        } else {
            styles::input_text_style()
        };
        let display_text = if input_state.is_empty() {
            placeholder
        } else {
            input_state.text()
        };
        let lines = display_text
            .split('\n')
            .enumerate()
            .map(|(i, line_text)| {
                if i == 0 {
                    Line::from(vec![
                        Span::styled(PROMPT_SYMBOL.to_owned(), styles::input_prompt_style()),
                        Span::styled(line_text.to_owned(), text_style),
                    ])
                } else {
                    Line::from(Span::styled(line_text.to_owned(), text_style))
                }
            })
            .collect();
        return (lines, 0, 0);
    }

    let full_text: String = format!("{}{}", PROMPT_SYMBOL, input_state.text());
    let prompt_char_count = PROMPT_SYMBOL.chars().count();
    let cursor_char_idx = prompt_char_count + input_state.cursor_position();

    if max_width == 0 {
        let line = Line::from(vec![
            Span::styled(PROMPT_SYMBOL.to_owned(), styles::input_prompt_style()),
            Span::styled(input_state.text().to_owned(), styles::input_text_style()),
        ]);
        return (vec![line], 0, cursor_char_idx as u16);
    }

    let mut visual_lines: Vec<String> = Vec::new();
    let mut current_line = String::new();
    let mut current_width: usize = 0;
    let mut cursor_row: usize = 0;
    let mut cursor_col: usize = 0;
    let mut char_idx: usize = 0;

    for ch in full_text.chars() {
        let ch_w = UnicodeWidthChar::width(ch).unwrap_or(0);

        if current_width + ch_w > max_width && !current_line.is_empty() {
            visual_lines.push(std::mem::take(&mut current_line));
            current_width = 0;
        }

        if char_idx == cursor_char_idx {
            cursor_row = visual_lines.len();
            cursor_col = current_width;
        }
        char_idx += 1;

        if ch == '\n' {
            visual_lines.push(std::mem::take(&mut current_line));
            current_width = 0;
            continue;
        }

        current_line.push(ch);
        current_width += ch_w;
    }

    visual_lines.push(current_line);

    if cursor_char_idx >= char_idx {
        cursor_row = visual_lines.len().saturating_sub(1);
        let last = visual_lines.last().unwrap_or(&String::new()).clone();
        cursor_col = last
            .chars()
            .map(|c| UnicodeWidthChar::width(c).unwrap_or(0))
            .sum();
    }

    let styled_lines: Vec<Line<'static>> = visual_lines
        .into_iter()
        .enumerate()
        .map(|(i, line_text)| {
            if i == 0 {
                let text_part = if line_text.len() >= PROMPT_SYMBOL.len() {
                    &line_text[PROMPT_SYMBOL.len()..]
                } else {
                    ""
                };
                Line::from(vec![
                    Span::styled(PROMPT_SYMBOL.to_owned(), styles::input_prompt_style()),
                    Span::styled(text_part.to_owned(), styles::input_text_style()),
                ])
            } else {
                Line::from(Span::styled(line_text, styles::input_text_style()))
            }
        })
        .collect();

    (styled_lines, cursor_row as u16, cursor_col as u16)
}

fn build_reply_preview_line(reply: &ReplyContext, available_width: usize) -> Line<'static> {
    let bar = "│ ";
    let sender = if reply.sender_name.is_empty() {
        String::new()
    } else {
        format!("{}: ", reply.sender_name)
    };

    let content_prefix = format!("{}{}", bar, sender);
    let max_text_width = available_width.saturating_sub(content_prefix.width());
    let first_line = reply.text.lines().next().unwrap_or("");
    let text = truncate_to_width(first_line, max_text_width);

    let mut spans = vec![Span::styled(bar.to_owned(), styles::reply_bar_style())];
    if !sender.is_empty() {
        let is_outgoing = reply.sender_name == "You";
        spans.push(Span::styled(
            sender,
            styles::reply_sender_style(&reply.sender_name, is_outgoing),
        ));
    }
    spans.push(Span::styled(text, styles::reply_text_style()));

    Line::from(spans)
}

fn build_editing_preview_line(editing: &EditContext, available_width: usize) -> Line<'static> {
    let bar = "│ ";
    let label = "Editing: ";
    let prefix_width = bar.width() + label.width();
    let max_text_width = available_width.saturating_sub(prefix_width);
    let first_line = editing.original_text.lines().next().unwrap_or("");
    let text = truncate_to_width(first_line, max_text_width);

    Line::from(vec![
        Span::styled(bar.to_owned(), styles::reply_bar_style()),
        Span::styled(
            label.to_owned(),
            styles::reply_sender_style("Editing", false),
        ),
        Span::styled(text, styles::reply_text_style()),
    ])
}

fn build_forward_preview_line(forward: &ForwardContext, available_width: usize) -> Line<'static> {
    let bar = "│ ";
    let label = "Forward: ";
    let message = &forward.message;
    let sender_name = if message.is_outgoing {
        "You"
    } else {
        message.sender_name.as_str()
    };
    let sender = format!("{sender_name}: ");
    let prefix_width = bar.width() + label.width() + sender.width();
    let max_text_width = available_width.saturating_sub(prefix_width);
    let content = message.display_content();
    let text = truncate_to_width(content.lines().next().unwrap_or(""), max_text_width);

    Line::from(vec![
        Span::styled(bar.to_owned(), styles::reply_bar_style()),
        Span::styled(
            label.to_owned(),
            styles::reply_sender_style("Forward", false),
        ),
        Span::styled(
            sender,
            styles::reply_sender_style(sender_name, message.is_outgoing),
        ),
        Span::styled(text, styles::reply_text_style()),
    ])
}

#[cfg(test)]
mod tests;
