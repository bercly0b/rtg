use super::*;

#[test]
fn deserialize_full_config() {
    let toml = r#"
[logging]
level = "debug"
max_log_files = 5

[telegram]
api_id = 123
api_hash = "abc"

[cache]
max_cached_chats = 100
max_messages_per_chat = 500
min_display_messages = 3

[voice]
record_cmd = "custom-recorder {file_path}"
"#;
    let config: FileConfig = toml::from_str(toml).unwrap();
    let logging = config.logging.unwrap();
    assert_eq!(logging.level.unwrap(), "debug");
    assert_eq!(logging.max_log_files.unwrap(), 5);

    let telegram = config.telegram.unwrap();
    assert_eq!(telegram.api_id.unwrap(), 123);
    assert_eq!(telegram.api_hash.unwrap(), "abc");

    let cache = config.cache.unwrap();
    assert_eq!(cache.max_cached_chats.unwrap(), 100);
    assert_eq!(cache.max_messages_per_chat.unwrap(), 500);
    assert_eq!(cache.min_display_messages.unwrap(), 3);

    let voice = config.voice.unwrap();
    assert_eq!(voice.record_cmd.unwrap(), "custom-recorder {file_path}");
}

#[test]
fn deserialize_partial_config_omits_none_fields() {
    let toml = r#"
[logging]
level = "warn"
"#;
    let config: FileConfig = toml::from_str(toml).unwrap();
    let logging = config.logging.unwrap();
    assert_eq!(logging.level.unwrap(), "warn");
    assert!(logging.max_log_files.is_none());
    assert!(config.telegram.is_none());
}

#[test]
fn deserialize_empty_config() {
    let config: FileConfig = toml::from_str("").unwrap();
    assert!(config.logging.is_none());
    assert!(config.telegram.is_none());
}

#[test]
fn merge_into_overrides_only_set_fields() {
    let file = FileConfig {
        logging: Some(FileLogConfig {
            level: Some("trace".to_owned()),
            max_log_files: None,
        }),
        telegram: None,
        cache: Some(FileCacheConfig {
            max_cached_chats: Some(75),
            max_messages_per_chat: None,
            min_display_messages: None,
        }),
        voice: None,
        attach: None,
        open: None,
        download: None,
        keys: None,
        updates: None,
        layout: None,
        agent: None,
    };

    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();

    assert_eq!(config.logging.level, "trace");
    assert_eq!(config.logging.max_log_files, 3); // default preserved
    assert_eq!(config.telegram.api_id, 0); // default preserved
    assert_eq!(config.cache.max_cached_chats, 75);
    assert_eq!(
        config.cache.max_messages_per_chat,
        crate::domain::message_cache::DEFAULT_MAX_MESSAGES_PER_CHAT
    );
    assert_eq!(
        config.cache.min_display_messages,
        crate::domain::message_cache::DEFAULT_MIN_DISPLAY_MESSAGES
    );
}

#[test]
fn merge_into_with_all_fields() {
    let file = FileConfig {
        logging: Some(FileLogConfig {
            level: Some("error".to_owned()),
            max_log_files: Some(10),
        }),
        telegram: Some(FileTelegramConfig {
            api_id: Some(999),
            api_hash: Some("hash".to_owned()),
        }),
        cache: Some(FileCacheConfig {
            max_cached_chats: Some(100),
            max_messages_per_chat: Some(500),
            min_display_messages: Some(10),
        }),
        voice: Some(FileVoiceConfig {
            record_cmd: Some("custom-cmd {file_path}".to_owned()),
        }),
        attach: None,
        open: None,
        download: None,
        keys: None,
        updates: None,
        layout: None,
        agent: None,
    };

    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();

    assert_eq!(config.logging.level, "error");
    assert_eq!(config.logging.max_log_files, 10);
    assert_eq!(config.telegram.api_id, 999);
    assert_eq!(config.telegram.api_hash, "hash");
    assert_eq!(config.cache.max_cached_chats, 100);
    assert_eq!(config.cache.max_messages_per_chat, 500);
    assert_eq!(config.cache.min_display_messages, 10);
    assert_eq!(
        config.voice.record_cmd.as_deref(),
        Some("custom-cmd {file_path}")
    );
}

