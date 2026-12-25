//! Lists the files of the file picker: looks through its directories, or
//! runs the file list command and reads the paths it prints. Finds out the
//! size and modification time of each file.

use std::{
    io::{BufRead, BufReader, Read},
    path::{self, Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, UNIX_EPOCH},
};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

use crate::domain::{
    attach_path::{DirContents, DirReadError},
    command_template,
    file_picker_state::FileEntry,
};

use super::{file_walk, handle::SharedChild};

/// How long files pile up before they are reported together: long enough to
/// keep a fast command from flooding the UI with one-file updates, short
/// enough that the list seems to fill at once.
const BATCH_WINDOW: Duration = Duration::from_millis(20);

const NO_DIRS_MESSAGE: &str = "None of the [attach] dirs exist";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileListEvent {
    /// Files found since the previous event.
    Entries(Vec<FileEntry>),
    /// The listing is done. `error` says why there is nothing to show; a
    /// command that failed after naming files ends without one.
    Finished { error: Option<String> },
}

/// A running listing; dropping the handle stops it.
pub struct FileListHandle {
    listing: Listing,
}

enum Listing {
    Command(Arc<SharedChild>),
    Walk(Arc<AtomicBool>),
}

impl Drop for FileListHandle {
    fn drop(&mut self) {
        match &self.listing {
            Listing::Command(child) => child.kill(),
            Listing::Walk(cancelled) => cancelled.store(true, Ordering::Relaxed),
        }
    }
}

/// Lists the files under `dirs` and reports them through `on_event`, always
/// ending with [`FileListEvent::Finished`]. With a `template` the file list
/// command names the files; without one RTG looks through `dirs` itself.
///
/// `~` in `dirs` stands for the home directory, and directories that do not
/// exist are left out. Returns `None` when the listing did not start;
/// `on_event` has got the reason by then.
pub fn start_file_list(
    template: Option<&str>,
    dirs: &[String],
    on_event: impl FnMut(FileListEvent) + Send + 'static,
) -> Option<FileListHandle> {
    // Shared with the reporting thread, so that the reason still gets out
    // when that thread cannot be spawned.
    let on_event = Arc::new(Mutex::new(on_event));
    let fail = |error: String| {
        (on_event.lock().unwrap_or_else(PoisonError::into_inner))(FileListEvent::Finished {
            error: Some(error),
        });
        None
    };

    let dirs = existing_dirs(dirs, dirs::home_dir().as_deref());
    let Some(template) = template else {
        if dirs.is_empty() {
            return fail(NO_DIRS_MESSAGE.to_owned());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let walk_cancelled = Arc::clone(&cancelled);
        let report_event = Arc::clone(&on_event);
        let spawned = thread::Builder::new()
            .name("rtg-file-list".into())
            .spawn(move || {
                report_walk(&dirs, &walk_cancelled, |event| {
                    (report_event.lock().unwrap_or_else(PoisonError::into_inner))(event)
                })
            });
        if let Err(error) = spawned {
            return fail(format!("failed to list files: {error}"));
        }
        return Some(FileListHandle {
            listing: Listing::Walk(cancelled),
        });
    };
    let argv = match command_template::resolve_list_argv(template, &dirs) {
        Ok(argv) => argv,
        Err(error) => return fail(format!("[attach] list_cmd: {error}")),
    };
    if dirs.is_empty() && command_template::list_cmd_uses_dirs(template) {
        return fail(NO_DIRS_MESSAGE.to_owned());
    }

    let mut child = match spawn(&argv) {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return fail(format!("command not found: {}", argv[0]));
        }
        Err(error) => return fail(format!("failed to start {}: {error}", argv[0])),
    };
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let child = Arc::new(SharedChild::new(child));

    let waited_child = Arc::clone(&child);
    let report_event = Arc::clone(&on_event);
    let spawned = thread::Builder::new()
        .name("rtg-file-list".into())
        .spawn(move || {
            report(stdout, stderr, &waited_child, |event| {
                (report_event.lock().unwrap_or_else(PoisonError::into_inner))(event)
            })
        });
    if let Err(error) = spawned {
        child.kill();
        child.wait();
        return fail(format!("failed to list files: {error}"));
    }

    Some(FileListHandle {
        listing: Listing::Command(child),
    })
}

