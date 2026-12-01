use crate::usecases::edit_message::EditMessageSourceError;
use crate::usecases::guided_auth::AuthBackendError;
use crate::usecases::list_chats::ListChatsSourceError;
use crate::usecases::list_forum_topics::ListForumTopicsSourceError;
use crate::usecases::load_messages::MessagesSourceError;
use crate::usecases::send_message::SendMessageSourceError;

use super::super::tdlib_client::TdLibError;

/// TDLib error code for a request that needs an authorized session.
const TDLIB_ERROR_UNAUTHORIZED: i32 = 401;

/// TDLib error code for a rate-limited request: TDLib turns a long Telegram
/// `FLOOD_WAIT_N` into "Too Many Requests: retry after N".
const TDLIB_ERROR_TOO_MANY_REQUESTS: i32 = 429;

/// Maps TDLib initialization error to AuthBackendError.
pub(super) fn map_init_error(error: TdLibError) -> AuthBackendError {
    AuthBackendError::Transient {
        code: "AUTH_BACKEND_UNAVAILABLE",
        message: format!("TDLib initialization failed: {error}"),
    }
}

/// Maps TDLib error to AuthBackendError.
pub(super) fn map_tdlib_error(error: TdLibError) -> AuthBackendError {
    match error {
        TdLibError::Timeout { .. } => AuthBackendError::Timeout,
        TdLibError::Request { .. } => AuthBackendError::Transient {
            code: "AUTH_BACKEND_UNAVAILABLE",
            message: error.to_string(),
        },
        TdLibError::Init { message }
        | TdLibError::Internal { message }
        | TdLibError::Decode { message, .. } => AuthBackendError::Transient {
            code: "AUTH_BACKEND_UNAVAILABLE",
            message,
        },
        TdLibError::Shutdown { message } => AuthBackendError::Transient {
            code: "AUTH_BACKEND_CLOSED",
            message,
        },
    }
}

/// Maps phone number request error.
pub(super) fn map_request_code_error(error: TdLibError) -> AuthBackendError {
    let TdLibError::Request { code, message } = &error else {
        return map_tdlib_error(error);
    };

    let msg_lower = message.to_ascii_lowercase();

    if msg_lower.contains("phone") && msg_lower.contains("invalid") {
        return AuthBackendError::InvalidPhone;
    }

    // Checked before the flood wait: `API_ID_PUBLISHED_FLOOD` is not a wait.
    if msg_lower.contains("api_id_") {
        return AuthBackendError::ApiCredentialsRejected;
    }

    if let Some(seconds) = parse_flood_wait_seconds(*code, &msg_lower) {
        return AuthBackendError::FloodWait { seconds };
    }

    AuthBackendError::Transient {
        code: "AUTH_REQUEST_CODE_FAILED",
        message: error.to_string(),
    }
}

/// Maps sign-in error.
pub(super) fn map_sign_in_error(error: TdLibError) -> AuthBackendError {
    let TdLibError::Request { code, message } = &error else {
        return map_tdlib_error(error);
    };

    let msg_lower = message.to_ascii_lowercase();

    if msg_lower.contains("code")
        && (msg_lower.contains("invalid") || msg_lower.contains("expired"))
    {
        return AuthBackendError::InvalidCode;
    }

    if let Some(seconds) = parse_flood_wait_seconds(*code, &msg_lower) {
        return AuthBackendError::FloodWait { seconds };
    }

    AuthBackendError::Transient {
        code: "AUTH_SIGN_IN_FAILED",
        message: error.to_string(),
    }
}

/// Maps password verification error.
pub(super) fn map_password_error(error: TdLibError) -> AuthBackendError {
    let TdLibError::Request { code, message } = &error else {
        return map_tdlib_error(error);
    };

    let msg_lower = message.to_ascii_lowercase();

    if msg_lower.contains("password") && msg_lower.contains("invalid") {
        return AuthBackendError::WrongPassword;
    }

    if let Some(seconds) = parse_flood_wait_seconds(*code, &msg_lower) {
        return AuthBackendError::FloodWait { seconds };
    }

    AuthBackendError::Transient {
        code: "AUTH_PASSWORD_VERIFY_FAILED",
        message: error.to_string(),
    }
}

