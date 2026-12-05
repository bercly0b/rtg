//! Self-update through `axoupdater`: it reads the install receipt the release
//! installer wrote and re-runs the installer of the latest release into the
//! same directory (ADR 0002).

use std::{
    env,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::Context;
use axoupdater::{AxoUpdater, Version};
use tokio::runtime::Runtime;

use crate::usecases::self_update::ReleaseInstall;

/// cargo-dist names the app, and with it the receipt, after the package.
const APP_NAME: &str = env!("CARGO_PKG_NAME");

/// Whether the running binary is the one the release installer installed:
/// its install receipt exists and points at this executable's directory.
pub fn is_release_install() -> bool {
    release_installer_updater().is_some()
}

fn release_installer_updater() -> Option<AxoUpdater> {
    let mut updater = AxoUpdater::new_for(APP_NAME);
    if let Err(error) = updater.load_receipt() {
        tracing::debug!(error = %error, "self-update: no usable install receipt");
        return None;
    }

    match updater.check_receipt_is_for_this_executable() {
        Ok(true) => Some(updater),
        Ok(false) => None,
        Err(error) => {
            tracing::debug!(error = %error, "self-update: cannot match the receipt to this executable");
            None
        }
    }
}

pub struct AxoReleaseInstall {
    updater: AxoUpdater,
    executable: PathBuf,
    runtime: Runtime,
}

impl AxoReleaseInstall {
    /// `None` when the running binary was not installed by the release
    /// installer.
    pub fn detect() -> anyhow::Result<Option<Self>> {
        let Some(mut updater) = release_installer_updater() else {
            return Ok(None);
        };

        // The receipt keeps the version of the last installer run; the running
        // binary knows its own, which is also what the update check compares.
        updater.set_current_version(Version::parse(env!("CARGO_PKG_VERSION"))?)?;

        Ok(Some(Self {
            updater,
            executable: env::current_exe()?.canonicalize()?,
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?,
        }))
    }

    /// Keeps the installer's output off the terminal, where it would break
    /// the TUI's screen; a failed install carries it in its error instead.
    pub fn capture_installer_output(mut self) -> Self {
        self.updater.disable_installer_output();
        self
    }
}

impl ReleaseInstall for AxoReleaseInstall {
    fn newer_release(&mut self) -> anyhow::Result<Option<String>> {
        // `query_new_version` always asks the release source, while
        // `is_update_needed` reuses the release already fetched: in this
        // order the source is asked once.
        let latest = self
            .runtime
            .block_on(self.updater.query_new_version())
            .context("failed to look up the latest release")?
            .map(ToString::to_string);
        let needed = self
            .runtime
            .block_on(self.updater.is_update_needed())
            .context("failed to look up the latest release")?;

        Ok(latest.filter(|_| needed))
    }

    fn executable(&self) -> &Path {
        &self.executable
    }

    fn can_write_install_dir(&self) -> bool {
        self.executable.parent().is_none_or(can_write)
    }

    fn install_latest(&mut self) -> anyhow::Result<String> {
        let result = self
            .runtime
            .block_on(self.updater.run())
            .context("the release installer failed")?
            .context("the latest release is already installed")?;

        Ok(result.new_version.to_string())
    }
}

/// The installer stages the binary in a temporary directory inside the install
/// directory, so this probes the same way. Only a permission error counts:
/// `sudo` does not help with any other failure, which the installer reports.
fn can_write(dir: &Path) -> bool {
    match tempfile::tempdir_in(dir) {
        Ok(_) => true,
        Err(error) => error.kind() != ErrorKind::PermissionDenied,
    }
}

#[cfg(test)]
mod tests;
