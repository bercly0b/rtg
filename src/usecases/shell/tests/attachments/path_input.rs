use std::path::MAIN_SEPARATOR;

use super::*;
use crate::domain::attach_path::{DirContents, DirFile, DirListing, DirReadError};

fn file(path: &str, modified_unix_s: i64) -> DirFile {
    DirFile {
        entry: entry(path, modified_unix_s),
        is_link: false,
        is_hidden: false,
    }
}

fn read_dir(o: &mut TestOrchestrator, dir: &str, files: Vec<DirFile>, subdirs: &[&str]) {
    complete(
        o,
        BackgroundTaskResult::DirRead {
            dir: dir.to_owned(),
            result: Ok(DirContents {
                files,
                subdirs: subdirs.iter().map(|&name| name.to_owned()).collect(),
            }),
        },
    );
}

fn visible_paths(o: &TestOrchestrator) -> Vec<String> {
    let picker = o.state().file_picker().unwrap();
    (0..picker.visible_len())
        .filter_map(|index| picker.visible_entry(index))
        .map(|entry| entry.path.clone())
        .collect()
}

/// The picker lists `/d/listed.png` and the query is `query`.
fn picker_with_query(query: &str) -> TestOrchestrator {
    let mut o = picker_listing(vec![entry("/d/listed.png", 500)]);
    type_text(&mut o, query);
    o
}

#[test]
fn an_absolute_path_shows_its_directory_instead_of_the_listed_files() {
    let mut o = picker_with_query("/tmp/");
    let listing = o.dispatcher.last_file_listing();

    assert_eq!(o.dispatcher.dir_reads(), ["/", "/tmp/"]);
    assert_eq!(visible_paths(&o), [] as [&str; 0]);
    assert_eq!(
        o.state().file_picker().unwrap().dir_listing(),
        Some(&DirListing::Reading)
    );

    read_dir(
        &mut o,
        "/tmp/",
        vec![file("/tmp/old.txt", 100), file("/tmp/new.txt", 200)],
        &[],
    );

    assert_eq!(visible_paths(&o), ["/tmp/new.txt", "/tmp/old.txt"]);
    assert_eq!(selected_path(&o).as_deref(), Some("/tmp/new.txt"));
    assert_eq!(o.dispatcher.last_file_listing(), listing);
}

#[test]
fn the_part_after_the_last_separator_filters_without_reading_again() {
    let mut o = picker_with_query("/tmp/");
    read_dir(
        &mut o,
        "/tmp/",
        vec![file("/tmp/Report.pdf", 200), file("/tmp/notes.txt", 100)],
        &[],
    );

    type_text(&mut o, "rep");

    assert_eq!(visible_paths(&o), ["/tmp/Report.pdf"]);
    assert_eq!(o.dispatcher.dir_reads(), ["/", "/tmp/"]);
}

#[test]
fn a_path_typed_before_its_directory_is_read_filters_once_it_is() {
    let mut o = picker_with_query("/tmp/rep");

    read_dir(
        &mut o,
        "/tmp/",
        vec![file("/tmp/report.pdf", 200), file("/tmp/notes.txt", 100)],
        &[],
    );

    assert_eq!(visible_paths(&o), ["/tmp/report.pdf"]);
}

#[test]
fn a_path_to_a_file_shows_that_file_alone() {
    let mut o = picker_with_query("/tmp/report.pdf");

    read_dir(
        &mut o,
        "/tmp/",
        vec![
            file("/tmp/report.pdf", 100),
            file("/tmp/report.pdf.bak", 200),
        ],
        &[],
    );

    assert_eq!(visible_paths(&o), ["/tmp/report.pdf"]);
}

#[test]
fn a_hidden_file_and_a_link_show_only_when_named() {
    let hidden = DirFile {
        is_hidden: true,
        ..file("/tmp/.zshrc", 300)
    };
    let link = DirFile {
        is_link: true,
        ..file("/tmp/link.txt", 200)
    };
    let mut o = picker_with_query("/tmp/");
    read_dir(
        &mut o,
        "/tmp/",
        vec![hidden, link, file("/tmp/plain.txt", 100)],
        &[],
    );
    assert_eq!(visible_paths(&o), ["/tmp/plain.txt"]);

    type_text(&mut o, "link.txt");
    assert_eq!(visible_paths(&o), ["/tmp/link.txt"]);

    for _ in "link.txt".chars() {
        press(&mut o, "backspace");
    }
    type_text(&mut o, ".zshrc");
    assert_eq!(visible_paths(&o), ["/tmp/.zshrc"]);
}

#[test]
fn hidden_files_join_the_list_when_the_filter_starts_with_a_dot() {
    let hidden = DirFile {
        is_hidden: true,
        ..file("/tmp/.env.local", 300)
    };
    let mut o = picker_with_query("/tmp/");
    read_dir(&mut o, "/tmp/", vec![hidden, file("/tmp/a.env", 100)], &[]);

    type_text(&mut o, "env");
    assert_eq!(visible_paths(&o), ["/tmp/a.env"]);

    for _ in "env".chars() {
        press(&mut o, "backspace");
    }
    type_text(&mut o, ".env");
    assert_eq!(visible_paths(&o), ["/tmp/.env.local", "/tmp/a.env"]);
}

