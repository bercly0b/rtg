//! Message list rendering logic.
//!
//! Handles visual formatting of messages including:
//! - Multi-line message display (time + sender on first line, text on second)
//! - Sender grouping (consecutive messages from same sender show name only once)
//! - Date separators between messages from different days
//! - Media type indicators

mod content_spans;
mod forward;
mod line_builder;
mod reply;
mod text_utils;

use ratatui::{
    layout::Alignment,
    text::{Line, Span},
};

use crate::domain::local_time::LocalDate;
use crate::domain::message::{
    ForwardInfo, Message, MessageMedia, MessageStatus, ReplyInfo, TextLink,
};

use super::styles;

use line_builder::build_message_lines;
pub(super) use reply::truncate_to_width;
use text_utils::{effective_sender_name, format_date, format_time, timestamp_to_date};

/// Represents a visual element in the messages list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageListElement {
    /// Date separator line (e.g., "——— 14 Feb 2026 ———").
    DateSeparator(String),
    /// A message with optional sender display.
    Message {
        time: String,
        show_time: bool,
        sender: Option<String>,
        is_outgoing: bool,
        content: String,
        status: MessageStatus,
        /// Media kind; its label is the content line `file_meta` is appended to.
        media: MessageMedia,
        /// File metadata line (e.g. "download=yes, size=15.5KB, duration=0:03").
        file_meta: Option<String>,
        /// Reply preview: sender name and text of the replied-to message.
        reply_info: Option<Box<ReplyInfo>>,
        forward_info: Option<ForwardInfo>,
        /// Total number of reactions on this message.
        reaction_count: u32,
        /// Hyperlinks embedded in the message text (byte offsets into `Message::text`).
        links: Vec<TextLink>,
        /// Whether the message has been edited.
        is_edited: bool,
        /// Whether this is a service/system message.
        is_service: bool,
        /// Whether the message has message buttons.
        has_buttons: bool,
    },
}

/// Builds a list of visual elements from messages.
///
/// Groups consecutive messages from the same sender and inserts date separators.
pub fn build_message_list_elements(messages: &[Message]) -> Vec<MessageListElement> {
    let mut elements = Vec::new();
    let mut prev_date: Option<LocalDate> = None;
    let mut prev_sender: Option<&str> = None;
    let mut prev_time: Option<String> = None;

    for message in messages {
        let msg_date = timestamp_to_date(message.timestamp_ms);

        // Insert date separator if date changed
        if prev_date != Some(msg_date) {
            elements.push(MessageListElement::DateSeparator(format_date(msg_date)));
            prev_sender = None; // Reset sender grouping on date change
            prev_time = None;
        }

        let sender_name = effective_sender_name(message);
        let time = format_time(message.timestamp_ms);

        if message.is_service {
            elements.push(MessageListElement::Message {
                time: time.clone(),
                show_time: true,
                sender: Some(sender_name.to_owned()),
                is_outgoing: message.is_outgoing,
                content: message.display_content(),
                status: message.status,
                media: message.media,
                file_meta: None,
                reply_info: None,
                forward_info: None,
                reaction_count: message.reaction_count,
                links: Vec::new(),
                is_edited: false,
                is_service: true,
                has_buttons: false,
            });
            prev_sender = None;
            prev_time = None;
            prev_date = Some(msg_date);
            continue;
        }

        // Show sender only if different from previous message
        let show_sender = prev_sender != Some(sender_name);
        let sender = if show_sender {
            Some(sender_name.to_owned())
        } else {
            None
        };

        // Show time only on the first message in a same-sender group,
        // or when HH:MM changes within the group.
        let show_time = show_sender || prev_time.as_deref() != Some(&time);

        let file_meta = if let Some(ci) = &message.call_info {
            Some(crate::domain::message::build_call_metadata_display(
                ci,
                message.is_outgoing,
            ))
        } else if message.media == MessageMedia::Sticker {
            Some("Sticker".to_owned())
        } else {
            message.file_info.as_ref().map(|fi| {
                crate::domain::message::build_file_metadata_display(
                    message.media,
                    message.status,
                    fi,
                )
            })
        };

        elements.push(MessageListElement::Message {
            time: time.clone(),
            show_time,
            sender,
            is_outgoing: message.is_outgoing,
            content: message.display_content(),
            status: message.status,
            media: message.media,
            file_meta,
            reply_info: message.reply_to.clone().map(Box::new),
            forward_info: message.forward_info.clone(),
            reaction_count: message.reaction_count,
            links: message.links.clone(),
            is_edited: message.is_edited,
            is_service: false,
            has_buttons: !message.buttons.is_empty(),
        });

        prev_date = Some(msg_date);
        prev_sender = Some(sender_name);
        prev_time = Some(time);
    }

    elements
}

