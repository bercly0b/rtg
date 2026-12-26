use serde::Deserialize;

use crate::{
    domain::command_template::FILE_PATH_PLACEHOLDER,
    infra::{
        config::{
            AgentAccess, AgentConfig, AppConfig, AttachConfig, CacheConfig, ColumnsConfig,
            DownloadConfig, KeysConfig, LayoutConfig, LogConfig, OpenConfig, TelegramConfig,
            UpdatesConfig, VoiceConfig,
        },
        error::AppError,
    },
};

#[derive(Debug, Deserialize, Default)]
pub struct FileConfig {
    pub logging: Option<FileLogConfig>,
    pub telegram: Option<FileTelegramConfig>,
    pub cache: Option<FileCacheConfig>,
    pub voice: Option<FileVoiceConfig>,
    pub attach: Option<FileAttachConfig>,
    pub open: Option<FileOpenConfig>,
    pub download: Option<FileDownloadConfig>,
    pub keys: Option<FileKeysConfig>,
    pub updates: Option<FileUpdatesConfig>,
    pub layout: Option<FileLayoutConfig>,
    pub agent: Option<FileAgentConfig>,
}

impl FileConfig {
    pub fn merge_into(self, config: &mut AppConfig) -> Result<(), AppError> {
        if let Some(logging) = self.logging {
            logging.merge_into(&mut config.logging);
        }

        if let Some(telegram) = self.telegram {
            telegram.merge_into(&mut config.telegram);
        }

        if let Some(cache) = self.cache {
            cache.merge_into(&mut config.cache);
        }

        if let Some(voice) = self.voice {
            voice.merge_into(&mut config.voice)?;
        }

        if let Some(attach) = self.attach {
            attach.merge_into(&mut config.attach);
        }

        if let Some(open) = self.open {
            open.merge_into(&mut config.open);
        }

        if let Some(download) = self.download {
            download.merge_into(&mut config.download);
        }

        if let Some(keys) = self.keys {
            keys.merge_into(&mut config.keys);
        }

        if let Some(updates) = self.updates {
            updates.merge_into(&mut config.updates);
        }

        if let Some(layout) = self.layout {
            layout.merge_into(&mut config.layout);
        }

        if let Some(agent) = self.agent {
            agent.merge_into(&mut config.agent);
        }

        Ok(())
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileLogConfig {
    pub level: Option<String>,
    pub max_log_files: Option<usize>,
}

impl FileLogConfig {
    fn merge_into(self, config: &mut LogConfig) {
        if let Some(level) = self.level {
            config.level = level;
        }
        if let Some(max_log_files) = self.max_log_files {
            config.max_log_files = max_log_files;
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileTelegramConfig {
    pub api_id: Option<i32>,
    pub api_hash: Option<String>,
}

impl FileTelegramConfig {
    fn merge_into(self, config: &mut TelegramConfig) {
        if let Some(api_id) = self.api_id {
            config.api_id = api_id;
        }

        if let Some(api_hash) = self.api_hash {
            config.api_hash = api_hash;
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileCacheConfig {
    pub max_cached_chats: Option<usize>,
    pub max_messages_per_chat: Option<usize>,
    pub min_display_messages: Option<usize>,
}

impl FileCacheConfig {
    fn merge_into(self, config: &mut CacheConfig) {
        if let Some(max_cached_chats) = self.max_cached_chats {
            config.max_cached_chats = max_cached_chats;
        }
        if let Some(max_messages_per_chat) = self.max_messages_per_chat {
            config.max_messages_per_chat = max_messages_per_chat;
        }
        if let Some(min_display_messages) = self.min_display_messages {
            config.min_display_messages = min_display_messages;
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileVoiceConfig {
    pub record_cmd: Option<String>,
}

impl FileVoiceConfig {
    /// A `record_cmd` without `{file_path}` is rejected: RTG would never find
    /// the recording. It is an error, not a warning, because logging is not
    /// initialized yet while the config is loaded.
    fn merge_into(self, config: &mut VoiceConfig) -> Result<(), AppError> {
        if let Some(record_cmd) = self.record_cmd {
            if !record_cmd.contains(FILE_PATH_PLACEHOLDER) {
                return Err(AppError::ConfigValidation {
                    code: "VOICE_RECORD_CMD_INVALID",
                    details: format!(
                        "[voice] record_cmd must contain the {FILE_PATH_PLACEHOLDER} placeholder, got {record_cmd:?}"
                    ),
                });
            }
            config.record_cmd = Some(record_cmd);
        }

        Ok(())
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileAttachConfig {
    pub dirs: Option<Vec<String>>,
    pub list_cmd: Option<String>,
}

impl FileAttachConfig {
    fn merge_into(self, config: &mut AttachConfig) {
        if let Some(dirs) = self.dirs {
            config.dirs = dirs;
        }
        if self.list_cmd.is_some() {
            config.list_cmd = self.list_cmd;
        }
    }
}

/// Partial open config from TOML. Merges MIME → command mappings into `OpenConfig`.
#[derive(Debug, Deserialize, Default)]
pub struct FileOpenConfig {
    #[serde(flatten)]
    pub handlers: Option<std::collections::HashMap<String, String>>,
}

impl FileOpenConfig {
    fn merge_into(self, config: &mut OpenConfig) {
        if let Some(handlers) = self.handlers {
            config.handlers.extend(handlers);
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileDownloadConfig {
    pub max_auto_download_size: Option<String>,
}

impl FileDownloadConfig {
    fn merge_into(self, config: &mut DownloadConfig) {
        if let Some(max_size) = self.max_auto_download_size {
            config.max_auto_download_size = max_size;
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileKeysConfig {
    #[serde(flatten)]
    pub overrides: Option<std::collections::HashMap<String, String>>,
}

impl FileKeysConfig {
    fn merge_into(self, config: &mut KeysConfig) {
        if let Some(overrides) = self.overrides {
            config.overrides.extend(overrides);
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileUpdatesConfig {
    pub check: Option<bool>,
}

impl FileUpdatesConfig {
    fn merge_into(self, config: &mut UpdatesConfig) {
        if let Some(check) = self.check {
            config.check = check;
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileLayoutConfig {
    pub columns: Option<ColumnsConfig>,
}

impl FileLayoutConfig {
    fn merge_into(self, config: &mut LayoutConfig) {
        if let Some(columns) = self.columns {
            config.columns = columns;
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct FileAgentConfig {
    pub access: Option<AgentAccess>,
}

impl FileAgentConfig {
    fn merge_into(self, config: &mut AgentConfig) {
        if let Some(access) = self.access {
            config.access = access;
        }
    }
}

#[cfg(test)]
mod tests;
