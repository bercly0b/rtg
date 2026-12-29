mod chat_list;
mod chat_list_item;
mod forum_topic_list_item;
mod messages_panel;
mod panel_header;
mod status_line;
pub(super) mod text_utils;

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    text::Line,
    widgets::Paragraph,
    Frame,
};

use crate::domain::{
    chat::ChatType,
    keymap::HelpGroup,
    layout::ColumnLayout,
    shell_state::{ActivePane, ShellState},
};

use super::button_picker_popup;
use super::chat_folder_picker_popup;
use super::chat_info_popup;
use super::chat_search_popup;
use super::command_popup;
use super::file_picker_popup;
use super::global_search_popup;
use super::help_popup;
use super::info_picker_popup;
use super::link_picker_popup;
use super::message_info_popup;
use super::message_input::{
    render_message_input, reply_preview_height, CHANNEL_READONLY_PLACEHOLDER, PLACEHOLDER_TEXT,
    TOPIC_CLOSED_PLACEHOLDER,
};
use super::pinned_messages_popup;
use super::reaction_picker_popup;
use super::styles;

/// `buttons_marker` is the line shown under a message with message buttons.
pub fn render(
    frame: &mut Frame<'_>,
    state: &mut ShellState,
    help_groups: &[HelpGroup],
    buttons_marker: &str,
) {
    let [content_area, status_separator_area, status_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());

    state.set_window_width(frame.area().width);
    let active_pane = state.active_pane();
    match state.layout() {
        ColumnLayout::TwoColumn => {
            // Horizontal split: chat list | separator (1 char) | messages+input
            let [chats_area, separator_area, messages_with_input_area] = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(30),
                    Constraint::Length(1),
                    Constraint::Percentage(70),
                ])
                .areas(content_area);

            chat_list::render_chat_list_panel(frame, chats_area, state, active_pane);
            render_vertical_separator(frame, separator_area);
            render_messages_with_input(
                frame,
                messages_with_input_area,
                state,
                active_pane,
                buttons_marker,
            );
        }
        ColumnLayout::SingleColumn if active_pane == ActivePane::ChatList => {
            chat_list::render_chat_list_panel(frame, content_area, state, active_pane);
        }
        ColumnLayout::SingleColumn => {
            render_messages_with_input(frame, content_area, state, active_pane, buttons_marker);
        }
    }

    render_horizontal_separator(frame, status_separator_area);
    let status = Paragraph::new(status_line::status_line(state, status_area.width as usize));
    frame.render_widget(status, status_area);

    if let Some(popup_state) = state.command_popup() {
        command_popup::render_command_popup(frame, frame.area(), popup_state);
    }

    if state.help_visible() {
        let mut scroll = state.help_scroll();
        help_popup::render_help_popup(
            frame,
            frame.area(),
            state.key_context(),
            help_groups,
            &mut scroll,
        );
        *state.help_scroll_mut() = scroll;
    }

    if let Some(info_state) = state.chat_info_popup() {
        let mut scroll = state.chat_info_scroll();
        chat_info_popup::render_chat_info_popup(frame, frame.area(), info_state, &mut scroll);
        *state.chat_info_scroll_mut() = scroll;
    }

    if let Some(msg_info_state) = state.message_info_popup() {
        let mut scroll = state.message_info_scroll();
        message_info_popup::render_message_info_popup(
            frame,
            frame.area(),
            msg_info_state,
            &mut scroll,
        );
        *state.message_info_scroll_mut() = scroll;
    }

    if let Some(picker_state) = state.reaction_picker() {
        reaction_picker_popup::render_reaction_picker(frame, frame.area(), picker_state);
    }

    if let Some(picker_state) = state.button_picker() {
        button_picker_popup::render_button_picker(frame, frame.area(), picker_state);
    }

    if let Some(search_state) = state.chat_search() {
        chat_search_popup::render_chat_search_popup(frame, frame.area(), search_state);
    }

    if let Some(search_state) = state.global_search() {
        global_search_popup::render_global_search(frame, frame.area(), search_state);
    }

    if let Some(pinned_state) = state.pinned_messages() {
        pinned_messages_popup::render_pinned_messages(frame, frame.area(), pinned_state);
    }

    if let Some(picker_state) = state.chat_folder_picker() {
        chat_folder_picker_popup::render_chat_folder_picker(
            frame,
            frame.area(),
            picker_state,
            state.unread_chat_counts(),
        );
    }

    if let Some(picker_state) = state.link_picker() {
        link_picker_popup::render_link_picker(frame, frame.area(), picker_state);
    }

    if let Some(picker_state) = state.info_picker() {
        info_picker_popup::render_info_picker(frame, frame.area(), picker_state);
    }

    if let Some(picker_state) = state.file_picker() {
        file_picker_popup::render_file_picker(frame, frame.area(), picker_state);
    }
}

fn render_messages_with_input(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &mut ShellState,
    active_pane: ActivePane,
    buttons_marker: &str,
) {
    if state.open_chat().is_open() {
        // Compute dynamic input height based on text length and available width.
        let input_height =
            status_line::compute_input_height(state.message_input().text(), area.width)
                .saturating_add(reply_preview_height(state.message_input()));

        // Split the messages panel into messages area, horizontal separator, and input field
        let [messages_area, input_separator_area, input_area] = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(1),
                Constraint::Length(1),
                Constraint::Length(input_height),
            ])
            .areas(area);

        messages_panel::render_messages_panel(
            frame,
            messages_area,
            state,
            active_pane,
            buttons_marker,
        );
        render_horizontal_separator(frame, input_separator_area);
        let placeholder = if state.open_chat().chat_type() == ChatType::Channel {
            CHANNEL_READONLY_PLACEHOLDER
        } else if state.open_topic_is_closed() {
            TOPIC_CLOSED_PLACEHOLDER
        } else {
            PLACEHOLDER_TEXT
        };
        render_message_input(
            frame,
            input_area,
            state.message_input(),
            active_pane,
            placeholder,
        );
    } else {
        // No chat open: hide the input field entirely and give the whole area
        // to the (empty) messages panel.
        messages_panel::render_messages_panel(frame, area, state, active_pane, buttons_marker);
    }
}

/// Renders a vertical separator line between panels.
fn render_vertical_separator(frame: &mut Frame<'_>, area: Rect) {
    let sep_style = styles::panel_separator_style();
    let lines: Vec<Line<'_>> = (0..area.height)
        .map(|_| Line::styled("\u{2502}", sep_style))
        .collect();
    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, area);
}

fn render_horizontal_separator(frame: &mut Frame<'_>, area: Rect) {
    let sep_style = styles::panel_separator_style();
    let line_str: String = "\u{2500}".repeat(area.width as usize);
    let paragraph = Paragraph::new(Line::styled(line_str, sep_style));
    frame.render_widget(paragraph, area);
}

/// Returns the appropriate title style for a panel based on active state.
fn panel_title_style(is_active: bool) -> Style {
    if is_active {
        styles::active_title_style()
    } else {
        styles::inactive_title_style()
    }
}

#[cfg(test)]
mod tests;