/// The line shown under a message with message buttons. It names the key
/// bound to the button picker; `None` when no key is.
pub fn buttons_marker(key_label: Option<&str>) -> String {
    match key_label {
        Some("b") => "[(b)uttons]".to_owned(),
        Some(key) => format!("[buttons ({key})]"),
        None => "[buttons]".to_owned(),
    }
}

/// Converts a message index to the corresponding element index in the list.
///
/// Since the element list contains both messages and date separators,
/// this function finds the element index for a given message index.
/// Returns `None` if the message index is out of range.
pub fn message_index_to_element_index(
    elements: &[MessageListElement],
    message_index: usize,
) -> Option<usize> {
    let mut msg_count = 0;

    for (elem_idx, element) in elements.iter().enumerate() {
        if matches!(element, MessageListElement::Message { .. }) {
            if msg_count == message_index {
                return Some(elem_idx);
            }
            msg_count += 1;
        }
    }

    None
}

/// Converts a list element to `Text` for the custom `ChatMessageList` widget.
///
/// `max_width` is the available width in terminal columns for wrapping long lines.
/// Pass `0` to disable wrapping. `buttons_marker` goes under a message that
/// has message buttons.
pub fn element_to_text(
    element: &MessageListElement,
    max_width: usize,
    buttons_marker: &str,
) -> ratatui::text::Text<'static> {
    match element {
        MessageListElement::DateSeparator(date) => {
            let separator = format!("——— {} ———", date);
            let line = Line::from(vec![Span::styled(
                separator,
                styles::date_separator_style(),
            )])
            .alignment(Alignment::Center);
            ratatui::text::Text::from(vec![Line::default(), line, Line::default()])
        }
        MessageListElement::Message {
            time: _,
            show_time: _,
            sender,
            is_outgoing: _,
            content,
            status: _,
            media: _,
            file_meta: _,
            reply_info: _,
            forward_info: _,
            reaction_count,
            links: _,
            is_edited: _,
            is_service: true,
            has_buttons: _,
        } => {
            let text = match sender.as_deref() {
                Some(name) => format!("{} {}", name, content),
                None => content.clone(),
            };
            let mut spans = vec![Span::styled(text, styles::service_message_style())];
            if *reaction_count > 0 {
                let badge = if *reaction_count == 1 {
                    " [♡]".to_owned()
                } else {
                    format!(" [♡×{}]", reaction_count)
                };
                spans.push(Span::styled(badge, styles::message_reaction_style()));
            }
            let line = Line::from(spans).alignment(Alignment::Center);
            ratatui::text::Text::from(vec![line])
        }
        MessageListElement::Message {
            time,
            show_time,
            sender,
            is_outgoing,
            content,
            status,
            media,
            file_meta,
            reply_info,
            forward_info,
            reaction_count,
            links,
            is_edited,
            is_service: _,
            has_buttons,
        } => {
            let lines = build_message_lines(
                time,
                *show_time,
                sender.as_deref(),
                *is_outgoing,
                content,
                *status,
                media.display_label(),
                file_meta.as_deref(),
                reply_info.as_deref(),
                forward_info.as_ref(),
                *reaction_count,
                links,
                max_width,
                *is_edited,
                false,
                has_buttons.then_some(buttons_marker),
            );
            ratatui::text::Text::from(lines)
        }
    }
}

#[cfg(test)]
mod tests;
