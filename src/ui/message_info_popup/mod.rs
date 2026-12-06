use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Padding, Paragraph, Wrap},
    Frame,
};

use crate::domain::message_info_state::{
    format_unix_timestamp, MessageAuthor, MessageInfo, MessageInfoPopupState,
};

use super::{popup_utils, styles};

pub fn render_message_info_popup(frame: &mut Frame<'_>, area: Rect, state: &MessageInfoPopupState) {
    let title = " Message Info ";
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(styles::chat_info_popup_border_style())
        .padding(Padding::new(2, 2, 1, 1));

    let lines = build_info_lines(state);
    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });
    let popup_area = popup_utils::content_sized_rect(area, title, &block, &paragraph);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph.block(block), popup_area);
}

fn build_info_lines(state: &MessageInfoPopupState) -> Vec<Line<'static>> {
    match state {
        MessageInfoPopupState::Loading { .. } => {
            vec![Line::from(Span::styled(
                "Loading...",
                styles::chat_info_popup_value_style(),
            ))]
        }
        MessageInfoPopupState::Error => {
            vec![Line::from(Span::styled(
                "Failed to load message info",
                styles::command_popup_error_style(),
            ))]
        }
        MessageInfoPopupState::Loaded(info) => build_loaded_lines(info),
    }
}

fn build_loaded_lines(info: &MessageInfo) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut has_content = false;

    if let Some(author) = &info.author {
        lines.push(build_field_line("Author", &format_author(author)));
        has_content = true;
    }

    if !info.reactions.is_empty() {
        if has_content {
            lines.push(Line::from(""));
        }
        lines.push(Line::from(Span::styled(
            "Reactions",
            styles::chat_info_popup_label_style(),
        )));
        for r in &info.reactions {
            lines.push(Line::from(Span::styled(
                format!("  {} — {}", r.emoji, r.sender_name),
                styles::chat_info_popup_value_style(),
            )));
        }
        has_content = true;
    } else if !info.reaction_counts.is_empty() {
        if has_content {
            lines.push(Line::from(""));
        }
        lines.push(Line::from(Span::styled(
            "Reactions",
            styles::chat_info_popup_label_style(),
        )));
        for r in &info.reaction_counts {
            lines.push(Line::from(Span::styled(
                format!("  {} — {}", r.emoji, r.count),
                styles::chat_info_popup_value_style(),
            )));
        }
        has_content = true;
    }

    if !info.viewers.is_empty() {
        if has_content {
            lines.push(Line::from(""));
        }
        lines.push(Line::from(Span::styled(
            "Read by",
            styles::chat_info_popup_label_style(),
        )));
        for v in &info.viewers {
            let date = format_unix_timestamp(v.view_date);
            lines.push(Line::from(Span::styled(
                format!("  {} — {}", v.name, date),
                styles::chat_info_popup_value_style(),
            )));
        }
        has_content = true;
    }

    if let Some(read_date) = info.read_date {
        if has_content {
            lines.push(Line::from(""));
        }
        let date = format_unix_timestamp(read_date);
        lines.push(build_field_line("Read at", &date));
        has_content = true;
    }

    if let Some(edit_date) = info.edit_date {
        if has_content {
            lines.push(Line::from(""));
        }
        let date = format_unix_timestamp(edit_date);
        lines.push(build_field_line("Edited", &date));
        has_content = true;
    }

    if !has_content {
        lines.push(Line::from(Span::styled(
            "No additional info available",
            styles::chat_info_popup_value_style(),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Press q, Esc or m to close",
        styles::help_popup_footer_style(),
    )));

    lines
}

fn format_author(author: &MessageAuthor) -> String {
    match &author.username {
        Some(username) => format!("{} @{username}", author.name),
        None => author.name.clone(),
    }
}

fn build_field_line(label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{label}: "), styles::chat_info_popup_label_style()),
        Span::styled(value.to_owned(), styles::chat_info_popup_value_style()),
    ])
}

#[cfg(test)]
mod tests;
