use ratatui::{
    text::Line,
    widgets::{Borders, Padding, Wrap},
};

use super::*;

#[test]
fn centered_rect_is_within_bounds() {
    let area = Rect::new(0, 0, 100, 40);
    let result = centered_rect(area, 50, 70);
    assert!(result.x >= area.x);
    assert!(result.y >= area.y);
    assert!(result.right() <= area.right());
    assert!(result.bottom() <= area.bottom());
}

#[test]
fn centered_rect_is_centered() {
    let area = Rect::new(0, 0, 100, 40);
    let result = centered_rect(area, 50, 70);
    assert_eq!(result.width, 50);
    assert_eq!(result.height, 28);
    assert_eq!(result.x, 25);
    assert_eq!(result.y, 6);
}

#[test]
fn centered_rect_clamps_to_minimum() {
    let area = Rect::new(0, 0, 40, 12);
    let result = centered_rect(area, 10, 10);
    assert_eq!(result.width, 30);
    assert_eq!(result.height, 10);
}

#[test]
fn centered_rect_does_not_exceed_area() {
    let area = Rect::new(0, 0, 20, 8);
    let result = centered_rect(area, 200, 200);
    assert_eq!(result.width, 20);
    assert_eq!(result.height, 8);
}

#[test]
fn centered_rect_with_non_zero_origin() {
    let area = Rect::new(10, 5, 100, 40);
    let result = centered_rect(area, 50, 50);
    assert!(result.x >= area.x);
    assert!(result.y >= area.y);
    assert!(result.right() <= area.right());
    assert!(result.bottom() <= area.bottom());
    let expected_x = 10 + (100 - 50) / 2;
    let expected_y = 5 + (40 - 20) / 2;
    assert_eq!(result.x, expected_x);
    assert_eq!(result.y, expected_y);
}

#[test]
fn centered_rect_zero_percent_uses_minimum() {
    let area = Rect::new(0, 0, 80, 24);
    let result = centered_rect(area, 0, 0);
    assert_eq!(result.width, 30);
    assert_eq!(result.height, 10);
}

fn popup_block() -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .padding(Padding::new(2, 2, 1, 1))
}

fn wrapped(lines: Vec<String>) -> Paragraph<'static> {
    Paragraph::new(lines.into_iter().map(Line::from).collect::<Vec<_>>()).wrap(Wrap { trim: false })
}

#[test]
fn content_sized_rect_keeps_minimum_width_for_short_content() {
    let area = Rect::new(0, 0, 100, 40);
    let content = wrapped(vec!["Loading...".into()]);
    let result = content_sized_rect(area, " Info ", &popup_block(), &content);
    assert_eq!(result, Rect::new(35, 17, 30, 5));
}

#[test]
fn content_sized_rect_height_follows_line_count() {
    let area = Rect::new(0, 0, 100, 40);
    let content = wrapped(vec!["a".into(), "b".into(), "c".into()]);
    let result = content_sized_rect(area, "", &popup_block(), &content);
    assert_eq!(result.height, 3 + 4);
}

#[test]
fn content_sized_rect_width_follows_widest_line() {
    let area = Rect::new(0, 0, 100, 40);
    let content = wrapped(vec!["short".into(), "x".repeat(50)]);
    let result = content_sized_rect(area, "", &popup_block(), &content);
    assert_eq!(result.width, 50 + 6);
    assert_eq!(result.height, 2 + 4);
    assert_eq!(result.x, (100 - 56) / 2);
}

#[test]
fn content_sized_rect_measures_display_width() {
    let area = Rect::new(0, 0, 100, 40);
    let content = wrapped(vec!["Привет — 👍".repeat(4)]);
    let result = content_sized_rect(area, "", &popup_block(), &content);
    assert_eq!(result.width, 44 + 6);
}

#[test]
fn content_sized_rect_fits_title_wider_than_content() {
    let area = Rect::new(0, 0, 100, 40);
    let title = format!(" {} ", "t".repeat(40));
    let content = wrapped(vec!["Loading...".into()]);
    let result = content_sized_rect(area, &title, &popup_block(), &content);
    assert_eq!(result.width, 42 + 2);
}

#[test]
fn content_sized_rect_caps_width_and_wraps_long_lines() {
    let area = Rect::new(0, 0, 100, 40);
    let content = wrapped(vec!["word ".repeat(30).trim_end().to_owned()]);
    let result = content_sized_rect(area, "", &popup_block(), &content);
    assert_eq!(result.width, 80);
    // 74 inner columns fit 15 of the 30 words per row.
    assert_eq!(result.height, 2 + 4);
}

