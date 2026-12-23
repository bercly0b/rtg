use serde::Serialize;

use crate::usecases::send_message::MAX_MESSAGE_LENGTH;

use super::ChatAddress;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(strum::EnumIter))]
#[serde(rename_all = "snake_case")]
pub enum AgentErrorCode {
    Internal,
    Usage,
    NotLoggedIn,
    ChatNotFound,
    MessageNotFound,
    FolderNotFound,
    AgentAccessOff,
    WriteNotAllowed,
    MessageTooLong,
    RateLimited,
    TuiRunning,
    Busy,
    Network,
    SyncTimeout,
}

impl AgentErrorCode {
    /// The exit code is a coarse group for scripts; an agent tells the cases
    /// apart by the code itself.
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Internal => 1,
            Self::Usage | Self::MessageTooLong => 2,
            Self::NotLoggedIn => 3,
            Self::ChatNotFound | Self::MessageNotFound | Self::FolderNotFound => 4,
            Self::AgentAccessOff | Self::WriteNotAllowed => 5,
            Self::TuiRunning => 6,
            Self::Busy => 7,
            Self::Network | Self::SyncTimeout => 8,
            Self::RateLimited => 9,
        }
    }
}

/// Why an agent command failed, in the form an agent reads from stderr.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentError {
    pub code: AgentErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// How long Telegram's flood limit lasts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_seconds: Option<u64>,
}

#[derive(Serialize)]
struct ErrorEnvelope<'a> {
    error: &'a AgentError,
}

impl AgentError {
    fn new(code: AgentErrorCode, message: &str, hint: &str) -> Self {
        Self {
            code,
            message: message.to_owned(),
            hint: Some(hint.to_owned()),
            retry_after_seconds: None,
        }
    }

    pub fn internal(message: impl std::fmt::Display) -> Self {
        Self {
            code: AgentErrorCode::Internal,
            message: message.to_string(),
            hint: None,
            retry_after_seconds: None,
        }
    }

    pub fn usage(message: &str) -> Self {
        Self::new(
            AgentErrorCode::Usage,
            message,
            "Run `rtg agent --help` for the commands and their arguments.",
        )
    }

    pub fn not_logged_in() -> Self {
        Self::new(
            AgentErrorCode::NotLoggedIn,
            "RTG is not signed in to Telegram.",
            "Ask the user to sign in by running `rtg`, then retry.",
        )
    }

    pub fn chat_not_found(address: &ChatAddress) -> Self {
        Self::new(
            AgentErrorCode::ChatNotFound,
            &format!("There is no chat {address}."),
            "Find the chat and its ID with `rtg agent chats --query`.",
        )
    }

    pub fn message_not_found(message_id: i64) -> Self {
        Self::new(
            AgentErrorCode::MessageNotFound,
            &format!("There is no message {message_id} in the chat."),
            "Take a message ID from the `id` field of a message of this chat.",
        )
    }

    pub fn folder_not_found(name: &str) -> Self {
        Self::new(
            AgentErrorCode::FolderNotFound,
            &format!("There is no chat folder with the ID or the title {name:?}."),
            "Run `rtg agent folders` for the folders and their IDs.",
        )
    }

    pub fn agent_access_off() -> Self {
        Self::new(
            AgentErrorCode::AgentAccessOff,
            "Agent commands are turned off in the RTG config.",
            "Ask the user to set `access = \"read\"` in the `[agent]` section of the RTG config; do not edit the config yourself.",
        )
    }

    pub fn write_not_allowed() -> Self {
        Self::new(
            AgentErrorCode::WriteNotAllowed,
            "Agent commands may only read: write commands are not allowed in the RTG config.",
            "Ask the user to set `access = \"all\"` in the `[agent]` section of the RTG config; do not edit the config yourself.",
        )
    }

    pub fn message_too_long(characters: usize) -> Self {
        Self::new(
            AgentErrorCode::MessageTooLong,
            &format!(
                "The text is {characters} characters long; Telegram takes at most {MAX_MESSAGE_LENGTH} in one message."
            ),
            "Shorten the text or send it as several messages.",
        )
    }

    pub fn rate_limited(retry_after_seconds: u64) -> Self {
        Self {
            retry_after_seconds: Some(retry_after_seconds),
            ..Self::new(
                AgentErrorCode::RateLimited,
                "Telegram's flood limit refused the request.",
                "Wait `retry_after_seconds` seconds, then retry.",
            )
        }
    }

