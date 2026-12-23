use std::{env, fs, path::PathBuf};

use crate::infra::error::AppError;

const APP_DIR_NAME: &str = "rtg";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageLayout {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl StorageLayout {
    pub fn resolve() -> Result<Self, AppError> {
        let config_base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(default_config_base)
            .ok_or_else(|| AppError::StoragePathResolution {
                details: "unable to resolve config base directory (XDG_CONFIG_HOME or the home directory)".into(),
            })?;

        let config_dir = config_base.join(APP_DIR_NAME);
        let cache_dir = config_dir.join("cache");

        Ok(Self {
            config_dir,
            cache_dir,
        })
    }

    pub fn ensure_dirs(&self) -> Result<(), AppError> {
        for dir in [&self.config_dir, &self.cache_dir] {
            fs::create_dir_all(dir).map_err(|source| AppError::StorageDirCreate {
                path: dir.clone(),
                source,
            })?;
        }

        Ok(())
    }

    /// Returns the path for the single-instance advisory lock file.
    ///
    /// This prevents multiple RTG processes from running simultaneously,
    /// which would cause conflicts with TDLib's SQLite database.
    pub fn instance_lock_file(&self) -> PathBuf {
        self.config_dir.join("rtg.lock")
    }

    /// Returns the path of the lock an agent command holds next to the
    /// instance lock, which tells its run apart from the TUI's.
    pub fn agent_lock_file(&self) -> PathBuf {
        self.config_dir.join("rtg.agent.lock")
    }

    /// Returns the directory for TDLib's SQLite database.
    pub fn tdlib_database_dir(&self) -> PathBuf {
        self.cache_dir.join("tdlib")
    }

    /// Returns the directory for TDLib's downloaded files.
    pub fn tdlib_files_dir(&self) -> PathBuf {
        self.cache_dir.join("tdlib_files")
    }

    /// Returns the path for TDLib's internal log file.
    ///
    /// TDLib (C++ library) has its own logger that writes to stderr by default.
    /// This file is used to redirect TDLib logs away from the terminal so they
    /// don't corrupt the TUI. TDLib handles rotation via `max_file_size`,
    /// creating a `.old` backup automatically.
    pub fn tdlib_log_file(&self) -> PathBuf {
        self.config_dir.join("tdlib.log")
    }

    /// Returns the file that keeps the last update check.
    pub fn update_check_file(&self) -> PathBuf {
        self.cache_dir.join("update_check.toml")
    }

    /// Checks whether a TDLib session (database) exists on disk.
    ///
    /// Returns `true` if the TDLib database directory exists and contains
    /// at least one file. Used by logout/cleanup tests to verify data removal.
    #[cfg_attr(not(test), allow(dead_code, reason = "used only by tests"))]
    pub fn tdlib_session_exists(&self) -> bool {
        let db_dir = self.tdlib_database_dir();
        db_dir.is_dir()
            && fs::read_dir(&db_dir)
                .map(|mut entries| entries.next().is_some())
                .unwrap_or(false)
    }
}

/// `%APPDATA%` on Windows, `~/.config` elsewhere: macOS keeps `~/.config`
/// too, so `dirs::config_dir` fits only Windows.
fn default_config_base() -> Option<PathBuf> {
    if cfg!(windows) {
        dirs::config_dir()
    } else {
        dirs::home_dir().map(|home| home.join(".config"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_base_is_appdata_on_windows_and_dot_config_elsewhere() {
        let base = default_config_base().expect("config base");

        if cfg!(windows) {
            let appdata = env::var_os("APPDATA").expect("APPDATA");
            assert_eq!(base, PathBuf::from(appdata));
        } else {
            assert_eq!(base, dirs::home_dir().expect("home").join(".config"));
        }
    }

    #[test]
    fn cache_is_under_config_dir() {
        let layout = StorageLayout::resolve().expect("layout should resolve");

        assert!(layout.cache_dir.starts_with(&layout.config_dir));
    }

    #[test]
    fn tdlib_dirs_are_under_cache_dir() {
        let layout = StorageLayout::resolve().expect("layout should resolve");

        assert!(layout.tdlib_database_dir().starts_with(&layout.cache_dir));
        assert!(layout.tdlib_files_dir().starts_with(&layout.cache_dir));
    }

    #[test]
    fn instance_lock_file_is_under_config_dir() {
        let layout = StorageLayout::resolve().expect("layout should resolve");

        assert!(layout.instance_lock_file().starts_with(&layout.config_dir));
        assert!(layout
            .instance_lock_file()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .contains("rtg.lock"));
    }

    #[test]
    fn tdlib_log_file_is_under_config_dir() {
        let layout = StorageLayout::resolve().expect("layout should resolve");

        assert!(layout.tdlib_log_file().starts_with(&layout.config_dir));
        assert_eq!(
            layout
                .tdlib_log_file()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap(),
            "tdlib.log"
        );
    }

    #[test]
    fn update_check_file_is_in_cache_dir() {
        let layout = StorageLayout {
            config_dir: PathBuf::from("/tmp/test"),
            cache_dir: PathBuf::from("/tmp/test/cache"),
        };
        assert_eq!(
            layout.update_check_file(),
            PathBuf::from("/tmp/test/cache/update_check.toml")
        );
    }

    #[test]
    fn tdlib_session_exists_returns_false_for_missing_dir() {
        let layout = StorageLayout {
            config_dir: PathBuf::from("/nonexistent/path"),
            cache_dir: PathBuf::from("/nonexistent/path/cache"),
        };
        assert!(!layout.tdlib_session_exists());
    }

    #[test]
    fn tdlib_session_exists_returns_false_for_empty_dir() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let db_dir = tmp.path().join("cache").join("tdlib");
        fs::create_dir_all(&db_dir).expect("create db dir");

        let layout = StorageLayout {
            config_dir: tmp.path().to_path_buf(),
            cache_dir: tmp.path().join("cache"),
        };
        assert!(!layout.tdlib_session_exists());
    }

    #[test]
    fn tdlib_session_exists_returns_true_when_files_present() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let db_dir = tmp.path().join("cache").join("tdlib");
        fs::create_dir_all(&db_dir).expect("create db dir");
        fs::write(db_dir.join("td.binlog"), b"data").expect("write file");

        let layout = StorageLayout {
            config_dir: tmp.path().to_path_buf(),
            cache_dir: tmp.path().join("cache"),
        };
        assert!(layout.tdlib_session_exists());
    }

    #[test]
    fn ensure_dirs_creates_missing_directories() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let layout = StorageLayout {
            config_dir: tmp.path().join("config"),
            cache_dir: tmp.path().join("config").join("cache"),
        };

        assert!(!layout.config_dir.exists());
        assert!(!layout.cache_dir.exists());

        layout.ensure_dirs().expect("must create dirs");

        assert!(layout.config_dir.is_dir());
        assert!(layout.cache_dir.is_dir());
    }

    #[test]
    fn ensure_dirs_is_idempotent() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let layout = StorageLayout {
            config_dir: tmp.path().join("config"),
            cache_dir: tmp.path().join("config").join("cache"),
        };

        layout.ensure_dirs().expect("first call");
        layout
            .ensure_dirs()
            .expect("second call should also succeed");

        assert!(layout.config_dir.is_dir());
        assert!(layout.cache_dir.is_dir());
    }

    #[test]
    fn tdlib_files_dir_is_under_cache_dir() {
        let layout = StorageLayout::resolve().expect("layout should resolve");
        assert!(layout.tdlib_files_dir().starts_with(&layout.cache_dir));
    }

    #[test]
    fn tdlib_log_file_has_correct_filename() {
        let layout = StorageLayout {
            config_dir: PathBuf::from("/tmp/test"),
            cache_dir: PathBuf::from("/tmp/test/cache"),
        };
        assert_eq!(
            layout.tdlib_log_file(),
            PathBuf::from("/tmp/test/tdlib.log")
        );
    }
}
