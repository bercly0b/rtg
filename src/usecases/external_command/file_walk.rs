//! Looks through the directories of the file picker when no file list
//! command is set.

use std::{
    fs::{self, DirEntry},
    io::ErrorKind,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use crate::domain::{
    attach_path::{DirContents, DirFile, DirReadError},
    file_picker_state::FileEntry,
};

use super::file_list::file_entry;

/// Hands every file under `dirs` to `on_file` until `cancelled` is set.
///
/// Hidden files and directories are skipped, links are not followed, and a
/// directory that cannot be read is passed over.
pub(super) fn walk(dirs: &[String], cancelled: &AtomicBool, mut on_file: impl FnMut(FileEntry)) {
    let mut pending: Vec<PathBuf> = dirs.iter().map(PathBuf::from).collect();
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if cancelled.load(Ordering::Relaxed) {
                return;
            }
            if is_hidden(&entry) {
                continue;
            }
            // The type of the entry itself: a link is neither a directory
            // nor a file here.
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                pending.push(entry.path());
            } else if file_type.is_file() {
                if let Some(file) = entry.path().to_str().and_then(file_entry) {
                    on_file(file);
                }
            }
        }
    }
}

/// What is directly in `dir`, for a path typed into the file picker: hidden
/// files and links to files are told apart rather than left out. `None`
/// when `cancelled` was set on the way.
pub(super) fn read_dir(
    dir: &str,
    cancelled: &AtomicBool,
) -> Option<Result<DirContents, DirReadError>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            return Some(Err(DirReadError::PermissionDenied));
        }
        Err(_) => return Some(Err(DirReadError::NotFound)),
    };
    let mut contents = DirContents::default();
    for entry in entries.flatten() {
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let path = entry.path();
        if let Some(file) = path.to_str().and_then(file_entry) {
            contents.files.push(DirFile {
                entry: file,
                is_link: !entry.file_type().is_ok_and(|file_type| file_type.is_file()),
                is_hidden: is_hidden(&entry),
            });
        } else if path.is_dir() {
            contents
                .subdirs
                .extend(entry.file_name().to_str().map(str::to_owned));
        }
    }
    Some(Ok(contents))
}

fn is_hidden(entry: &DirEntry) -> bool {
    entry.file_name().to_string_lossy().starts_with('.') || has_hidden_attribute(entry)
}

#[cfg(windows)]
fn has_hidden_attribute(entry: &DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;

    entry.metadata().is_ok_and(|metadata| {
        metadata.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
    })
}

#[cfg(not(windows))]
fn has_hidden_attribute(_entry: &DirEntry) -> bool {
    false
}
