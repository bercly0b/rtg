//! Shared utilities for popup overlays.

use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::domain::popup_scroll::PopupScroll;

use super::styles;

/// Keeps short states like "Loading..." from collapsing the popup and the
/// width from jumping when the content arrives.
pub(super) const MIN_CONTENT_WIDTH: u16 = 30;
const MAX_CONTENT_WIDTH_PERCENT: u32 = 80;
/// Rows kept free above and below a content-sized popup.
const VERTICAL_MARGIN: u16 = 1;
/// The block title sits on the top border between the two corner cells.
const TITLE_CORNERS_WIDTH: u16 = 2;

/// Computes a centered rectangle within the given area.
///
/// `percent_x` and `percent_y` control the popup size as a percentage
/// of the available area. Minimum size is clamped to 30x10.
pub fn centered_rect(area: Rect, percent_x: u16, percent_y: u16) -> Rect {
    let popup_width = (area.width * percent_x / 100).max(30).min(area.width);
    let popup_height = (area.height * percent_y / 100).max(10).min(area.height);

    centered(area, popup_width, popup_height)
}

/// Computes a centered rectangle sized to fit `content` framed by `block`.
///
/// Width follows the widest content line or the `title`, clamped between
/// `MIN_CONTENT_WIDTH` and `MAX_CONTENT_WIDTH_PERCENT` of the area; `content`
/// should wrap so that longer lines stay visible. Height follows the line
/// count at that width, capped at the area height minus `VERTICAL_MARGIN` on
/// each side; anything beyond the cap is cut off.
///
/// `content` must not have a block set: `block` is measured separately.
pub fn content_sized_rect(
    area: Rect,
    title: &str,
    block: &Block<'_>,
    content: &Paragraph<'_>,
) -> Rect {
    let (chrome_width, chrome_height) = chrome_size(block);
    let max_width = max_popup_width(area);
    let max_height = area.height.saturating_sub(2 * VERTICAL_MARGIN);

    let content_width = saturating_u16(content.line_width()).saturating_add(chrome_width);
    let title_width = saturating_u16(title.width()).saturating_add(TITLE_CORNERS_WIDTH);
    let width = content_width
        .max(title_width)
        .max(MIN_CONTENT_WIDTH)
        .min(max_width);

    let content_height = saturating_u16(content.line_count(width.saturating_sub(chrome_width)));
    let height = content_height.saturating_add(chrome_height).min(max_height);

    centered(area, width, height)
}

/// The keys a scrollable popup names in its footer.
#[derive(Debug, Clone, Copy)]
pub struct PopupFooter<'a> {
    /// A key with what it does, e.g. `Enter open chat`.
    pub action: Option<&'a str>,
    /// The keys that close the popup, e.g. `q, ? or Esc`.
    pub close_keys: &'a str,
}

impl<'a> PopupFooter<'a> {
    pub fn close(close_keys: &'a str) -> Self {
        Self {
            action: None,
            close_keys,
        }
    }

    fn fitting(self) -> String {
        let keys = self.close_keys;
        match self.action {
            Some(action) => format!("{action}, {keys} close"),
            None => format!("Press {keys} to close"),
        }
    }

    fn scrolling(self) -> String {
        let keys = self.close_keys;
        match self.action {
            Some(action) => format!("j/k scroll, {action}, {keys} close"),
            None => format!("j/k scroll, {keys} close"),
        }
    }
}