#[test]
fn voice_config_none_preserves_default() {
    let file = FileConfig {
        logging: None,
        telegram: None,
        cache: None,
        voice: None,
        attach: None,
        open: None,
        download: None,
        keys: None,
        updates: None,
        layout: None,
        agent: None,
    };

    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();

    assert_eq!(
        config.voice.record_cmd.as_deref(),
        crate::domain::voice_defaults::DEFAULT_RECORD_CMD
    );
}

#[test]
fn record_cmd_from_file_fills_a_missing_default() {
    let file = FileConfig {
        voice: Some(FileVoiceConfig {
            record_cmd: Some("custom-cmd {file_path}".to_owned()),
        }),
        ..FileConfig::default()
    };
    let mut config = AppConfig::default();
    config.voice.record_cmd = None;

    file.merge_into(&mut config).unwrap();

    assert_eq!(
        config.voice.record_cmd.as_deref(),
        Some("custom-cmd {file_path}")
    );
}

#[test]
fn merge_rejects_record_cmd_without_file_path_placeholder() {
    let file = FileConfig {
        voice: Some(FileVoiceConfig {
            record_cmd: Some("ffmpeg -f avfoundation -i :0 out.oga".to_owned()),
        }),
        attach: None,
        ..FileConfig::default()
    };

    let mut config = AppConfig::default();
    let error = file.merge_into(&mut config).unwrap_err();

    assert!(matches!(
        error,
        AppError::ConfigValidation {
            code: "VOICE_RECORD_CMD_INVALID",
            ..
        }
    ));
    assert!(error.to_string().contains("{file_path}"), "{error}");
    assert_eq!(
        config.voice.record_cmd.as_deref(),
        crate::domain::voice_defaults::DEFAULT_RECORD_CMD
    );
}

#[test]
fn deserialize_voice_section_only() {
    let toml = r#"
[voice]
record_cmd = "sox -d {file_path}"
"#;
    let config: FileConfig = toml::from_str(toml).unwrap();
    assert!(config.logging.is_none());
    assert!(config.telegram.is_none());
    assert!(config.cache.is_none());

    let voice = config.voice.unwrap();
    assert_eq!(voice.record_cmd.unwrap(), "sox -d {file_path}");
}

#[test]
fn deserialize_open_section() {
    let toml = r#"
[open]
"audio/ogg" = "mpv --speed=1.5 {file_path}"
"audio/*" = "mpv {file_path}"
"#;
    let config: FileConfig = toml::from_str(toml).unwrap();
    let open = config.open.unwrap();
    let handlers = open.handlers.unwrap();
    assert_eq!(handlers.len(), 2);
    assert_eq!(
        handlers.get("audio/ogg").unwrap(),
        "mpv --speed=1.5 {file_path}"
    );
    assert_eq!(handlers.get("audio/*").unwrap(), "mpv {file_path}");
}

#[test]
fn open_config_merges_into_app_config() {
    let toml = r#"
[open]
"audio/ogg" = "mpv {file_path}"
"#;
    let file: FileConfig = toml::from_str(toml).unwrap();
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();

    assert_eq!(
        config.open.handlers.get("audio/ogg").unwrap(),
        "mpv {file_path}"
    );
}

#[test]
fn open_config_none_preserves_empty_default() {
    let file = FileConfig {
        logging: None,
        telegram: None,
        cache: None,
        voice: None,
        attach: None,
        open: None,
        download: None,
        keys: None,
        updates: None,
        layout: None,
        agent: None,
    };
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();
    assert!(config.open.handlers.is_empty());
}

#[test]
fn deserialize_download_section() {
    let toml = r#"
[download]
max_auto_download_size = "5MB"
"#;
    let config: FileConfig = toml::from_str(toml).unwrap();
    let download = config.download.unwrap();
    assert_eq!(download.max_auto_download_size.unwrap(), "5MB");
}

#[test]
fn download_config_merges_into_app_config() {
    let toml = r#"
[download]
max_auto_download_size = "500KB"
"#;
    let file: FileConfig = toml::from_str(toml).unwrap();
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();
    assert_eq!(config.download.max_auto_download_size, "500KB");
}

#[test]
fn download_config_none_preserves_default() {
    let file = FileConfig {
        logging: None,
        telegram: None,
        cache: None,
        voice: None,
        attach: None,
        open: None,
        download: None,
        keys: None,
        updates: None,
        layout: None,
        agent: None,
    };
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();
    assert_eq!(config.download.max_auto_download_size, "10MB");
}

