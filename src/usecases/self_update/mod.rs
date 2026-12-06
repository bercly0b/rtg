//! Self-update: `rtg update` re-runs the release installer of the latest
//! release over the install it made.

use std::{
    path::{Path, PathBuf},
    sync::mpsc::Sender,
};

use anyhow::Context;

use crate::{
    domain::update_check::{is_newer_version, InstallChannel},
    usecases::{background::BackgroundTaskResult, update_check::LatestReleaseSource},
};

/// An install made by the release installer, for the running binary.
pub trait ReleaseInstall {
    /// The version of the latest release when it is newer than the running
    /// RTG; asks the release source.
    fn newer_release(&mut self) -> anyhow::Result<Option<String>>;
    /// The running binary; the installer replaces it in its directory.
    fn executable(&self) -> &Path;
    fn can_write_install_dir(&self) -> bool;
    /// Runs the installer of the latest release and returns its version.
    fn install_latest(&mut self) -> anyhow::Result<String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfUpdated {
    AlreadyLatest,
    To { version: String },
}

#[derive(Debug, thiserror::Error)]
pub enum SelfUpdateError {
    #[error(
        "rtg update only updates an rtg installed by the release installer. {}",
        how_to_update(.0)
    )]
    OtherInstallChannel(InstallChannel),
    #[error("rtg cannot write to {}. Update it as root:\n\n    {command}", .dir.display())]
    InstallDirNotWritable { dir: PathBuf, command: String },
    #[error(transparent)]
    Failed(#[from] anyhow::Error),
}

fn how_to_update(channel: &InstallChannel) -> String {
    match channel {
        InstallChannel::Unknown => format!(
            "Download the latest release from:\n\n    {}",
            channel.update_hint()
        ),
        _ => format!("Update this one with:\n\n    {}", channel.update_hint()),
    }
}

/// Installs the latest release when it is newer than the running RTG.
///
/// The install directory is checked before the installer runs, so a directory
/// that needs root ends with a ready `sudo` command instead of the
/// installer's permission error. `on_install` gets the version right before
/// its installer runs.
pub fn self_update(
    install: &mut dyn ReleaseInstall,
    on_install: &mut dyn FnMut(&str),
) -> Result<SelfUpdated, SelfUpdateError> {
    let Some(newer) = install.newer_release()? else {
        return Ok(SelfUpdated::AlreadyLatest);
    };

    if !install.can_write_install_dir() {
        let exe = install.executable();
        return Err(SelfUpdateError::InstallDirNotWritable {
            dir: exe.parent().unwrap_or(exe).to_path_buf(),
            command: format!("sudo {} update", shell_words::quote(&exe.to_string_lossy())),
        });
    }

    on_install(&newer);
    let version = install.install_latest()?;
    Ok(SelfUpdated::To { version })
}

/// What `U` ends with on an install the release installer did not make: RTG
/// cannot update it, so it points at the channel's own update command, but
/// only when there is a newer release to update to.
pub fn check_other_install_channel(
    source: &dyn LatestReleaseSource,
    current_version: &str,
    channel: InstallChannel,
) -> Result<SelfUpdated, SelfUpdateError> {
    let latest = source
        .latest_version()
        .context("failed to look up the latest release")?;

    if is_newer_version(&latest, current_version) {
        Err(SelfUpdateError::OtherInstallChannel(channel))
    } else {
        Ok(SelfUpdated::AlreadyLatest)
    }
}

/// What `rtg update` does, from finding the install to running the installer;
/// the argument is `self_update`'s `on_install`.
pub type UpdateRtg = fn(&mut dyn FnMut(&str)) -> Result<SelfUpdated, SelfUpdateError>;

/// Runs `update` on its own thread, so the TUI stays usable while the
/// installer downloads, and sends the shell the version it installs and how
/// it ended, with an error worded for the status bar.
pub fn spawn_self_update(update: UpdateRtg, results: Sender<BackgroundTaskResult>) {
    if let Err(error) = std::thread::Builder::new()
        .name("rtg-self-update".into())
        .spawn(move || {
            let mut on_install = |version: &str| {
                let _ = results.send(BackgroundTaskResult::SelfUpdateInstalling {
                    version: version.to_owned(),
                });
            };
            let result = update(&mut on_install).map_err(|error| {
                tracing::warn!(error = ?error, "self-update: the latest release is not installed");
                status_message(&error)
            });
            let _ = results.send(BackgroundTaskResult::SelfUpdateFinished(result));
        })
    {
        tracing::warn!(error = %error, "self-update: failed to spawn thread");
    }
}

/// The CLI wording puts a command on a line of its own; the status bar has a
/// single line.
fn status_message(error: &SelfUpdateError) -> String {
    match error {
        SelfUpdateError::OtherInstallChannel(InstallChannel::Unknown) => format!(
            "Download the update from {}",
            InstallChannel::Unknown.update_hint()
        ),
        SelfUpdateError::OtherInstallChannel(channel) => {
            format!("Update with: {}", channel.update_hint())
        }
        SelfUpdateError::InstallDirNotWritable { command, .. } => {
            format!("Update as root: {command}")
        }
        SelfUpdateError::Failed(error) => format!("Update failed: {error}"),
    }
}

#[cfg(test)]
mod tests;