#[test]
fn content_sized_rect_caps_title_width() {
    let area = Rect::new(0, 0, 100, 40);
    let title = "t".repeat(200);
    let content = wrapped(vec!["Loading...".into()]);
    let result = content_sized_rect(area, &title, &popup_block(), &content);
    assert_eq!(result.width, 80);
}

#[test]
fn content_sized_rect_caps_height_with_vertical_margin() {
    let area = Rect::new(0, 0, 100, 40);
    let content = wrapped((0..100).map(|i| i.to_string()).collect());
    let result = content_sized_rect(area, "", &popup_block(), &content);
    assert_eq!(result.height, 38);
    assert_eq!(result.y, 1);
}

#[test]
fn content_sized_rect_minimum_width_does_not_exceed_area() {
    let area = Rect::new(0, 0, 20, 10);
    let content = wrapped(vec!["Loading...".into()]);
    let result = content_sized_rect(area, "", &popup_block(), &content);
    assert_eq!(result.width, 20);
    assert_eq!(result.x, 0);
}

#[test]
fn content_sized_rect_does_not_overflow_on_wide_area() {
    let area = Rect::new(0, 0, 1000, 40);
    let content = wrapped(vec!["x".repeat(900)]);
    let result = content_sized_rect(area, "", &popup_block(), &content);
    assert_eq!(result.width, 800);
}

#[test]
fn content_sized_rect_with_non_zero_origin() {
    let area = Rect::new(10, 5, 100, 40);
    let content = wrapped(vec!["Loading...".into()]);
    let result = content_sized_rect(area, "", &popup_block(), &content);
    assert_eq!(result, Rect::new(10 + 35, 5 + 17, 30, 5));
}

#[test]
fn max_content_width_is_the_widest_popup_minus_its_frame() {
    let area = Rect::new(0, 0, 100, 40);
    let max_width = max_content_width(area, &popup_block());

    let content = wrapped(vec!["x".repeat(usize::from(max_width))]);
    let result = content_sized_rect(area, "", &popup_block(), &content);

    assert_eq!(max_width, 80 - 6);
    assert_eq!(result.height, 1 + 4);
}

fn numbered_lines(count: usize) -> Vec<Line<'static>> {
    (0..count)
        .map(|i| Line::from(format!("line {i:02}")))
        .collect()
}

