use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    net::TcpListener,
    thread::{self, JoinHandle},
};

use super::*;
use crate::test_support::env_lock;

/// Sets `vars` while `f` runs and restores them afterwards. Callers hold
/// the env lock.
fn with_env<T>(vars: &[(&str, OsString)], f: impl FnOnce() -> T) -> T {
    let saved: Vec<_> = vars
        .iter()
        .map(|(name, _)| (*name, env::var_os(name)))
        .collect();
    for (name, value) in vars {
        // SAFETY: env is guarded by the process-wide test mutex.
        unsafe { env::set_var(name, value) };
    }

    let result = f();

    for (name, value) in saved {
        // SAFETY: restoring env while the guard is held.
        unsafe {
            match value {
                Some(value) => env::set_var(name, value),
                None => env::remove_var(name),
            }
        }
    }
    result
}

fn this_executable_dir() -> PathBuf {
    env::current_exe()
        .and_then(fs::canonicalize)
        .expect("current exe")
        .parent()
        .expect("exe dir")
        .to_path_buf()
}

/// Writes a receipt the way the release installer does, into `dir`.
fn write_receipt(dir: &Path, install_prefix: &Path) {
    let receipt = serde_json::json!({
        "install_prefix": install_prefix,
        "install_layout": "flat",
        "binaries": ["rtg"],
        "cdylibs": [],
        "cstaticlibs": [],
        "source": {
            "release_type": "github",
            "owner": "bercly0b",
            "name": "rtg",
            "app_name": "rtg-tui"
        },
        "version": "0.1.0",
        "provider": { "source": "cargo-dist", "version": "0.34.0" },
        "binary_aliases": {},
        "modify_path": true
    });
    fs::write(dir.join("rtg-tui-receipt.json"), receipt.to_string()).expect("write receipt");
}

/// The installer `serve_release` serves by default: it writes the install
/// directory it was given into `$RTG_TEST_INSTALLER_MARKER`.
const MARKER_INSTALLER: &str =
    "#!/bin/sh\nprintf '%s' \"$RTG_TUI_INSTALL_DIR\" > \"$RTG_TEST_INSTALLER_MARKER\"\n";

/// Serves `requests` requests: the GitHub latest release, tagged `tag`,
/// and its installer script, `installer`.
fn serve_release(
    listener: TcpListener,
    tag: &'static str,
    installer: &'static str,
    requests: usize,
) -> JoinHandle<()> {
    let base = format!("http://{}", listener.local_addr().expect("local addr"));
    thread::spawn(move || {
        for stream in listener.incoming().take(requests) {
            let mut stream = stream.expect("accept");
            let mut request = Vec::new();
            let mut buf = [0_u8; 1024];
            while !request.ends_with(b"\r\n\r\n") {
                let read = stream.read(&mut buf).expect("read request");
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..read]);
            }
            let request = String::from_utf8(request).expect("utf-8 request");

            let body = if request.starts_with("GET /api/v3/repos/bercly0b/rtg/releases/latest ") {
                let release = serde_json::json!({
                    "tag_name": tag,
                    "name": tag,
                    "url": format!("{base}/release"),
                    "prerelease": false,
                    "assets": [{
                        "name": "rtg-tui-installer.sh",
                        "url": format!("{base}/asset"),
                        "browser_download_url": format!("{base}/rtg-tui-installer.sh")
                    }]
                });
                release.to_string()
            } else if request.starts_with("GET /rtg-tui-installer.sh ") {
                installer.to_owned()
            } else {
                panic!("unexpected request: {request}");
            };

            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream
                .write_all(response.as_bytes())
                .expect("write response");
        }
    })
}

#[test]
fn receipt_for_this_executable_means_a_release_install() {
    let _guard = env_lock();
    let config = tempfile::tempdir().expect("temp dir");
    write_receipt(config.path(), &this_executable_dir());

    let detected = with_env(
        &[("AXOUPDATER_CONFIG_PATH", config.path().into())],
        is_release_install,
    );

    assert!(detected);
}

#[test]
fn receipt_for_another_directory_is_not_this_release_install() {
    let _guard = env_lock();
    let config = tempfile::tempdir().expect("temp dir");
    let elsewhere = tempfile::tempdir().expect("temp dir");
    write_receipt(config.path(), elsewhere.path());

    let detected = with_env(
        &[("AXOUPDATER_CONFIG_PATH", config.path().into())],
        is_release_install,
    );

    assert!(!detected);
}

