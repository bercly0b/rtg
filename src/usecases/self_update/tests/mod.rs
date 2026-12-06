use std::{sync::mpsc, time::Duration};

use super::*;

struct FakeInstall {
    latest: Option<&'static str>,
    writable: bool,
    executable: PathBuf,
    installed: Option<&'static str>,
}

impl FakeInstall {
    fn with_latest(latest: Option<&'static str>) -> Self {
        Self {
            latest,
            writable: true,
            executable: PathBuf::from("/Users/me/.cargo/bin/rtg"),
            installed: None,
        }
    }
}

impl ReleaseInstall for FakeInstall {
    fn newer_release(&mut self) -> anyhow::Result<Option<String>> {
        Ok(self.latest.map(str::to_owned))
    }

    fn executable(&self) -> &Path {
        &self.executable
    }

    fn can_write_install_dir(&self) -> bool {
        self.writable
    }

    fn install_latest(&mut self) -> anyhow::Result<String> {
        self.installed = self.latest;
        self.latest
            .map(str::to_owned)
            .ok_or_else(|| anyhow::anyhow!("nothing to install"))
    }
}

fn update(install: &mut FakeInstall) -> Result<SelfUpdated, SelfUpdateError> {
    self_update(install, &mut |_| {})
}

#[test]
fn newer_release_is_installed() {
    let mut install = FakeInstall::with_latest(Some("0.2.0"));

    let updated = update(&mut install).expect("update");

    assert_eq!(
        updated,
        SelfUpdated::To {
            version: "0.2.0".to_owned()
        }
    );
    assert_eq!(install.installed, Some("0.2.0"));
}

#[test]
fn nothing_is_installed_when_rtg_is_the_latest_release() {
    let mut install = FakeInstall::with_latest(None);

    let mut announced = Vec::new();

    let updated = self_update(&mut install, &mut |version| {
        announced.push(version.to_owned());
    })
    .expect("update");

    assert_eq!(updated, SelfUpdated::AlreadyLatest);
    assert_eq!(install.installed, None);
    assert!(announced.is_empty());
}

#[test]
fn version_is_announced_before_its_installer_runs() {
    let mut install = FakeInstall::with_latest(Some("0.2.0"));
    let mut announced = Vec::new();

    self_update(&mut install, &mut |version| {
        announced.push(version.to_owned());
    })
    .expect("update");

    assert_eq!(announced, ["0.2.0"]);
}

#[test]
fn install_dir_that_needs_root_announces_no_install() {
    let mut install = FakeInstall {
        writable: false,
        ..FakeInstall::with_latest(Some("0.2.0"))
    };
    let mut announced = Vec::new();

    self_update(&mut install, &mut |version| {
        announced.push(version.to_owned());
    })
    .expect_err("needs root");

    assert!(announced.is_empty());
}

#[test]
fn up_to_date_install_is_not_sent_to_sudo() {
    let mut install = FakeInstall {
        writable: false,
        ..FakeInstall::with_latest(None)
    };

    assert_eq!(
        update(&mut install).expect("update"),
        SelfUpdated::AlreadyLatest
    );
}

#[test]
fn install_dir_that_needs_root_gets_a_sudo_command_instead_of_the_installer() {
    let mut install = FakeInstall {
        writable: false,
        executable: PathBuf::from("/usr/local/bin/rtg"),
        ..FakeInstall::with_latest(Some("0.2.0"))
    };

    let error = update(&mut install).expect_err("needs root");

    assert_eq!(install.installed, None);
    assert_eq!(
        error.to_string(),
        "rtg cannot write to /usr/local/bin. Update it as root:\n\n    sudo /usr/local/bin/rtg update"
    );
}

#[test]
fn sudo_command_quotes_a_path_with_spaces() {
    let mut install = FakeInstall {
        writable: false,
        executable: PathBuf::from("/opt/my tools/bin/rtg"),
        ..FakeInstall::with_latest(Some("0.2.0"))
    };

    let Err(SelfUpdateError::InstallDirNotWritable { dir, command }) = update(&mut install) else {
        panic!("expected InstallDirNotWritable");
    };

    assert_eq!(dir, PathBuf::from("/opt/my tools/bin"));
    assert_eq!(command, "sudo '/opt/my tools/bin/rtg' update");
}

#[test]
fn other_install_channel_is_pointed_at_its_own_update_command() {
    assert_eq!(
        SelfUpdateError::OtherInstallChannel(InstallChannel::Homebrew).to_string(),
        "rtg update only updates an rtg installed by the release installer. Update this one with:\n\n    brew upgrade rtg"
    );
    assert_eq!(
        SelfUpdateError::OtherInstallChannel(InstallChannel::CratesIo).to_string(),
        "rtg update only updates an rtg installed by the release installer. Update this one with:\n\n    cargo install --locked rtg-tui"
    );
}

