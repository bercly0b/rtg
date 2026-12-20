use std::{
    fs,
    sync::atomic::AtomicBool,
    time::{Duration, UNIX_EPOCH},
};

use crate::domain::file_picker_state::FileEntry;

use super::{
    super::{
        file_list::{existing_dirs, FileListEvent},
        file_walk::walk,
    },
    file_list::{dir_arg, finish, start},
};

fn listed_names(dir: &tempfile::TempDir) -> Vec<String> {
    let (listed, error) = finish(None, &dir_arg(dir));
    assert_eq!(error, None);

    let mut names: Vec<String> = listed
        .iter()
        .map(|entry| {
            let relative = std::path::Path::new(&entry.path)
                .strip_prefix(dir.path())
                .expect("listed files are under the directory");
            relative
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect();
    names.sort();
    names
}

#[test]
fn lists_files_with_their_size_and_modification_time() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shot.png");
    fs::write(&path, b"12345").unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000))
        .unwrap();

    let (listed, error) = finish(None, &dir_arg(&dir));

    assert_eq!(error, None);
    assert_eq!(
        listed,
        [FileEntry {
            path: path.to_str().unwrap().to_owned(),
            size: 5,
            modified_unix_s: 1_700_000_000,
        }]
    );
}

#[test]
fn looks_into_nested_directories() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    fs::write(dir.path().join("top.txt"), b"x").unwrap();
    fs::write(dir.path().join("a/mid.txt"), b"x").unwrap();
    fs::write(dir.path().join("a/b/deep.txt"), b"x").unwrap();

    assert_eq!(listed_names(&dir), ["a/b/deep.txt", "a/mid.txt", "top.txt"]);
}

#[test]
fn hidden_files_and_everything_in_hidden_directories_are_skipped() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".git/objects")).unwrap();
    fs::write(dir.path().join(".git/config"), b"x").unwrap();
    fs::write(dir.path().join(".git/objects/pack"), b"x").unwrap();
    fs::write(dir.path().join(".env"), b"x").unwrap();
    fs::write(dir.path().join("notes.txt"), b"x").unwrap();

    assert_eq!(listed_names(&dir), ["notes.txt"]);
}

#[cfg(windows)]
#[test]
fn files_with_the_hidden_attribute_are_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let hidden = dir.path().join("desktop.ini");
    fs::write(&hidden, b"x").unwrap();
    fs::write(dir.path().join("notes.txt"), b"x").unwrap();
    let status = std::process::Command::new("attrib")
        .arg("+h")
        .arg(&hidden)
        .status()
        .unwrap();
    assert!(status.success());

    assert_eq!(listed_names(&dir), ["notes.txt"]);
}

#[cfg(unix)]
#[test]
fn links_are_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), b"x").unwrap();
    fs::write(dir.path().join("notes.txt"), b"x").unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("linked-dir")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("secret.txt"),
        dir.path().join("linked-file"),
    )
    .unwrap();

    assert_eq!(listed_names(&dir), ["notes.txt"]);
}

#[test]
fn a_directory_without_files_ends_without_an_error() {
    let dir = tempfile::tempdir().unwrap();

    let (listed, error) = finish(None, &dir_arg(&dir));

    assert!(listed.is_empty());
    assert_eq!(error, None);
}

#[test]
fn directories_that_do_not_exist_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.txt"), b"x").unwrap();
    let mut dirs = vec!["/rtg-no-such-dir-for-tests".to_owned()];
    dirs.extend(dir_arg(&dir));

    let (listed, error) = finish(None, &dirs);

    assert_eq!(error, None);
    assert_eq!(listed.len(), 1);
}

#[test]
fn nothing_is_listed_when_none_of_the_dirs_exist() {
    let (listed, error) = finish(None, &["/rtg-no-such-dir-for-tests".to_owned()]);

    assert!(listed.is_empty());
    assert_eq!(error.as_deref(), Some("None of the [attach] dirs exist"));
}

#[test]
fn a_cancelled_walk_stops() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.txt"), b"x").unwrap();
    let mut found = 0;

    walk(&dir_arg(&dir), &AtomicBool::new(true), |_| found += 1);

    assert_eq!(found, 0);
}

#[test]
fn a_dropped_listing_still_reports_its_end() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.txt"), b"x").unwrap();

    let (handle, rx) = start(None, &dir_arg(&dir));
    assert!(handle.is_some());
    drop(handle);

    let last = rx.iter().last();
    assert_eq!(last, Some(FileListEvent::Finished { error: None }));
}

#[test]
fn tilde_and_what_follows_it_are_taken_from_the_home_directory() {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir_all(home.path().join("Pictures/Shots")).unwrap();
    let expanded = |dir: &str| existing_dirs(&[dir.to_owned()], Some(home.path()));
    let in_home = |rest: &str| vec![home.path().join(rest).to_str().unwrap().to_owned()];

    assert_eq!(expanded("~"), [home.path().to_str().unwrap()]);
    assert_eq!(expanded("~/Pictures"), in_home("Pictures"));
    assert_eq!(expanded("~//Pictures"), in_home("Pictures"));
    assert_eq!(
        expanded("~/Pictures/Shots"),
        vec![home
            .path()
            .join("Pictures")
            .join("Shots")
            .to_str()
            .unwrap()
            .to_owned()]
    );
    assert!(expanded("~/Missing").is_empty());
    assert!(expanded("~Pictures").is_empty());
}

#[cfg(windows)]
#[test]
fn tilde_may_be_followed_by_a_backslash() {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir(home.path().join("Pictures")).unwrap();

    assert_eq!(
        existing_dirs(&["~\\Pictures".to_owned()], Some(home.path())),
        [home.path().join("Pictures").to_str().unwrap()]
    );
}