#[test]
fn no_receipt_means_no_release_install() {
    let _guard = env_lock();
    let config = tempfile::tempdir().expect("temp dir");

    let detected = with_env(&[("AXOUPDATER_CONFIG_PATH", config.path().into())], || {
        AxoReleaseInstall::detect().expect("detect").is_some()
    });

    assert!(!detected);
}

#[cfg(unix)]
#[test]
fn newer_release_installer_runs_into_the_receipt_install_dir() {
    let _guard = env_lock();
    let config = tempfile::tempdir().expect("temp dir");
    let install_prefix = this_executable_dir();
    write_receipt(config.path(), &install_prefix);
    let marker = config.path().join("installed-into");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind localhost");
    let api = format!("http://{}/", listener.local_addr().expect("local addr"));
    let server = serve_release(listener, "v99.0.0", MARKER_INSTALLER, 2);

    let (newer, installed) = with_env(
        &[
            ("AXOUPDATER_CONFIG_PATH", config.path().into()),
            ("RTG_TUI_INSTALLER_GHE_BASE_URL", api.into()),
            ("RTG_TEST_INSTALLER_MARKER", marker.clone().into()),
        ],
        || {
            let mut install = AxoReleaseInstall::detect()
                .expect("detect")
                .expect("release install");
            let newer = install.newer_release().expect("update check");
            (newer, install.install_latest().expect("install"))
        },
    );
    server.join().expect("server thread");

    assert_eq!(newer.as_deref(), Some("99.0.0"));
    assert_eq!(installed, "99.0.0");
    assert_eq!(
        fs::read_to_string(&marker).expect("installer ran"),
        install_prefix.to_string_lossy()
    );
}

#[cfg(unix)]
#[test]
fn captured_installer_output_ends_up_in_the_install_error() {
    let _guard = env_lock();
    let config = tempfile::tempdir().expect("temp dir");
    write_receipt(config.path(), &this_executable_dir());
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind localhost");
    let api = format!("http://{}/", listener.local_addr().expect("local addr"));
    let installer = "#!/bin/sh\necho 'rtg-tui: cannot unpack the archive' >&2\nexit 1\n";
    let server = serve_release(listener, "v99.0.0", installer, 2);

    let error = with_env(
        &[
            ("AXOUPDATER_CONFIG_PATH", config.path().into()),
            ("RTG_TUI_INSTALLER_GHE_BASE_URL", api.into()),
        ],
        || {
            AxoReleaseInstall::detect()
                .expect("detect")
                .expect("release install")
                .capture_installer_output()
                .install_latest()
                .expect_err("the installer fails")
        },
    );
    server.join().expect("server thread");

    assert!(
        format!("{error:#}").contains("rtg-tui: cannot unpack the archive"),
        "{error:#}"
    );
}

#[test]
fn running_version_is_not_updated_to_itself() {
    let _guard = env_lock();
    let config = tempfile::tempdir().expect("temp dir");
    write_receipt(config.path(), &this_executable_dir());
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind localhost");
    let api = format!("http://{}/", listener.local_addr().expect("local addr"));
    let tag = concat!("v", env!("CARGO_PKG_VERSION"));
    let server = serve_release(listener, tag, MARKER_INSTALLER, 1);

    let newer = with_env(
        &[
            ("AXOUPDATER_CONFIG_PATH", config.path().into()),
            ("RTG_TUI_INSTALLER_GHE_BASE_URL", api.into()),
        ],
        || {
            AxoReleaseInstall::detect()
                .expect("detect")
                .expect("release install")
                .newer_release()
                .expect("update check")
        },
    );

    server.join().expect("server thread");

    assert_eq!(newer, None);
}

#[cfg(unix)]
#[test]
fn directory_without_write_permission_is_not_writable() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).expect("bin dir");

    assert!(can_write(&bin));

    fs::set_permissions(&bin, fs::Permissions::from_mode(0o555)).expect("chmod");
    let read_only = can_write(&bin);
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).expect("chmod back");

    assert!(!read_only);
    assert_eq!(fs::read_dir(&bin).expect("read dir").count(), 0);
}
