use std::{
    fs,
    sync::atomic::AtomicBool,
    time::{Duration, UNIX_EPOCH},
};

use crate::domain::{
    attach_path::{DirContents, DirReadError},
    file_picker_state::FileEntry,
};

use super::{
    super::{
        file_list::{existing_dirs, start_dir_read, FileListEvent},
        file_walk::{read_dir, walk},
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

// ── reading a typed directory ──

fn read(dir: &std::path::Path) -> Result<DirContents, DirReadError> {
    let (tx, rx) = std::sync::mpsc::channel();
    let _handle = start_dir_read(dir.to_str().unwrap().to_owned(), move |result| {
        let _ = tx.send(result);
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("the directory must be read")
}

/// The files of `contents` by name, each with `(is_link, is_hidden)`.
fn files_by_name(contents: &DirContents) -> Vec<(String, bool, bool)> {
    let mut files: Vec<_> = contents
        .files
        .iter()
        .map(|file| {
            let name = std::path::Path::new(&file.entry.path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (name, file.is_link, file.is_hidden)
        })
        .collect();
    files.sort();
    files
}

#[test]
fn a_typed_directory_gives_its_own_files_and_the_names_of_its_directories() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("shot.png"), b"12345").unwrap();
    fs::write(dir.path().join(".env"), b"").unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub").join("deep.txt"), b"").unwrap();

    let contents = read(dir.path()).unwrap();

    assert_eq!(
        files_by_name(&contents),
        [
            (".env".to_owned(), false, true),
            ("shot.png".to_owned(), false, false)
        ]
    );
    assert_eq!(contents.subdirs, ["sub"]);
    let shot = contents
        .files
        .iter()
        .find(|file| file.entry.path.ends_with("shot.png"))
        .unwrap();
    assert_eq!(shot.entry.size, 5);
    assert_eq!(
        shot.entry.path,
        dir.path().join("shot.png").to_str().unwrap()
    );
}

#[cfg(unix)]
#[test]
fn a_typed_directory_marks_links_to_files_and_follows_links_to_directories() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("target.txt"), b"").unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    symlink(dir.path().join("target.txt"), dir.path().join("link.txt")).unwrap();
    symlink(dir.path().join("sub"), dir.path().join("sublink")).unwrap();
    symlink(dir.path().join("gone"), dir.path().join("broken")).unwrap();

    let mut contents = read(dir.path()).unwrap();
    contents.subdirs.sort();

    assert_eq!(
        files_by_name(&contents),
        [
            ("link.txt".to_owned(), true, false),
            ("target.txt".to_owned(), false, false)
        ]
    );
    assert_eq!(contents.subdirs, ["sub", "sublink"]);
}

#[test]
fn a_typed_directory_that_does_not_exist_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("file.txt"), b"").unwrap();

    assert_eq!(read(&dir.path().join("nope")), Err(DirReadError::NotFound));
    assert_eq!(
        read(&dir.path().join("file.txt")),
        Err(DirReadError::NotFound)
    );
}

#[cfg(unix)]
#[test]
fn a_typed_directory_that_may_not_be_read_is_denied() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads any directory.
    if fs::read_dir(&locked).is_ok() {
        return;
    }

    assert_eq!(read(&locked), Err(DirReadError::PermissionDenied));
}

#[test]
fn a_cancelled_read_of_a_typed_directory_gives_nothing() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("file.txt"), b"").unwrap();
    let cancelled = AtomicBool::new(true);

    assert_eq!(read_dir(dir.path().to_str().unwrap(), &cancelled), None);
}
