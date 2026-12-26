use serde::{Deserialize, Serialize};

use crate::domain::{
    layout::LayoutColumns,
    message_cache::{
        DEFAULT_MAX_CACHED_CHATS, DEFAULT_MAX_MESSAGES_PER_CHAT, DEFAULT_MIN_DISPLAY_MESSAGES,
    },
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct AppConfig {
    pub logging: LogConfig,
    pub telegram: TelegramConfig,
    pub cache: CacheConfig,
    pub voice: VoiceConfig,
    pub attach: AttachConfig,
    pub open: OpenConfig,
    pub download: DownloadConfig,
    pub keys: KeysConfig,
    pub updates: UpdatesConfig,
    pub layout: LayoutConfig,
    pub agent: AgentConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LogConfig {
    pub level: String,
    #[serde(default = "default_max_log_files")]
    pub max_log_files: usize,
}

fn default_max_log_files() -> usize {
    3
}

impl LogConfig {
    pub fn is_verbose(&self) -> bool {
        let normalized = self.level.trim().to_ascii_lowercase();
        normalized == "debug" || normalized == "trace"
    }

    /// Returns the number of log files to retain, clamped to at least 1.
    ///
    /// A configured value of `0` would otherwise wipe every log file on
    /// startup, making post-mortem debugging impossible.
    pub fn effective_max_log_files(&self) -> usize {
        self.max_log_files.max(1)
    }
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: "info".to_owned(),
            max_log_files: default_max_log_files(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TelegramConfig {
    pub api_id: i32,
    pub api_hash: String,
}

// Custom Debug implementation to redact sensitive api_hash field.
impl std::fmt::Debug for TelegramConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelegramConfig")
            .field("api_id", &self.api_id)
            .field("api_hash", &"[REDACTED]")
            .finish()
    }
}

impl TelegramConfig {
    pub fn is_configured(&self) -> bool {
        self.api_id > 0 && !self.api_hash.trim().is_empty() && self.api_hash != "replace-me"
    }

    /// Own credentials when the config sets them, the built-in ones otherwise.
    pub fn or_built_in(self) -> Self {
        if self.is_configured() {
            self
        } else {
            super::built_in::built_in()
        }
    }
}

impl Default for TelegramConfig {
    fn default() -> Self {
        Self {
            api_id: 0,
            api_hash: "replace-me".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CacheConfig {
    #[serde(default = "default_max_cached_chats")]
    pub max_cached_chats: usize,
    #[serde(default = "default_max_messages_per_chat")]
    pub max_messages_per_chat: usize,
    #[serde(default = "default_min_display_messages")]
    pub min_display_messages: usize,
}

fn default_max_cached_chats() -> usize {
    DEFAULT_MAX_CACHED_CHATS
}

fn default_max_messages_per_chat() -> usize {
    DEFAULT_MAX_MESSAGES_PER_CHAT
}

fn default_min_display_messages() -> usize {
    DEFAULT_MIN_DISPLAY_MESSAGES
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_cached_chats: default_max_cached_chats(),
            max_messages_per_chat: default_max_messages_per_chat(),
            min_display_messages: default_min_display_messages(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoiceConfig {
    #[serde(default = "default_voice_record_cmd")]
    pub record_cmd: Option<String>,
}

fn default_voice_record_cmd() -> Option<String> {
    crate::domain::voice_defaults::DEFAULT_RECORD_CMD.map(str::to_owned)
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            record_cmd: default_voice_record_cmd(),
        }
    }
}

/// What the file picker lists: the files under `dirs`, or the files
/// `list_cmd` names, with `dirs` filling its `{dirs}` placeholder.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AttachConfig {
    #[serde(default = "default_attach_dirs")]
    pub dirs: Vec<String>,
    #[serde(default)]
    pub list_cmd: Option<String>,
}

fn default_attach_dirs() -> Vec<String> {
    crate::domain::attach_defaults::DEFAULT_DIRS
        .map(str::to_owned)
        .to_vec()
}

impl Default for AttachConfig {
    fn default() -> Self {
        Self {
            dirs: default_attach_dirs(),
            list_cmd: None,
        }
    }
}

/// Default maximum file size for auto-download (10 MB).
pub const DEFAULT_MAX_AUTO_DOWNLOAD: &str = "10MB";

/// Configuration for automatic file downloading.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DownloadConfig {
    /// Maximum file size for auto-download (e.g. "10MB", "500KB", "1GB").
    /// Files larger than this require manual download via Shift+D.
    #[serde(default = "default_max_auto_download_size")]
    pub max_auto_download_size: String,
}

fn default_max_auto_download_size() -> String {
    DEFAULT_MAX_AUTO_DOWNLOAD.to_owned()
}

impl Default for DownloadConfig {
    fn default() -> Self {
        Self {
            max_auto_download_size: default_max_auto_download_size(),
        }
    }
}

impl DownloadConfig {
    /// Returns the auto-download limit in bytes.
    pub fn max_auto_download_bytes(&self) -> u64 {
        parse_size(&self.max_auto_download_size).unwrap_or(10_000_000)
    }
}

/// Parses a human-readable size string (e.g. "10MB", "500KB") into bytes.
///
/// Supports units: B, KB, MB, GB, TB (base-10, i.e. 1 KB = 1000 bytes).
/// Returns `None` if the string cannot be parsed.
pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num_part, unit) = if let Some(pos) = s.find(|c: char| c.is_ascii_alphabetic()) {
        (&s[..pos], s[pos..].to_ascii_uppercase())
    } else {
        (s, "B".to_owned())
    };

    let num: f64 = num_part.trim().parse().ok()?;
    if num < 0.0 {
        return None;
    }
    let multiplier: u64 = match unit.as_str() {
        "B" => 1,
        "KB" => 1_000,
        "MB" => 1_000_000,
        "GB" => 1_000_000_000,
        "TB" => 1_000_000_000_000,
        _ => return None,
    };

    Some((num * multiplier as f64) as u64)
}

/// Configuration for opening message files (mailcap-style MIME → command mappings).
///
/// Keys are MIME types or wildcard patterns (e.g. `"audio/ogg"`, `"audio/*"`).
/// Values are command templates with a `{file_path}` placeholder.
///
/// When no matching handler is found, the platform default opener is used
/// (`open` on macOS, `xdg-open` on Linux).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct OpenConfig {
    #[serde(flatten)]
    pub handlers: std::collections::HashMap<String, String>,
}

/// Key binding overrides: action_name → key pattern string.
///
/// Action names use snake_case matching `Action::display_name()`.
/// Key patterns support: single keys (`j`), sequences (`dd`),
/// ctrl combos (`Ctrl+C`), and special keys (`Enter`, `Esc`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct KeysConfig {
    #[serde(flatten)]
    pub overrides: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdatesConfig {
    /// Whether the TUI checks GitHub for a newer release once a day.
    pub check: bool,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self { check: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct LayoutConfig {
    pub columns: ColumnsConfig,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ColumnsConfig {
    #[default]
    Auto,
    One,
    Two,
}

impl From<ColumnsConfig> for LayoutColumns {
    fn from(columns: ColumnsConfig) -> Self {
        match columns {
            ColumnsConfig::Auto => Self::Auto,
            ColumnsConfig::One => Self::One,
            ColumnsConfig::Two => Self::Two,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct AgentConfig {
    pub access: AgentAccess,
}

/// How much agent commands may do.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AgentAccess {
    Off,
    #[default]
    Read,
    All,
}

#[cfg(test)]
mod tests;
