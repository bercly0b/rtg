//! `rtg.lock` shared between the TUI and agent commands.
//!
//! Whoever starts TDLib holds `rtg.lock`. An agent command also holds
//! `rtg.agent.lock` for its whole run, which is how the two kinds of holder
//! are told apart: `rtg.lock` taken while `rtg.agent.lock` is free belongs to
//! the TUI. The holder is not written into `rtg.lock` itself because a locked
//! file cannot be read by another process on Windows.

use std::{
    fs::{File, OpenOptions, TryLockError},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use crate::{
    infra::{error::AppError, storage_layout::StorageLayout},
    usecases::startup::{acquire_instance_lock, InstanceLockGuard},
};

const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Held by an agent command from before TDLib starts until after it closes.
#[derive(Debug)]
pub struct AgentCommandLock {
    _instance: InstanceLockGuard,
    _agent: File,
}

#[derive(Debug)]
pub enum AgentLockError {
    /// The TUI holds `rtg.lock`.
    TuiRunning,
    /// Another agent command held its lock for the whole wait.
    Busy,
    Io(AppError),
}

/// Takes the lock for an agent command: waits up to `wait` for another agent
/// command, and fails at once when the TUI is running.
pub fn acquire_agent_command_lock(
    layout: &StorageLayout,
    wait: Duration,
) -> Result<AgentCommandLock, AgentLockError> {
    let agent = open_lock_file(layout.agent_lock_file()).map_err(AgentLockError::Io)?;
    let deadline = Instant::now() + wait;
    while !try_lock(&agent, layout.agent_lock_file()).map_err(AgentLockError::Io)? {
        if Instant::now() >= deadline {
            return Err(AgentLockError::Busy);
        }
        thread::sleep(POLL_INTERVAL);
    }

    match acquire_instance_lock(layout.instance_lock_file()) {
        Ok(instance) => Ok(AgentCommandLock {
            _instance: instance,
            _agent: agent,
        }),
        Err(AppError::InstanceBusy { .. }) => Err(AgentLockError::TuiRunning),
        Err(error) => Err(AgentLockError::Io(error)),
    }
}

/// Takes `rtg.lock` for the TUI or `rtg logout`: waits up to `wait` while an
/// agent command holds it, and fails at once when another TUI does.
pub fn acquire_instance_lock_after_agent_commands(
    layout: &StorageLayout,
    wait: Duration,
) -> Result<InstanceLockGuard, AppError> {
    let deadline = Instant::now() + wait;
    loop {
        match acquire_instance_lock(layout.instance_lock_file()) {
            Err(AppError::InstanceBusy { .. }) => {}
            result => return result,
        }

        if !agent_command_is_running(layout)? {
            // Either the TUI holds the lock, or an agent command released it
            // between the two checks.
            return acquire_instance_lock(layout.instance_lock_file());
        }
        if Instant::now() >= deadline {
            return Err(AppError::AgentCommandRunning);
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn agent_command_is_running(layout: &StorageLayout) -> Result<bool, AppError> {
    let path = layout.agent_lock_file();
    let probe = open_lock_file(path.clone())?;
    Ok(!try_lock(&probe, path)?)
}

fn open_lock_file(path: PathBuf) -> Result<File, AppError> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|source| AppError::InstanceLockCreate { path, source })
}

fn try_lock(file: &File, path: PathBuf) -> Result<bool, AppError> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(source)) => Err(AppError::InstanceLockCreate { path, source }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT_WAIT: Duration = Duration::from_millis(150);
    const LONG_WAIT: Duration = Duration::from_secs(10);

    fn layout() -> (StorageLayout, tempfile::TempDir) {
        let temp = tempfile::tempdir().expect("temp dir should be creatable");
        let layout = StorageLayout {
            config_dir: temp.path().to_path_buf(),
            cache_dir: temp.path().join("cache"),
        };
        (layout, temp)
    }

    fn hold_as_tui(layout: &StorageLayout) -> InstanceLockGuard {
        acquire_instance_lock_after_agent_commands(layout, SHORT_WAIT).expect("free lock")
    }

    #[test]
    fn agent_command_fails_at_once_while_the_tui_holds_the_lock() {
        let (layout, _temp) = layout();
        let _tui = hold_as_tui(&layout);

        let started = Instant::now();
        let result = acquire_agent_command_lock(&layout, LONG_WAIT);

        assert!(matches!(result, Err(AgentLockError::TuiRunning)));
        assert!(started.elapsed() < LONG_WAIT / 2);
    }

    #[test]
    fn agent_command_reports_busy_after_waiting_for_another_agent_command() {
        let (layout, _temp) = layout();
        let _first = acquire_agent_command_lock(&layout, SHORT_WAIT).expect("free lock");

        let started = Instant::now();
        let result = acquire_agent_command_lock(&layout, SHORT_WAIT);

        assert!(matches!(result, Err(AgentLockError::Busy)));
        assert!(started.elapsed() >= SHORT_WAIT);
    }

    #[test]
    fn agent_command_takes_the_lock_once_another_agent_command_finishes() {
        let (layout, _temp) = layout();
        let first = acquire_agent_command_lock(&layout, SHORT_WAIT).expect("free lock");
        let releaser = thread::spawn(move || {
            thread::sleep(SHORT_WAIT);
            drop(first);
        });

        let result = acquire_agent_command_lock(&layout, LONG_WAIT);

        releaser.join().expect("releaser thread");
        assert!(result.is_ok());
    }

    #[test]
    fn tui_reports_a_running_agent_command_after_waiting_for_it() {
        let (layout, _temp) = layout();
        let _command = acquire_agent_command_lock(&layout, SHORT_WAIT).expect("free lock");

        let started = Instant::now();
        let result = acquire_instance_lock_after_agent_commands(&layout, SHORT_WAIT);

        assert!(matches!(result, Err(AppError::AgentCommandRunning)));
        assert!(started.elapsed() >= SHORT_WAIT);
    }

    #[test]
    fn tui_starts_once_the_agent_command_finishes() {
        let (layout, _temp) = layout();
        let command = acquire_agent_command_lock(&layout, SHORT_WAIT).expect("free lock");
        let releaser = thread::spawn(move || {
            thread::sleep(SHORT_WAIT);
            drop(command);
        });

        let result = acquire_instance_lock_after_agent_commands(&layout, LONG_WAIT);

        releaser.join().expect("releaser thread");
        assert!(result.is_ok());
    }

    #[test]
    fn tui_fails_at_once_while_another_tui_holds_the_lock() {
        let (layout, _temp) = layout();
        let _tui = hold_as_tui(&layout);

        let started = Instant::now();
        let result = acquire_instance_lock_after_agent_commands(&layout, LONG_WAIT);

        assert!(matches!(result, Err(AppError::InstanceBusy { .. })));
        assert!(started.elapsed() < LONG_WAIT / 2);
    }
}