fn scrollable_popup_on(
    width: u16,
    height: u16,
    lines: Vec<Line<'static>>,
    close_keys: Option<&str>,
    scroll: &mut PopupScroll,
) -> (Vec<String>, Rect) {
    use ratatui::{backend::TestBackend, Terminal};

    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| {
            render_scrollable_popup(
                frame,
                frame.area(),
                " Title ",
                popup_block().title(" Title "),
                lines,
                close_keys.map(PopupFooter::close),
                scroll,
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    (rendered_rows(buffer), rendered_border_rect(buffer).unwrap())
}

fn scrollable_popup(
    height: u16,
    lines: Vec<Line<'static>>,
    close_keys: Option<&str>,
    scroll: &mut PopupScroll,
) -> (Vec<String>, Rect) {
    scrollable_popup_on(60, height, lines, close_keys, scroll)
}

/// The popup's rows between its top and bottom padding, without the frame.
fn inner_rows(rows: &[String], rect: Rect) -> Vec<String> {
    rows[usize::from(rect.y) + 2..usize::from(rect.bottom()) - 2]
        .iter()
        .map(|row| {
            row.chars()
                .skip(usize::from(rect.x) + 3)
                .take(usize::from(rect.width) - 6)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

#[test]
fn scrollable_popup_that_fits_ends_with_the_close_keys() {
    let mut scroll = PopupScroll::default();

    let (rows, rect) = scrollable_popup(40, numbered_lines(2), Some("q or Esc"), &mut scroll);

    assert_eq!(
        inner_rows(&rows, rect),
        vec!["line 00", "line 01", "", "Press q or Esc to close"]
    );
    assert_eq!((rect.width, rect.height), (30, 4 + 4));
}

fn popup_with_an_action(height: u16, line_count: usize) -> Vec<String> {
    use ratatui::{backend::TestBackend, Terminal};

    let footer = PopupFooter {
        action: Some("Enter open"),
        close_keys: "q or Esc",
    };
    let mut terminal = Terminal::new(TestBackend::new(60, height)).unwrap();
    terminal
        .draw(|frame| {
            render_scrollable_popup(
                frame,
                frame.area(),
                " Title ",
                popup_block().title(" Title "),
                numbered_lines(line_count),
                Some(footer),
                &mut PopupScroll::default(),
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let rect = rendered_border_rect(buffer).unwrap();
    inner_rows(&rendered_rows(buffer), rect)
}

#[test]
fn scrollable_popup_that_fits_names_its_action_before_the_close_keys() {
    assert_eq!(
        popup_with_an_action(40, 1),
        vec!["line 00", "", "Enter open, q or Esc close"]
    );
}

#[test]
fn scrollable_popup_that_does_not_fit_names_its_action_after_the_scroll_keys() {
    assert_eq!(
        popup_with_an_action(12, 20).last().unwrap(),
        "j/k scroll, Enter open, q or Esc close"
    );
}

#[test]
fn scrollable_popup_without_close_keys_has_no_footer() {
    let mut scroll = PopupScroll::default();

    let (rows, rect) = scrollable_popup(40, numbered_lines(2), None, &mut scroll);

    assert_eq!(inner_rows(&rows, rect), vec!["line 00", "line 01"]);
}

#[test]
fn scrollable_popup_that_fits_drops_the_scrolling() {
    let mut scroll = PopupScroll::default();
    scroll.scroll_down();

    let (rows, rect) = scrollable_popup(40, numbered_lines(2), Some("q or Esc"), &mut scroll);

    assert_eq!(scroll.offset(), 0);
    assert_eq!(inner_rows(&rows, rect)[0], "line 00");
}

#[test]
fn scrollable_popup_that_does_not_fit_shows_the_top_and_the_scroll_hint() {
    let mut scroll = PopupScroll::default();

    let (rows, rect) = scrollable_popup(12, numbered_lines(20), Some("q or Esc"), &mut scroll);

    assert_eq!(
        inner_rows(&rows, rect),
        vec![
            "line 00",
            "line 01",
            "line 02",
            "line 03",
            "",
            "j/k scroll, q or Esc close"
        ]
    );
    assert_eq!((rect.y, rect.height), (1, 10));
}

#[test]
fn scrollable_popup_scrolls_its_lines_under_a_fixed_hint() {
    let mut scroll = PopupScroll::default();
    scroll.scroll_down();
    scroll.scroll_down();

    let (rows, rect) = scrollable_popup(12, numbered_lines(20), Some("q or Esc"), &mut scroll);

    assert_eq!(
        inner_rows(&rows, rect),
        vec![
            "line 02",
            "line 03",
            "line 04",
            "line 05",
            "",
            "j/k scroll, q or Esc close"
        ]
    );
    assert_eq!(scroll.offset(), 2);
}

#[test]
fn scrollable_popup_stops_at_the_last_line() {
    let mut scroll = PopupScroll::default();
    for _ in 0..100 {
        scroll.scroll_down();
    }

    let (rows, rect) = scrollable_popup(12, numbered_lines(20), Some("q or Esc"), &mut scroll);

    assert_eq!(scroll.offset(), 16);
    assert_eq!(
        inner_rows(&rows, rect)[..4],
        ["line 16", "line 17", "line 18", "line 19"]
    );
}

#[test]
fn scrollable_popup_without_close_keys_scrolls_over_its_whole_height() {
    let mut scroll = PopupScroll::default();
    for _ in 0..100 {
        scroll.scroll_down();
    }

    let (rows, rect) = scrollable_popup(12, numbered_lines(20), None, &mut scroll);

    assert_eq!(scroll.offset(), 14);
    assert_eq!(inner_rows(&rows, rect).last().unwrap(), "line 19");
}

#[test]
fn scrollable_popup_is_wide_enough_for_the_scroll_hint() {
    let mut scroll = PopupScroll::default();
    let keys = "q, Esc or another key";

    let (rows, rect) = scrollable_popup(12, numbered_lines(20), Some(keys), &mut scroll);

    let hint = format!("j/k scroll, {keys} close");
    assert_eq!(usize::from(rect.width), hint.len() + 6);
    assert_eq!(inner_rows(&rows, rect).last().unwrap(), &hint);
}

#[test]
fn scrollable_popup_wraps_the_scroll_hint_on_a_narrow_terminal() {
    let mut scroll = PopupScroll::default();

    let (rows, rect) =
        scrollable_popup_on(30, 12, numbered_lines(20), Some("q or Esc"), &mut scroll);

    assert_eq!(
        inner_rows(&rows, rect),
        vec![
            "line 00",
            "line 01",
            "line 02",
            "",
            "j/k scroll, q or Esc",
            "close"
        ]
    );
}
