use std::path::Path;
use std::sync::mpsc::Sender;

use crate::domain::command_template;
use crate::usecases::external_command::{self, FileListEvent, FileListHandle};

use super::BackgroundTaskResult;

/// Starts listing the files of the file picker; what is found arrives as
/// `FilesListed`, the end as `FileListingFinished`.
pub(super) fn dispatch_list_files(
    tx: &Sender<BackgroundTaskResult>,
    listing_id: u64,
    list_cmd: Option<&str>,
    dirs: &[String],
) -> Option<FileListHandle> {
    let tx = tx.clone();
    external_command::start_file_list(list_cmd, dirs, move |event| {
        let _ = tx.send(match event {
            FileListEvent::Entries(entries) => BackgroundTaskResult::FilesListed {
                listing_id,
                entries,
            },
            FileListEvent::Finished { error } => {
                BackgroundTaskResult::FileListingFinished { listing_id, error }
            }
        });
    })
}

/// Starts reading the directory typed into the file picker; what it holds
/// arrives as `DirRead`.
pub(super) fn dispatch_read_dir(tx: &Sender<BackgroundTaskResult>, dir: String) -> FileListHandle {
    let tx = tx.clone();
    external_command::start_dir_read(dir.clone(), move |result| {
        let _ = tx.send(BackgroundTaskResult::DirRead { dir, result });
    })
}

/// What the file picker has running: the listing of its files and the
/// reading of a typed directory.
#[derive(Default)]
pub(super) struct PickerListings {
    pub(super) files: Option<FileListHandle>,
    pub(super) typed_dir: Option<FileListHandle>,
}

pub(super) fn dispatch_open_file(
    tx: &Sender<BackgroundTaskResult>,
    cmd_template: String,
    file_path: String,
) {
    let tx = tx.clone();

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-open-file".into())
        .spawn(move || {
            let resolved = match command_template::resolve_argv(&cmd_template, &file_path) {
                Ok(argv) => argv,
                Err(error) => {
                    let _ = tx.send(BackgroundTaskResult::OpenFileFailed {
                        stderr: error.to_string(),
                    });
                    return;
                }
            };

            if let Err(stderr) = run_platform_opener(&resolved, &file_path) {
                let _ = tx.send(BackgroundTaskResult::OpenFileFailed { stderr });
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn open file background thread");
    }
}

/// Runs the opener command and waits for it; a failure comes back as what
/// the opener wrote to stderr.
#[cfg(not(windows))]
fn run_platform_opener(argv: &[String], _file_path: &str) -> Result<(), String> {
    let output = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(std::process::Child::wait_with_output)
        .map_err(|error| error.to_string())?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Windows has no opener command to run: `start` belongs to `cmd`, which
/// would expand `%NAME%` in a file name that comes from Telegram. The shell
/// opens the file itself.
#[cfg(windows)]
fn run_platform_opener(_argv: &[String], file_path: &str) -> Result<(), String> {
    open::that_detached(file_path).map_err(|error| error.to_string())
}

pub(super) fn dispatch_save_file(
    tx: &Sender<BackgroundTaskResult>,
    file_id: i32,
    local_path: String,
    file_name: Option<String>,
) {
    let tx = tx.clone();

    if let Err(error) = std::thread::Builder::new()
        .name("rtg-bg-save-file".into())
        .spawn(move || {
            let src = Path::new(&local_path);

            let dest_name = file_name
                .as_deref()
                .unwrap_or_else(|| src.file_name().and_then(|n| n.to_str()).unwrap_or("file"));

            let downloads_dir = match dirs::download_dir() {
                Some(d) => d,
                None => {
                    let _ = tx.send(BackgroundTaskResult::FileSaveFailed {
                        file_id,
                        error: "could not determine downloads directory".to_owned(),
                    });
                    return;
                }
            };

            let mut dest = downloads_dir.join(dest_name);

            // Avoid overwriting existing files by appending a counter.
            if dest.exists() {
                let stem = dest
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("file")
                    .to_owned();
                let ext = dest
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| format!(".{e}"))
                    .unwrap_or_default();
                let mut found = false;
                for i in 1u32..=9999 {
                    let candidate = downloads_dir.join(format!("{stem} ({i}){ext}"));
                    if !candidate.exists() {
                        dest = candidate;
                        found = true;
                        break;
                    }
                }
                if !found {
                    let _ = tx.send(BackgroundTaskResult::FileSaveFailed {
                        file_id,
                        error: "too many duplicate files in downloads directory".to_owned(),
                    });
                    return;
                }
            }

            match std::fs::copy(src, &dest) {
                Ok(_) => {
                    let saved_name = dest
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file")
                        .to_owned();
                    let _ = tx.send(BackgroundTaskResult::FileSaved {
                        file_id,
                        file_name: saved_name,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BackgroundTaskResult::FileSaveFailed {
                        file_id,
                        error: e.to_string(),
                    });
                }
            }
        })
    {
        tracing::error!(error = %error, "failed to spawn save file background thread");
    }
}
