//! Message line construction.
//!
//! Assembles the visual lines for a single message: header, reply preview,
//! wrapped content with link highlighting, metadata badges, and status indicators.

use ratatui::{
    style::Style,
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::domain::message::{ForwardInfo, MessageStatus, ReplyInfo, TextLink};
use crate::ui::styles;

use super::content_spans::build_content_line_spans_linked;
use super::forward::build_forward_line;
use super::reply::build_reply_line;
use super::text_utils::wrap_line;

/// Indentation that aligns content with the message time column.
const MESSAGE_INDENT: &str = "      ";

#[allow(
    clippy::too_many_arguments,
    reason = "each argument is a separate part of the rendered message"
)]
pub(super) fn build_message_lines(
    time: &str,
    show_time: bool,
    sender: Option<&str>,
    is_outgoing: bool,
    content: &str,
    status: MessageStatus,
    media_label: Option<&str>,
    file_meta: Option<&str>,
    reply_info: Option<&ReplyInfo>,
    forward_info: Option<&ForwardInfo>,
    reaction_count: u32,
    links: &[TextLink],
    max_width: usize,
    is_edited: bool,
    is_service: bool,
    buttons_marker: Option<&str>,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let indent = MESSAGE_INDENT;
    let content_width = max_width.saturating_sub(indent.len());

    // Compute link byte ranges in content space.
    // Links have offsets into Message::text, but content may have a media label prefix.
    let link_offset_adj = if content.starts_with('[') {
        content.find('\n').map(|p| p + 1).unwrap_or(0)
    } else {
        0
    };
    let link_ranges: Vec<(usize, usize)> = links
        .iter()
        .map(|l| {
            (
                l.offset + link_offset_adj,
                l.offset + l.length + link_offset_adj,
            )
        })
        .collect();

    let content_start;
    if let Some(sender) = sender {
        let header_line = build_message_header_line(time, show_time, sender, is_outgoing);
        lines.push(header_line);

        if let Some(reply) = reply_info {
            lines.push(build_reply_line(reply, indent, content_width));
        }
        if let Some(fwd) = forward_info {
            lines.push(build_forward_line(fwd, indent, content_width));
        }
        content_start = lines.len();

        if content.is_empty() {
            lines.push(Line::from(vec![
                Span::raw(indent.to_owned()),
                Span::styled("[Empty message]".to_owned(), styles::message_media_style()),
            ]));
        } else {
            build_indented_content_lines(
                &mut lines,
                content,
                0,
                indent,
                content_width,
                &link_ranges,
                is_service,
            );
        }
    } else {
        if let Some(reply) = reply_info {
            lines.push(build_reply_line(reply, indent, content_width));
        }
        if let Some(fwd) = forward_info {
            lines.push(build_forward_line(fwd, indent, content_width));
        }
        content_start = lines.len();

        let time_span = if show_time {
            Span::styled(format!("{:>5} ", time), styles::message_time_style())
        } else {
            Span::raw(indent.to_owned())
        };

        build_grouped_message_lines(
            &mut lines,
            content,
            time_span,
            indent,
            content_width,
            &link_ranges,
            is_service,
        );
    }

    let meta_ends_message = file_meta.is_some_and(|meta| {
        append_file_meta(&mut lines, content_start, media_label, meta, max_width)
    });
    // Markers after wrapped metadata must not undo the wrap by overflowing
    // its last line; after message text they keep the same-line placement.
    let marker_line_limit = (meta_ends_message && max_width > 0).then_some(max_width);

    if reaction_count > 0 {
        let badge = if reaction_count == 1 {
            " [♡]".to_owned()
        } else {
            format!(" [♡×{}]", reaction_count)
        };
        append_trailing_marker(
            &mut lines,
            badge,
            styles::message_reaction_style(),
            marker_line_limit,
        );
    }

    let status_marker = match status {
        MessageStatus::Delivered => None,
        MessageStatus::Sending => Some((" sending...", styles::message_sending_style())),
        MessageStatus::NotSent => Some((" not sent", styles::message_not_sent_style())),
    };
    if let Some((marker, style)) = status_marker {
        append_trailing_marker(&mut lines, marker.to_owned(), style, marker_line_limit);
    }

    if is_edited {
        append_trailing_marker(
            &mut lines,
            " edited".to_owned(),
            styles::message_edited_style(),
            marker_line_limit,
        );
    }

    if let Some(marker) = buttons_marker {
        lines.push(Line::from(vec![
            Span::raw(MESSAGE_INDENT),
            Span::styled(marker.to_owned(), styles::message_buttons_marker_style()),
        ]));
    }

    lines
}

fn build_indented_content_lines(
    lines: &mut Vec<Line<'static>>,
    content: &str,
    start_pos: usize,
    indent: &str,
    content_width: usize,
    link_ranges: &[(usize, usize)],
    is_service: bool,
) {
    let mut content_pos = start_pos;
    for text_line in content.lines() {
        let mut seg_offset = 0;
        for wrapped in wrap_line(text_line, content_width) {
            let content_spans = build_content_line_spans_linked(
                &wrapped,
                content_pos + seg_offset,
                link_ranges,
                is_service,
            );
            let mut line_spans = vec![Span::raw(indent.to_owned())];
            line_spans.extend(content_spans);
            lines.push(Line::from(line_spans));
            seg_offset += wrapped.len();
        }
        content_pos += text_line.len() + 1;
    }
}

