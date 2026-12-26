use super::*;
use crate::domain::attach_path::{DirContents, DirFile};

fn at(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> LocalTime {
    LocalTime::from_local(year, month, day, hour, minute)
}

fn now() -> LocalTime {
    at(2026, 11, 16, 18, 0)
}

fn entry(path: &str, size: u64, modified: LocalTime) -> FileEntry {
    FileEntry {
        path: path.to_owned(),
        size,
        modified_unix_s: modified.unix_seconds(),
    }
}

fn picker(entries: Vec<FileEntry>) -> FilePickerState {
    let mut state = FilePickerState::new(1, Some("/home/me".to_owned()));
    state.add_entries(entries);
    state
}

fn line_text(line: &Line<'_>) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

fn texts(state: &FilePickerState, width: usize, list_height: usize) -> Vec<String> {
    build_lines(state, width, list_height, now())
        .iter()
        .map(line_text)
        .collect()
}

fn is_highlighted(line: &Line<'_>) -> bool {
    line.spans[0].style.bg == Some(Color::White)
}

#[test]
fn row_shows_path_size_and_date_in_columns() {
    let state = picker(vec![
        entry(
            "/home/me/Desktop/shot.png",
            1_200_000,
            at(2026, 11, 16, 14, 32),
        ),
        entry("/home/me/Downloads/report.pdf", 512, at(2026, 11, 12, 9, 5)),
        entry("/srv/old.txt", 3_400, at(2025, 3, 1, 9, 5)),
    ]);

    let lines = texts(&state, 52, 3);

    assert_eq!(lines[0], "> ");
    assert_eq!(lines[1], "");
    assert_eq!(
        lines[2],
        "~/Desktop/shot.png                1.2MB  Today 14:32"
    );
    assert_eq!(
        lines[3],
        "~/Downloads/report.pdf             512B       12 Nov"
    );
    assert_eq!(
        lines[4],
        "/srv/old.txt                      3.4KB   2025-03-01"
    );
    assert_eq!(lines[5], "");
    assert_eq!(lines[6], FOOTER);
}

#[test]
fn long_path_is_cut_from_the_left_to_keep_the_file_name() {
    let state = picker(vec![entry(
        "/home/me/Documents/projects/reports/2026/summary.pdf",
        10,
        at(2026, 11, 16, 14, 32),
    )]);

    let lines = texts(&state, 42, 1);

    assert_eq!(lines[2], "…ts/2026/summary.pdf      10B  Today 14:32");
}

#[test]
fn query_is_shown_after_the_prompt() {
    let mut state = picker(vec![entry("/home/me/a.png", 1, now())]);
    state.insert_char('p');
    state.insert_char('n');

    assert_eq!(texts(&state, 40, 1)[0], "> pn");
}

#[test]
fn selected_row_is_the_only_one_highlighted() {
    let mut state = picker(vec![
        entry("/home/me/new.png", 1, at(2026, 11, 16, 14, 0)),
        entry("/home/me/old.png", 1, at(2026, 11, 15, 14, 0)),
    ]);
    state.select_next();

    let lines = build_lines(&state, 40, 2, now());

    assert!(!is_highlighted(&lines[2]));
    assert!(is_highlighted(&lines[3]));
}

#[test]
fn list_scrolls_to_keep_the_selected_file_in_view() {
    let mut state = picker(
        (0..10)
            .map(|i| entry(&format!("/d/file{i}"), 1, at(2026, 11, 16, 17, 50 - i)))
            .collect(),
    );
    (0..7).for_each(|_| state.select_next());

    let lines = build_lines(&state, 40, 4, now());

    let shown: Vec<String> = lines[2..6].iter().map(line_text).collect();
    assert!(shown[0].starts_with("/d/file5"));
    assert!(shown[3].starts_with("/d/file8"));
    assert!(is_highlighted(&lines[4]));
    assert_eq!(lines.len(), 8);
}

#[test]
fn says_listing_while_the_command_has_named_nothing_yet() {
    let state = FilePickerState::new(1, None);

    assert_eq!(texts(&state, 40, 3)[2], "Listing files...");
}

#[test]
fn says_no_files_found_when_the_command_named_nothing() {
    let mut state = FilePickerState::new(1, None);
    state.finish(None);

    assert_eq!(texts(&state, 40, 3)[2], "No files found");
}

#[test]
fn says_no_files_match_when_the_query_filters_everything_out() {
    let mut state = picker(vec![entry("/home/me/a.png", 1, now())]);
    state.finish(None);
    state.insert_char('z');

    assert_eq!(texts(&state, 40, 3)[2], "No files match");
}

#[test]
fn shows_why_the_file_list_command_failed() {
    let mut state = FilePickerState::new(1, None);
    state.finish(Some("command not found: fd".to_owned()));

    let lines = build_lines(&state, 40, 3, now());

    assert_eq!(line_text(&lines[2]), "command not found: fd");
    assert_eq!(lines[2].spans[0].style.fg, Some(Color::Red));
}

#[test]
fn height_stays_the_same_whatever_the_list_holds() {
    let empty = FilePickerState::new(1, None);
    let full = picker(
        (0..20)
            .map(|i| entry(&format!("/d/file{i}"), 1, at(2026, 11, 16, 17, 30 - i)))
            .collect(),
    );

    assert_eq!(texts(&empty, 40, 5).len(), 5 + CHROME_ROWS);
    assert_eq!(texts(&full, 40, 5).len(), 5 + CHROME_ROWS);
}

fn typed(query: &str) -> FilePickerState {
    let mut state = picker(vec![entry("/home/me/a.png", 1, now())]);
    query.chars().for_each(|ch| state.insert_char(ch));
    state
}

fn dir_file(path: &str) -> DirFile {
    DirFile {
        entry: entry(path, 1, now()),
        is_link: false,
        is_hidden: false,
    }
}

#[test]
fn a_typed_directory_says_it_is_being_read() {
    assert_eq!(texts(&typed("/srv/"), 40, 3)[2], "Listing files...");
}

#[test]
fn a_typed_directory_that_was_not_read_says_why() {
    let mut missing = typed("/srv/");
    missing.set_dir_contents("/srv/", Err(DirReadError::NotFound));
    assert_eq!(texts(&missing, 40, 3)[2], "No such directory");

    let mut locked = typed("/srv/");
    locked.set_dir_contents("/srv/", Err(DirReadError::PermissionDenied));
    assert_eq!(texts(&locked, 40, 3)[2], "Permission denied");
}

#[test]
fn a_typed_directory_without_files_says_so() {
    let mut state = typed("/srv/x");
    state.set_dir_contents("/srv/", Ok(DirContents::default()));

    assert_eq!(texts(&state, 40, 3)[2], "No files found");
}

#[test]
fn a_typed_directory_says_when_the_filter_leaves_no_file() {
    let mut state = typed("/srv/x");
    state.set_dir_contents(
        "/srv/",
        Ok(DirContents {
            files: vec![dir_file("/srv/a.png")],
            subdirs: Vec::new(),
        }),
    );

    assert_eq!(texts(&state, 40, 3)[2], "No files match");
}

#[test]
fn files_of_a_typed_directory_are_shown_with_the_home_directory_shortened() {
    let mut state = typed("~/Music/");
    state.set_dir_contents(
        "/home/me/Music/",
        Ok(DirContents {
            files: vec![dir_file("/home/me/Music/song.mp3")],
            subdirs: Vec::new(),
        }),
    );

    assert!(texts(&state, 40, 3)[2].starts_with("~/Music/song.mp3"));
}