/// Extracts the wait time of a rate-limited request.
///
/// Code 429 is how TDLib reports it; a `flood` message also counts, for an
/// MTProto error relayed as is. `msg_lower` must already be lowercased.
pub(super) fn parse_flood_wait_seconds(code: i32, msg_lower: &str) -> Option<u32> {
    if code != TDLIB_ERROR_TOO_MANY_REQUESTS && !msg_lower.contains("flood") {
        return None;
    }

    msg_lower
        .split(|ch: char| !ch.is_ascii_digit())
        .find_map(|part| {
            (!part.is_empty())
                .then(|| part.parse::<u32>().ok())
                .flatten()
        })
}

/// TDLib answers 401 to any request that needs an authorized session; the
/// message check is a fallback for an error that comes without that code.
fn is_unauthorized(code: i32, msg_lower: &str) -> bool {
    code == TDLIB_ERROR_UNAUTHORIZED || msg_lower.contains("unauthorized")
}

/// Maps TDLib error to ListChatsSourceError.
pub(super) fn map_list_chats_error(error: TdLibError) -> ListChatsSourceError {
    let TdLibError::Request { code, message } = &error else {
        return ListChatsSourceError::Unavailable;
    };
    let msg = message.to_ascii_lowercase();

    if is_unauthorized(*code, &msg) {
        return ListChatsSourceError::Unauthorized;
    }

    ListChatsSourceError::Unavailable
}

/// Maps TDLib error to MessagesSourceError.
pub(super) fn map_messages_error(error: TdLibError) -> MessagesSourceError {
    let TdLibError::Request { code, message } = &error else {
        return MessagesSourceError::Unavailable;
    };
    let msg = message.to_ascii_lowercase();

    if is_unauthorized(*code, &msg) {
        return MessagesSourceError::Unauthorized;
    }

    if msg.contains("chat") && msg.contains("not found") {
        return MessagesSourceError::ChatNotFound;
    }

    MessagesSourceError::Unavailable
}

/// Maps TDLib error to ListForumTopicsSourceError.
pub(super) fn map_forum_topics_error(error: TdLibError) -> ListForumTopicsSourceError {
    let TdLibError::Request { code, message } = &error else {
        return ListForumTopicsSourceError::Unavailable;
    };
    let msg = message.to_ascii_lowercase();

    if is_unauthorized(*code, &msg) {
        return ListForumTopicsSourceError::Unauthorized;
    }

    if msg.contains("chat") && msg.contains("not found") {
        return ListForumTopicsSourceError::ChatNotFound;
    }

    // TDLib returns "The chat is not a forum" / "The supergroup must be a
    // forum" / "CHANNEL_FORUM_MISSING" when our cached `is_forum` flag is
    // stale. Surface this as a hard data error so the UI shows an error
    // state instead of looping in Loading.
    if msg.contains("not a forum")
        || msg.contains("must be a forum")
        || msg.contains("forum_missing")
    {
        return ListForumTopicsSourceError::InvalidData;
    }

    ListForumTopicsSourceError::Unavailable
}

/// Whether `searchPublicChat` failed because nobody holds the username:
/// Telegram answers `USERNAME_NOT_OCCUPIED` or `USERNAME_INVALID`, and TDLib
/// itself rejects a malformed one with "Username is invalid".
pub(super) fn is_unknown_username(error: &TdLibError) -> bool {
    matches!(error, TdLibError::Request { message, .. } if message.to_ascii_lowercase().contains("username"))
}

/// Maps TDLib error to SendMessageSourceError.
pub(super) fn map_send_message_error(error: TdLibError) -> SendMessageSourceError {
    let TdLibError::Request { code, message } = &error else {
        return SendMessageSourceError::Unavailable;
    };
    let msg = message.to_ascii_lowercase();

    if is_unauthorized(*code, &msg) {
        return SendMessageSourceError::Unauthorized;
    }

    if msg.contains("chat") && msg.contains("not found") {
        return SendMessageSourceError::ChatNotFound;
    }

    SendMessageSourceError::Unavailable
}

pub(super) fn map_edit_message_error(error: TdLibError) -> EditMessageSourceError {
    let TdLibError::Request { code, message } = &error else {
        return EditMessageSourceError::Unavailable;
    };
    let msg = message.to_ascii_lowercase();

    if is_unauthorized(*code, &msg) {
        return EditMessageSourceError::Unauthorized;
    }

    if msg.contains("message") && msg.contains("not found") {
        return EditMessageSourceError::MessageNotFound;
    }

    EditMessageSourceError::Unavailable
}

#[cfg(test)]
mod tests;