fn build_grouped_message_lines(
    lines: &mut Vec<Line<'static>>,
    content: &str,
    time_span: Span<'static>,
    indent: &str,
    content_width: usize,
    link_ranges: &[(usize, usize)],
    is_service: bool,
) {
    let mut content_lines = content.lines();

    if let Some(first_line) = content_lines.next() {
        let first_line_wrapped = wrap_line(first_line, content_width);
        let mut first_iter = first_line_wrapped.iter();
        let mut seg_offset = 0;

        if let Some(first_wrapped) = first_iter.next() {
            let mut spans = vec![time_span];
            spans.extend(build_content_line_spans_linked(
                first_wrapped,
                seg_offset,
                link_ranges,
                is_service,
            ));
            lines.push(Line::from(spans));
            seg_offset += first_wrapped.len();

            for wrapped in first_iter {
                let content_spans =
                    build_content_line_spans_linked(wrapped, seg_offset, link_ranges, is_service);
                let mut line_spans = vec![Span::raw(indent.to_owned())];
                line_spans.extend(content_spans);
                lines.push(Line::from(line_spans));
                seg_offset += wrapped.len();
            }
        }

        let remaining_start = first_line.len() + 1;
        let remaining = &content[remaining_start.min(content.len())..];
        if !remaining.is_empty() {
            build_indented_content_lines(
                lines,
                remaining,
                remaining_start,
                indent,
                content_width,
                link_ranges,
                is_service,
            );
        }
    } else {
        let mut spans = vec![time_span];
        spans.push(Span::styled(
            "[Empty message]".to_owned(),
            styles::message_media_style(),
        ));
        lines.push(Line::from(spans));
    }
}

/// Appends `marker` (which starts with a space) to the last line, or puts it
/// on a line of its own when it would make the last line wider than
/// `line_limit`.
fn append_trailing_marker(
    lines: &mut Vec<Line<'static>>,
    marker: String,
    style: Style,
    line_limit: Option<usize>,
) {
    let Some(last_line) = lines.last_mut() else {
        return;
    };
    if line_limit.is_some_and(|limit| last_line.width() + marker.width() > limit) {
        lines.push(Line::from(vec![
            Span::raw(MESSAGE_INDENT),
            Span::styled(marker.trim_start().to_owned(), style),
        ]));
    } else {
        last_line.spans.push(Span::styled(marker, style));
    }
}

/// Puts `meta` after the media label, wrapping what does not fit onto lines
/// inserted right below it. Returns whether the metadata ends the message.
///
/// Only content lines (from `content_start`) are searched for the label:
/// header, reply and forward lines may contain the same label as plain text
/// (e.g. a reply quoting a `[Voice]`).
fn append_file_meta(
    lines: &mut Vec<Line<'static>>,
    content_start: usize,
    media_label: Option<&str>,
    meta: &str,
    max_width: usize,
) -> bool {
    if lines.len() <= content_start {
        return false;
    }
    // Media without a label (e.g. stickers) get the metadata after the content.
    let target = media_label
        .and_then(|label| {
            lines[content_start..]
                .iter()
                .position(|line| line.spans.iter().any(|span| span.content == label))
        })
        .map_or(lines.len() - 1, |offset| content_start + offset);

    let style = styles::message_sending_style();
    let room = max_width.saturating_sub(lines[target].width() + 1);
    let head = if max_width == 0 {
        meta
    } else if room == 0 {
        ""
    } else {
        wrap_line(meta, room)
            .first()
            .map_or("", |head| &meta[..head.len()])
    };
    if !head.is_empty() {
        lines[target]
            .spans
            .push(Span::styled(format!(" {}", head), style));
    }

    let rest = &meta[head.len()..];
    let mut last = target;
    if !rest.is_empty() {
        let content_width = max_width.saturating_sub(MESSAGE_INDENT.len());
        for wrapped in wrap_line(rest, content_width) {
            last += 1;
            lines.insert(
                last,
                Line::from(vec![
                    Span::raw(MESSAGE_INDENT),
                    Span::styled(wrapped, style),
                ]),
            );
        }
    }
    last == lines.len() - 1
}

pub(super) fn build_message_header_line(
    time: &str,
    show_time: bool,
    sender: &str,
    is_outgoing: bool,
) -> Line<'static> {
    let time_span = if show_time {
        Span::styled(format!("{:>5} ", time), styles::message_time_style())
    } else {
        Span::raw(MESSAGE_INDENT.to_owned())
    };

    let sender_span = Span::styled(
        format!("{}:", sender),
        styles::sender_name_style(sender, is_outgoing),
    );

    Line::from(vec![time_span, sender_span])
}