#[test]
fn deserialize_keys_section() {
    let toml = r#"
[keys]
select_next_chat = "n"
delete_message = "xx"
"#;
    let config: FileConfig = toml::from_str(toml).unwrap();
    let keys = config.keys.unwrap();
    let overrides = keys.overrides.unwrap();
    assert_eq!(overrides.len(), 2);
    assert_eq!(overrides.get("select_next_chat").unwrap(), "n");
    assert_eq!(overrides.get("delete_message").unwrap(), "xx");
}

#[test]
fn keys_config_merges_into_app_config() {
    let toml = r#"
[keys]
quit = "Q"
"#;
    let file: FileConfig = toml::from_str(toml).unwrap();
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();
    assert_eq!(config.keys.overrides.get("quit").unwrap(), "Q");
}

#[test]
fn keys_config_none_preserves_empty_default() {
    let file = FileConfig {
        logging: None,
        telegram: None,
        cache: None,
        voice: None,
        attach: None,
        open: None,
        download: None,
        keys: None,
        updates: None,
        layout: None,
        agent: None,
    };
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();
    assert!(config.keys.overrides.is_empty());
}

#[test]
fn updates_check_can_be_turned_off() {
    let toml = r#"
[updates]
check = false
"#;
    let file: FileConfig = toml::from_str(toml).unwrap();
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();
    assert!(!config.updates.check);
}

#[test]
fn updates_section_without_check_keeps_it_enabled() {
    let file: FileConfig = toml::from_str("[updates]\n").unwrap();
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();
    assert!(config.updates.check);
}
#[test]
fn attach_config_defaults_to_the_usual_directories_without_a_list_cmd() {
    let file: FileConfig = toml::from_str("").unwrap();

    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();

    assert_eq!(
        config.attach.dirs,
        ["~/Desktop", "~/Downloads", "~/Documents"]
    );
    assert_eq!(config.attach.list_cmd, None);
}

#[test]
fn attach_config_overrides_dirs_and_list_cmd() {
    let toml = r#"
[attach]
dirs = ["~/Screenshots"]
list_cmd = "fd --type f . {dirs}"
"#;
    let file: FileConfig = toml::from_str(toml).unwrap();

    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();

    assert_eq!(config.attach.dirs, ["~/Screenshots"]);
    assert_eq!(
        config.attach.list_cmd.as_deref(),
        Some("fd --type f . {dirs}")
    );
}

#[test]
fn attach_list_cmd_may_omit_the_dirs_placeholder() {
    let file: FileConfig = toml::from_str("[attach]\nlist_cmd = \"my-files\"\n").unwrap();

    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();

    assert_eq!(config.attach.list_cmd.as_deref(), Some("my-files"));
    assert_eq!(config.attach.dirs.len(), 3);
}

#[test]
fn layout_columns_default_to_auto() {
    let file: FileConfig = toml::from_str("[layout]\n").unwrap();
    let mut config = AppConfig::default();
    file.merge_into(&mut config).unwrap();
    assert_eq!(config.layout.columns, ColumnsConfig::Auto);
}

#[test]
fn layout_columns_can_be_fixed() {
    for (value, columns) in [
        ("auto", ColumnsConfig::Auto),
        ("one", ColumnsConfig::One),
        ("two", ColumnsConfig::Two),
    ] {
        let file: FileConfig =
            toml::from_str(&format!("[layout]\ncolumns = \"{value}\"\n")).unwrap();
        let mut config = AppConfig::default();
        file.merge_into(&mut config).unwrap();
        assert_eq!(config.layout.columns, columns);
    }
}

#[test]
fn unknown_layout_columns_value_is_rejected() {
    let parsed = toml::from_str::<FileConfig>("[layout]\ncolumns = \"three\"\n");
    assert!(parsed.is_err());
}

#[test]
fn agent_access_defaults_to_read_and_takes_each_value_from_the_file() {
    assert_eq!(AppConfig::default().agent.access, AgentAccess::Read);

    for (value, expected) in [
        ("off", AgentAccess::Off),
        ("read", AgentAccess::Read),
        ("all", AgentAccess::All),
    ] {
        let file: FileConfig = toml::from_str(&format!("[agent]\naccess = \"{value}\"\n")).unwrap();
        let mut config = AppConfig::default();
        file.merge_into(&mut config).unwrap();

        assert_eq!(config.agent.access, expected);
    }
}

#[test]
fn agent_access_rejects_an_unknown_value() {
    assert!(toml::from_str::<FileConfig>("[agent]\naccess = \"write\"\n").is_err());
}
