use ratatui::{
    backend::TestBackend,
    layout::Rect,
    style::{Color, Style},
    text::Span,
    Terminal,
};

use super::super::panel_header::{render_panel_header, unread_label, PanelHeader};

fn render(width: u16, title: &str, subtitle: &str) -> (Vec<String>, Rect) {
    render_with_indicator(width, title, subtitle, None)
}

fn render_with_indicator(
    width: u16,
    title: &str,
    subtitle: &str,
    indicator: Option<&str>,
) -> (Vec<String>, Rect) {
    let mut terminal = Terminal::new(TestBackend::new(width, 6)).unwrap();
    let mut content_area = Rect::default();
    terminal
        .draw(|frame| {
            let header = PanelHeader {
                title: Span::styled(title.to_owned(), Style::default().fg(Color::Green)),
                subtitle: Span::raw(subtitle.to_owned()),
                indicator: indicator.map(|text| Span::raw(text.to_owned())),
            };
            content_area = render_panel_header(frame, frame.area(), header);
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let rows = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    (rows, content_area)
}

#[test]
fn header_is_two_left_aligned_rows_in_the_content_column() {
    let (rows, _) = render(30, "Alice", "online");

    assert_eq!(rows[0].trim_end(), " Alice");
    assert_eq!(rows[1].trim_end(), " online");
}

#[test]
fn header_is_set_apart_from_the_content_by_a_line_across_the_panel() {
    let (rows, content_area) = render(30, "Alice", "online");

    assert_eq!(rows[2], "\u{2500}".repeat(30));
    assert_eq!(content_area, Rect::new(0, 3, 30, 3));
}

#[test]
fn header_rows_keep_the_styles_they_were_given() {
    let mut terminal = Terminal::new(TestBackend::new(30, 6)).unwrap();
    terminal
        .draw(|frame| {
            let header = PanelHeader {
                title: Span::styled("Alice", Style::default().fg(Color::Green)),
                subtitle: Span::styled("online", Style::default().fg(Color::DarkGray)),
                indicator: None,
            };
            render_panel_header(frame, frame.area(), header);
        })
        .unwrap();
    let buffer = terminal.backend().buffer();

    assert_eq!(buffer[(1, 0)].fg, Color::Green);
    assert_eq!(buffer[(1, 1)].fg, Color::DarkGray);
}

#[test]
fn header_keeps_its_height_when_the_second_row_is_empty() {
    let (_, content_area) = render(30, "Alice", "");

    assert_eq!(content_area.y, 3);
}

#[test]
fn long_header_rows_are_cut_with_an_ellipsis() {
    let (rows, _) = render(12, "A very long chat title", "a very long status");

    assert_eq!(rows[0], " A very ... ");
    assert_eq!(rows[1], " a very ... ");
}

#[test]
fn the_indicator_sits_at_the_right_end_of_the_first_row() {
    let (rows, _) = render_with_indicator(20, "Alice", "online", Some("[3]"));

    assert_eq!(rows[0], " Alice          [3] ");
    assert_eq!(rows[1].trim_end(), " online");
}

#[test]
fn a_long_title_is_cut_to_leave_the_indicator_whole() {
    let (rows, _) = render_with_indicator(20, "A very long chat title", "", Some("[3]"));

    assert_eq!(rows[0], " A very long... [3] ");
}

#[test]
fn the_indicator_stays_at_the_right_end_when_the_cut_falls_inside_a_wide_character() {
    let (rows, _) = render_with_indicator(20, "日本語日本語日本語日本語", "", Some("[3]"));

    assert!(rows[0].ends_with("[3] "), "got: {:?}", rows[0]);
}

#[test]
fn unread_label_says_none_one_or_many() {
    assert_eq!(unread_label(0, "chat"), "no unread chats");
    assert_eq!(unread_label(1, "chat"), "1 unread chat");
    assert_eq!(unread_label(12, "topic"), "12 unread topics");
}
