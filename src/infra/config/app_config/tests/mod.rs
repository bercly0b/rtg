use super::*;

#[test]
fn default_log_config_is_info_with_three_files() {
    let config = LogConfig::default();
    assert_eq!(config.level, "info");
    assert_eq!(config.max_log_files, 3);
}

#[test]
fn effective_max_log_files_clamps_zero_to_one() {
    let config = LogConfig {
        max_log_files: 0,
        ..LogConfig::default()
    };
    assert_eq!(config.effective_max_log_files(), 1);
}

#[test]
fn effective_max_log_files_preserves_positive_values() {
    for value in [1, 3, 10] {
        let config = LogConfig {
            max_log_files: value,
            ..LogConfig::default()
        };
        assert_eq!(config.effective_max_log_files(), value);
    }
}

#[test]
fn log_config_is_verbose_for_debug_and_trace() {
    for level in ["debug", "DEBUG", "Debug", "trace", "TRACE"] {
        let config = LogConfig {
            level: level.to_owned(),
            ..LogConfig::default()
        };
        assert!(config.is_verbose(), "level {level} must be verbose");
    }
}

#[test]
fn log_config_is_not_verbose_for_info_warn_error() {
    for level in ["info", "warn", "error", "INFO"] {
        let config = LogConfig {
            level: level.to_owned(),
            ..LogConfig::default()
        };
        assert!(!config.is_verbose(), "level {level} must not be verbose");
    }
}

#[test]
fn default_telegram_config_is_not_configured() {
    let config = TelegramConfig::default();
    assert!(!config.is_configured());
}

#[test]
fn or_built_in_keeps_own_credentials() {
    let own = TelegramConfig {
        api_id: 12345,
        api_hash: "valid-hash".to_owned(),
    };
    assert_eq!(own.clone().or_built_in(), own);
}

#[test]
fn or_built_in_replaces_placeholders_with_usable_credentials() {
    let resolved = TelegramConfig::default().or_built_in();
    assert!(resolved.is_configured());
}

#[test]
fn telegram_config_is_configured_with_valid_values() {
    let config = TelegramConfig {
        api_id: 12345,
        api_hash: "valid-hash".to_owned(),
    };
    assert!(config.is_configured());
}

#[test]
fn telegram_config_not_configured_with_zero_api_id() {
    let config = TelegramConfig {
        api_id: 0,
        api_hash: "valid-hash".to_owned(),
    };
    assert!(!config.is_configured());
}

#[test]
fn telegram_config_not_configured_with_placeholder_hash() {
    let config = TelegramConfig {
        api_id: 123,
        api_hash: "replace-me".to_owned(),
    };
    assert!(!config.is_configured());
}

#[test]
fn telegram_config_not_configured_with_empty_hash() {
    let config = TelegramConfig {
        api_id: 123,
        api_hash: "".to_owned(),
    };
    assert!(!config.is_configured());
}

#[test]
fn telegram_config_not_configured_with_whitespace_hash() {
    let config = TelegramConfig {
        api_id: 123,
        api_hash: "   ".to_owned(),
    };
    assert!(!config.is_configured());
}

#[test]
fn telegram_config_debug_redacts_api_hash() {
    let config = AppConfig {
        telegram: TelegramConfig {
            api_id: 12345,
            api_hash: "secret_hash".to_owned(),
        },
        ..AppConfig::default()
    };

    let debug_output = format!("{config:?}");

    assert!(debug_output.contains("12345"));
    assert!(debug_output.contains("[REDACTED]"));
    assert!(!debug_output.contains("secret_hash"));
}

#[test]
fn default_cache_config_has_expected_values() {
    let config = CacheConfig::default();
    assert_eq!(config.max_cached_chats, DEFAULT_MAX_CACHED_CHATS);
    assert_eq!(config.max_messages_per_chat, DEFAULT_MAX_MESSAGES_PER_CHAT);
    assert_eq!(config.min_display_messages, DEFAULT_MIN_DISPLAY_MESSAGES);
}

#[test]
fn update_check_is_enabled_by_default() {
    assert!(AppConfig::default().updates.check);
}

#[test]
fn default_voice_config_uses_platform_default_cmd() {
    let config = VoiceConfig::default();
    assert_eq!(
        config.record_cmd,
        crate::domain::voice_defaults::DEFAULT_RECORD_CMD
    );
}

#[test]
fn voice_config_record_cmd_contains_file_path_placeholder() {
    let config = VoiceConfig::default();
    assert!(config.record_cmd.contains("{file_path}"));
}

// ── parse_size tests ──

#[test]
fn parse_size_bytes() {
    assert_eq!(parse_size("100B"), Some(100));
    assert_eq!(parse_size("0B"), Some(0));
}

#[test]
fn parse_size_kilobytes() {
    assert_eq!(parse_size("10KB"), Some(10_000));
    assert_eq!(parse_size("500KB"), Some(500_000));
}

#[test]
fn parse_size_megabytes() {
    assert_eq!(parse_size("10MB"), Some(10_000_000));
    assert_eq!(parse_size("1MB"), Some(1_000_000));
}

#[test]
fn parse_size_gigabytes() {
    assert_eq!(parse_size("1GB"), Some(1_000_000_000));
}

#[test]
fn parse_size_case_insensitive() {
    assert_eq!(parse_size("10mb"), Some(10_000_000));
    assert_eq!(parse_size("10Mb"), Some(10_000_000));
}

#[test]
fn parse_size_with_spaces() {
    assert_eq!(parse_size("  10MB  "), Some(10_000_000));
}

#[test]
fn parse_size_bare_number_treated_as_bytes() {
    assert_eq!(parse_size("1024"), Some(1024));
}

#[test]
fn parse_size_invalid_unit_returns_none() {
    assert_eq!(parse_size("10XB"), None);
}

#[test]
fn parse_size_non_numeric_returns_none() {
    assert_eq!(parse_size("abcMB"), None);
}

// ── DownloadConfig tests ──

#[test]
fn default_download_config_is_10mb() {
    let config = DownloadConfig::default();
    assert_eq!(config.max_auto_download_size, "10MB");
    assert_eq!(config.max_auto_download_bytes(), 10_000_000);
}

#[test]
fn download_config_custom_size() {
    let config = DownloadConfig {
        max_auto_download_size: "5MB".to_owned(),
    };
    assert_eq!(config.max_auto_download_bytes(), 5_000_000);
}

#[test]
fn download_config_invalid_falls_back_to_default() {
    let config = DownloadConfig {
        max_auto_download_size: "invalid".to_owned(),
    };
    assert_eq!(config.max_auto_download_bytes(), 10_000_000);
}

#[test]
fn parse_size_negative_returns_none() {
    assert_eq!(parse_size("-10MB"), None);
    assert_eq!(parse_size("-1"), None);
}