/// Draws a content-sized popup whose `lines` scroll when they do not fit.
///
/// `footer` stays in place under the scrolled lines. `None` leaves the popup
/// without a footer.
///
/// `scroll` is clamped to what is left below the visible lines and written
/// back, so key presses past the end are dropped here.
pub fn render_scrollable_popup(
    frame: &mut Frame<'_>,
    area: Rect,
    title: &str,
    block: Block<'_>,
    lines: Vec<Line<'_>>,
    footer: Option<PopupFooter<'_>>,
    scroll: &mut PopupScroll,
) {
    let footer_lines = |text: String| {
        vec![
            Line::from(""),
            Line::from(Span::styled(text, styles::help_popup_footer_style())),
        ]
    };
    let close_footer = footer.map(|footer| footer_lines(footer.fitting()));
    let scroll_footer = footer.map(|footer| footer_lines(footer.scrolling()));
    let with_footer = |footer: &Option<Vec<Line<'static>>>| {
        let mut all = lines.clone();
        all.extend(footer.iter().flatten().cloned());
        wrapped(all)
    };

    let unscrolled = with_footer(&close_footer);
    let popup_area = content_sized_rect(area, title, &block, &unscrolled);
    let inner = block.inner(popup_area);
    if unscrolled.line_count(inner.width) <= usize::from(inner.height) {
        scroll.reset();
        frame.render_widget(Clear, popup_area);
        frame.render_widget(unscrolled.block(block), popup_area);
        return;
    }

    let popup_area = content_sized_rect(area, title, &block, &with_footer(&scroll_footer));
    let inner = block.inner(popup_area);
    let footer_height = scroll_footer.clone().map_or(0, |footer| {
        saturating_u16(wrapped(footer).line_count(inner.width)).min(inner.height)
    });
    let content_area = Rect {
        height: inner.height - footer_height,
        ..inner
    };
    let footer_area = Rect {
        y: content_area.bottom(),
        height: footer_height,
        ..inner
    };

    let content = wrapped(lines);
    let hidden = content
        .line_count(content_area.width)
        .saturating_sub(usize::from(content_area.height));
    scroll.clamp(saturating_u16(hidden));
    frame.render_widget(Clear, popup_area);
    frame.render_widget(block, popup_area);
    frame.render_widget(content.scroll((scroll.offset(), 0)), content_area);
    if let Some(footer) = scroll_footer {
        frame.render_widget(wrapped(footer), footer_area);
    }
}

fn wrapped(lines: Vec<Line<'_>>) -> Paragraph<'_> {
    Paragraph::new(lines).wrap(Wrap { trim: false })
}

/// The widest content a content-sized popup framed by `block` can show
/// without wrapping it.
pub(super) fn max_content_width(area: Rect, block: &Block<'_>) -> u16 {
    let (chrome_width, _) = chrome_size(block);
    max_popup_width(area).saturating_sub(chrome_width)
}

/// The tallest content a content-sized popup framed by `block` can show.
pub(super) fn max_content_height(area: Rect, block: &Block<'_>) -> u16 {
    let (_, chrome_height) = chrome_size(block);
    area.height
        .saturating_sub(2 * VERTICAL_MARGIN)
        .saturating_sub(chrome_height)
}

fn max_popup_width(area: Rect) -> u16 {
    let max_width = (u32::from(area.width) * MAX_CONTENT_WIDTH_PERCENT / 100) as u16;
    max_width.max(MIN_CONTENT_WIDTH).min(area.width)
}

fn chrome_size(block: &Block<'_>) -> (u16, u16) {
    let unbounded = Rect::new(0, 0, u16::MAX, u16::MAX);
    let inner = block.inner(unbounded);
    (
        unbounded.width - inner.width,
        unbounded.height - inner.height,
    )
}

pub(super) fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;

    Rect::new(x, y, width, height)
}

pub(super) fn saturating_u16(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

#[cfg(test)]
pub(super) fn rendered_border_rect(buffer: &ratatui::buffer::Buffer) -> Option<Rect> {
    let area = buffer.area;
    let cells = || {
        (area.top()..area.bottom()).flat_map(|y| (area.left()..area.right()).map(move |x| (x, y)))
    };
    let (left, top) = cells().find(|&pos| buffer[pos].symbol() == "┌")?;
    let (right, bottom) = cells().find(|&pos| buffer[pos].symbol() == "┘")?;

    Some(Rect::new(left, top, right - left + 1, bottom - top + 1))
}

#[cfg(test)]
pub(super) fn rendered_rows(buffer: &ratatui::buffer::Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests;