#[test]
fn unknown_install_channel_is_pointed_at_the_release_page() {
    assert_eq!(
        SelfUpdateError::OtherInstallChannel(InstallChannel::Unknown).to_string(),
        "rtg update only updates an rtg installed by the release installer. Download the latest release from:\n\n    https://github.com/bercly0b/rtg/releases/latest"
    );
}

fn spawned_result(update: UpdateRtg) -> BackgroundTaskResult {
    let (tx, rx) = mpsc::channel();
    spawn_self_update(update, tx);
    rx.recv_timeout(Duration::from_secs(5))
        .expect("self-update result")
}

#[test]
fn spawned_update_sends_the_installed_version() {
    assert_eq!(
        spawned_result(|_| Ok(SelfUpdated::To {
            version: "0.2.0".to_owned()
        })),
        BackgroundTaskResult::SelfUpdateFinished(Ok(SelfUpdated::To {
            version: "0.2.0".to_owned()
        }))
    );
}

#[test]
fn spawned_update_sends_the_version_it_installs_before_the_result() {
    let (tx, rx) = mpsc::channel();

    spawn_self_update(
        |on_install| {
            on_install("0.2.0");
            Ok(SelfUpdated::To {
                version: "0.2.0".to_owned(),
            })
        },
        tx,
    );

    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5)).expect("install"),
        BackgroundTaskResult::SelfUpdateInstalling {
            version: "0.2.0".to_owned()
        }
    );
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5)).expect("result"),
        BackgroundTaskResult::SelfUpdateFinished(Ok(SelfUpdated::To {
            version: "0.2.0".to_owned()
        }))
    );
}

#[test]
fn spawned_update_words_errors_for_the_status_bar() {
    assert_eq!(
        spawned_result(|_| Err(SelfUpdateError::OtherInstallChannel(
            InstallChannel::Homebrew
        ))),
        BackgroundTaskResult::SelfUpdateFinished(Err("Update with: brew upgrade rtg".to_owned()))
    );
    assert_eq!(
        spawned_result(|_| Err(SelfUpdateError::OtherInstallChannel(
            InstallChannel::CratesIo
        ))),
        BackgroundTaskResult::SelfUpdateFinished(Err(
            "Update with: cargo install --locked rtg-tui".to_owned()
        ))
    );
    assert_eq!(
        spawned_result(|_| Err(SelfUpdateError::OtherInstallChannel(
            InstallChannel::Unknown
        ))),
        BackgroundTaskResult::SelfUpdateFinished(Err(
            "Download the update from https://github.com/bercly0b/rtg/releases/latest".to_owned()
        ))
    );
    assert_eq!(
        spawned_result(|_| Err(SelfUpdateError::InstallDirNotWritable {
            dir: PathBuf::from("/usr/local/bin"),
            command: "sudo /usr/local/bin/rtg update".to_owned(),
        })),
        BackgroundTaskResult::SelfUpdateFinished(Err(
            "Update as root: sudo /usr/local/bin/rtg update".to_owned()
        ))
    );
}

#[test]
fn failed_update_shows_only_the_outer_error_in_the_status_bar() {
    assert_eq!(
        spawned_result(|_| Err(SelfUpdateError::Failed(
            anyhow::anyhow!("exit status 1").context("the release installer failed")
        ))),
        BackgroundTaskResult::SelfUpdateFinished(Err(
            "Update failed: the release installer failed".to_owned()
        ))
    );
}

struct FakeSource(Result<&'static str, &'static str>);

impl LatestReleaseSource for FakeSource {
    fn latest_version(&self) -> anyhow::Result<String> {
        self.0
            .map(str::to_owned)
            .map_err(|error| anyhow::anyhow!(error))
    }
}

#[test]
fn other_install_channel_without_a_newer_release_is_up_to_date() {
    let result =
        check_other_install_channel(&FakeSource(Ok("0.1.14")), "0.1.14", InstallChannel::Unknown);

    assert_eq!(result.expect("check"), SelfUpdated::AlreadyLatest);
}

#[test]
fn other_install_channel_with_a_newer_release_is_pointed_at_its_update_command() {
    let result =
        check_other_install_channel(&FakeSource(Ok("0.2.0")), "0.1.14", InstallChannel::Homebrew);

    assert!(matches!(
        result,
        Err(SelfUpdateError::OtherInstallChannel(
            InstallChannel::Homebrew
        ))
    ));
}

#[test]
fn other_install_channel_that_cannot_reach_the_release_source_fails() {
    let error = check_other_install_channel(
        &FakeSource(Err("offline")),
        "0.1.14",
        InstallChannel::CratesIo,
    )
    .expect_err("no answer");

    assert_eq!(
        status_message(&error),
        "Update failed: failed to look up the latest release"
    );
}