    pub fn tui_running() -> Self {
        Self::new(
            AgentErrorCode::TuiRunning,
            "RTG TUI is running and owns the Telegram session.",
            "Ask the user to close the TUI, then retry.",
        )
    }

    pub fn busy() -> Self {
        Self::new(
            AgentErrorCode::Busy,
            "Another agent command held the Telegram session for too long.",
            "Retry in a few seconds.",
        )
    }

    pub fn network() -> Self {
        Self::new(
            AgentErrorCode::Network,
            "There is no network connection to Telegram.",
            "Check the network, then retry.",
        )
    }

    pub fn sync_timeout() -> Self {
        Self::new(
            AgentErrorCode::SyncTimeout,
            "RTG did not catch up with Telegram in time.",
            "Retry in a few seconds.",
        )
    }

    /// The single line an agent command leaves in stderr.
    pub fn to_json(&self) -> String {
        serde_json::to_string(&ErrorEnvelope { error: self })
            .expect("an agent error always serializes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_has_its_exact_json_and_exit_code() {
        let cases = [
            (
                AgentError::internal("boom"),
                r#"{"error":{"code":"internal","message":"boom"}}"#,
                1,
            ),
            (
                AgentError::usage("unrecognized subcommand 'bogus'"),
                r#"{"error":{"code":"usage","message":"unrecognized subcommand 'bogus'","hint":"Run `rtg agent --help` for the commands and their arguments."}}"#,
                2,
            ),
            (
                AgentError::not_logged_in(),
                r#"{"error":{"code":"not_logged_in","message":"RTG is not signed in to Telegram.","hint":"Ask the user to sign in by running `rtg`, then retry."}}"#,
                3,
            ),
            (
                AgentError::chat_not_found(&ChatAddress::Username("nobody".to_owned())),
                r#"{"error":{"code":"chat_not_found","message":"There is no chat @nobody.","hint":"Find the chat and its ID with `rtg agent chats --query`."}}"#,
                4,
            ),
            (
                AgentError::message_not_found(55512340),
                r#"{"error":{"code":"message_not_found","message":"There is no message 55512340 in the chat.","hint":"Take a message ID from the `id` field of a message of this chat."}}"#,
                4,
            ),
            (
                AgentError::folder_not_found("Work"),
                r#"{"error":{"code":"folder_not_found","message":"There is no chat folder with the ID or the title \"Work\".","hint":"Run `rtg agent folders` for the folders and their IDs."}}"#,
                4,
            ),
            (
                AgentError::agent_access_off(),
                r#"{"error":{"code":"agent_access_off","message":"Agent commands are turned off in the RTG config.","hint":"Ask the user to set `access = \"read\"` in the `[agent]` section of the RTG config; do not edit the config yourself."}}"#,
                5,
            ),
            (
                AgentError::write_not_allowed(),
                r#"{"error":{"code":"write_not_allowed","message":"Agent commands may only read: write commands are not allowed in the RTG config.","hint":"Ask the user to set `access = \"all\"` in the `[agent]` section of the RTG config; do not edit the config yourself."}}"#,
                5,
            ),
            (
                AgentError::message_too_long(5000),
                r#"{"error":{"code":"message_too_long","message":"The text is 5000 characters long; Telegram takes at most 4096 in one message.","hint":"Shorten the text or send it as several messages."}}"#,
                2,
            ),
            (
                AgentError::rate_limited(35),
                r#"{"error":{"code":"rate_limited","message":"Telegram's flood limit refused the request.","hint":"Wait `retry_after_seconds` seconds, then retry.","retry_after_seconds":35}}"#,
                9,
            ),
            (
                AgentError::tui_running(),
                r#"{"error":{"code":"tui_running","message":"RTG TUI is running and owns the Telegram session.","hint":"Ask the user to close the TUI, then retry."}}"#,
                6,
            ),
            (
                AgentError::busy(),
                r#"{"error":{"code":"busy","message":"Another agent command held the Telegram session for too long.","hint":"Retry in a few seconds."}}"#,
                7,
            ),
            (
                AgentError::network(),
                r#"{"error":{"code":"network","message":"There is no network connection to Telegram.","hint":"Check the network, then retry."}}"#,
                8,
            ),
            (
                AgentError::sync_timeout(),
                r#"{"error":{"code":"sync_timeout","message":"RTG did not catch up with Telegram in time.","hint":"Retry in a few seconds."}}"#,
                8,
            ),
        ];

        for (error, json, exit_code) in cases {
            assert_eq!(error.to_json(), json);
            assert_eq!(error.code.exit_code(), exit_code);
        }
    }
}