#[test]
fn a_directory_named_without_the_trailing_separator_is_read_too() {
    let sub = format!("/tmp/sub{MAIN_SEPARATOR}");
    let mut o = picker_with_query("/tmp/sub");

    read_dir(
        &mut o,
        "/tmp/",
        vec![file("/tmp/substance.txt", 100)],
        &["sub"],
    );

    assert_eq!(o.dispatcher.dir_reads(), ["/", "/tmp/", sub.as_str()]);
    assert_eq!(visible_paths(&o), [] as [&str; 0]);

    read_dir(&mut o, &sub, vec![file("/tmp/sub/inner.txt", 100)], &[]);
    assert_eq!(visible_paths(&o), ["/tmp/sub/inner.txt"]);

    press(&mut o, std::path::MAIN_SEPARATOR_STR);
    assert_eq!(visible_paths(&o), ["/tmp/sub/inner.txt"]);
    assert_eq!(o.dispatcher.dir_reads().len(), 3);
}

#[test]
fn erasing_the_path_brings_the_listed_files_back_without_listing_again() {
    let mut o = picker_with_query("/");
    let listing = o.dispatcher.last_file_listing();
    read_dir(&mut o, "/", vec![file("/vmlinuz", 100)], &[]);

    press(&mut o, "backspace");

    assert_eq!(visible_paths(&o), ["/d/listed.png"]);
    assert_eq!(o.state().file_picker().unwrap().dir_listing(), None);
    assert_eq!(o.dispatcher.last_file_listing(), listing);
}

#[test]
fn files_listed_while_a_path_is_shown_wait_behind_it() {
    let mut o = picker_with_query("/tmp/");
    read_dir(&mut o, "/tmp/", vec![file("/tmp/a.txt", 100)], &[]);
    let listing_id = o.dispatcher.last_file_listing().unwrap().0;

    list_files(&mut o, listing_id, vec![entry("/d/late.png", 600)]);
    assert_eq!(visible_paths(&o), ["/tmp/a.txt"]);

    for _ in "/tmp/".chars() {
        press(&mut o, "backspace");
    }
    assert_eq!(visible_paths(&o), ["/d/late.png", "/d/listed.png"]);
}

#[test]
fn a_quoted_path_is_read_without_its_quotes() {
    let o = picker_with_query("'/tmp/my dir/' ");

    assert_eq!(o.dispatcher.dir_reads().last().unwrap(), "/tmp/my dir/");
}

#[test]
fn a_relative_path_stays_a_filter() {
    let o = picker_with_query("./listed");

    assert!(o.dispatcher.dir_reads().is_empty());
    assert_eq!(o.state().file_picker().unwrap().dir_listing(), None);
}

#[test]
fn a_directory_read_for_an_earlier_path_is_ignored() {
    let mut o = picker_with_query("/tmp/a/");

    read_dir(&mut o, "/tmp/", vec![file("/tmp/stale.txt", 100)], &[]);

    assert_eq!(visible_paths(&o), [] as [&str; 0]);
    assert_eq!(
        o.state().file_picker().unwrap().dir_listing(),
        Some(&DirListing::Reading)
    );
    assert_eq!(o.dispatcher.dir_reads().last().unwrap(), "/tmp/a/");
}

#[test]
fn a_directory_that_cannot_be_read_says_why() {
    let mut o = picker_with_query("/nope/");

    complete(
        &mut o,
        BackgroundTaskResult::DirRead {
            dir: "/nope/".to_owned(),
            result: Err(DirReadError::NotFound),
        },
    );

    assert_eq!(
        o.state().file_picker().unwrap().dir_listing(),
        Some(&DirListing::Failed(DirReadError::NotFound))
    );
}

#[test]
fn enter_sends_the_file_found_by_its_path() {
    let mut o = picker_with_query("/tmp/report.pdf");
    read_dir(&mut o, "/tmp/", vec![file("/tmp/report.pdf", 100)], &[]);

    press(&mut o, "enter");

    assert!(o.state().file_picker().is_none());
    assert_eq!(sent(&o).2.path, "/tmp/report.pdf");
}

#[test]
fn typing_past_the_name_of_a_directory_goes_back_to_its_parent_without_reading_again() {
    let mut o = picker_with_query("/tmp/sub");
    read_dir(
        &mut o,
        "/tmp/",
        vec![file("/tmp/substance.txt", 100)],
        &["sub"],
    );
    let reads = o.dispatcher.dir_reads().len();

    type_text(&mut o, "s");

    assert_eq!(visible_paths(&o), ["/tmp/substance.txt"]);
    assert_eq!(o.dispatcher.dir_reads().len(), reads);
}

#[test]
fn a_separator_after_a_read_directory_does_not_read_it_again_whichever_it_is() {
    let sub = format!("/tmp/sub{MAIN_SEPARATOR}");
    let mut o = picker_with_query("/tmp/sub");
    read_dir(&mut o, "/tmp/", vec![], &["sub"]);
    read_dir(&mut o, &sub, vec![file("/tmp/sub/inner.txt", 100)], &[]);
    let reads = o.dispatcher.dir_reads().len();

    press(&mut o, "/");

    assert_eq!(visible_paths(&o), ["/tmp/sub/inner.txt"]);
    assert_eq!(o.dispatcher.dir_reads().len(), reads);
}