/// Reads what is directly in `dir` and hands it to `on_read`, unless the
/// handle is dropped first.
pub fn start_dir_read(
    dir: String,
    on_read: impl FnOnce(Result<DirContents, DirReadError>) + Send + 'static,
) -> FileListHandle {
    let cancelled = Arc::new(AtomicBool::new(false));
    let read_cancelled = Arc::clone(&cancelled);
    let spawned = thread::Builder::new()
        .name("rtg-dir-read".into())
        .spawn(move || {
            if let Some(result) = file_walk::read_dir(&dir, &read_cancelled) {
                on_read(result);
            }
        });
    if let Err(error) = spawned {
        tracing::error!(error = %error, "failed to spawn directory read thread");
    }
    FileListHandle {
        listing: Listing::Walk(cancelled),
    }
}

fn report_walk(dirs: &[String], cancelled: &AtomicBool, mut on_event: impl FnMut(FileListEvent)) {
    let (entry_tx, entry_rx) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(move || {
            file_walk::walk(dirs, cancelled, |entry| {
                let _ = entry_tx.send(entry);
            })
        });
        report_entries(&entry_rx, &mut on_event);
    });
    on_event(FileListEvent::Finished { error: None });
}

fn spawn(argv: &[String]) -> std::io::Result<Child> {
    let mut command = Command::new(&argv[0]);
    command
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Its own process group, so that killing it takes its children along.
    #[cfg(unix)]
    command.process_group(0);
    command.spawn()
}

fn report(
    stdout: impl Read + Send + 'static,
    stderr: impl Read + Send + 'static,
    child: &SharedChild,
    mut on_event: impl FnMut(FileListEvent),
) {
    let (entry_tx, entry_rx) = mpsc::channel();
    let stdout_reader = thread::spawn(move || {
        // Split on bytes: a path that is not UTF-8 costs its own line only.
        let lines = BufReader::new(stdout).split(b'\n').map_while(Result::ok);
        for path in lines.filter_map(|line| String::from_utf8(line).ok()) {
            if let Some(entry) = file_entry(&path) {
                if entry_tx.send(entry).is_err() {
                    return;
                }
            }
        }
    });
    let stderr_reader = thread::spawn(move || first_line(stderr));

    let listed_any = report_entries(&entry_rx, &mut on_event);

    let _ = stdout_reader.join();
    let success = child.wait();
    let stderr_line = stderr_reader.join().ok().flatten();
    let error = (!success && !listed_any)
        .then(|| stderr_line.unwrap_or_else(|| "The file list command failed".to_owned()));
    on_event(FileListEvent::Finished { error });
}

/// Reports the files arriving through `entry_rx` in batches until its sender
/// is gone; returns whether there were any.
fn report_entries(
    entry_rx: &mpsc::Receiver<FileEntry>,
    on_event: &mut impl FnMut(FileListEvent),
) -> bool {
    let mut listed_any = false;
    while let Ok(first) = entry_rx.recv() {
        thread::sleep(BATCH_WINDOW);
        let mut entries = vec![first];
        entries.extend(entry_rx.try_iter());
        listed_any = true;
        on_event(FileListEvent::Entries(entries));
    }
    listed_any
}

/// The file behind `path`, `None` unless it is the path of an existing
/// regular file.
pub(super) fn file_entry(path: &str) -> Option<FileEntry> {
    // A command may name files relative to the directory RTG runs in.
    let path = std::path::absolute(path).ok()?.to_str()?.to_owned();
    let metadata = std::fs::metadata(&path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let modified_unix_s = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since_epoch| since_epoch.as_secs() as i64);
    Some(FileEntry {
        path,
        size: metadata.len(),
        modified_unix_s,
    })
}

/// The first non-empty line of `output`, which is read to the end so that
/// the command never blocks on a full pipe.
fn first_line(output: impl Read) -> Option<String> {
    let mut first = None;
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        if first.is_none() && !line.trim().is_empty() {
            first = Some(line.trim().to_owned());
        }
    }
    first
}

/// Expands a leading `~` to `home` and keeps the directories that exist.
pub(super) fn existing_dirs(dirs: &[String], home: Option<&Path>) -> Vec<String> {
    dirs.iter()
        .filter_map(|dir| {
            let expanded = match (dir.strip_prefix('~'), home) {
                (Some(""), Some(home)) => home.display().to_string(),
                // Rebuilt from its parts, so that Windows gets its own
                // separator throughout.
                (Some(rest), Some(home)) if rest.starts_with(path::is_separator) => home
                    .join(rest.trim_start_matches(path::is_separator))
                    .components()
                    .collect::<PathBuf>()
                    .display()
                    .to_string(),
                _ => dir.clone(),
            };
            Path::new(&expanded).is_dir().then_some(expanded)
        })
        .collect()
}
