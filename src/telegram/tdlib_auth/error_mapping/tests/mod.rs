use super::*;

fn request(code: i32, message: &str) -> TdLibError {
    TdLibError::Request {
        code,
        message: message.to_owned(),
    }
}

fn assert_classified<E: PartialEq + std::fmt::Debug>(
    map: fn(TdLibError) -> E,
    cases: &[(i32, &str, E)],
) {
    for (code, message, expected) in cases {
        assert_eq!(
            &map(request(*code, message)),
            expected,
            "code {code}, message {message:?}"
        );
    }
}

#[test]
fn unknown_username_is_recognised_by_message() {
    assert!(is_unknown_username(&request(400, "USERNAME_NOT_OCCUPIED")));
    assert!(is_unknown_username(&request(400, "USERNAME_INVALID")));
    assert!(is_unknown_username(&request(400, "Username is invalid")));
    assert!(!is_unknown_username(&request(
        429,
        "Too Many Requests: retry after 5"
    )));
    assert!(!is_unknown_username(&TdLibError::Timeout {
        message: "searchPublicChat".to_owned(),
    }));
}

#[test]
fn list_chats_errors_are_classified_by_code_then_message() {
    use ListChatsSourceError::{Unauthorized, Unavailable};
    assert_classified(
        map_list_chats_error,
        &[
            (401, "Unauthorized", Unauthorized),
            (401, "SESSION_REVOKED", Unauthorized),
            (400, "Unauthorized", Unauthorized),
            (403, "MESSAGE_AUTHOR_REQUIRED", Unavailable),
            (400, "AUTH_BYTES_INVALID", Unavailable),
            (500, "Internal Server Error", Unavailable),
        ],
    );
}

#[test]
fn messages_errors_are_classified_by_code_then_message() {
    use MessagesSourceError::{ChatNotFound, Unauthorized, Unavailable};
    assert_classified(
        map_messages_error,
        &[
            (401, "Unauthorized", Unauthorized),
            (401, "SESSION_REVOKED", Unauthorized),
            (403, "MESSAGE_AUTHOR_REQUIRED", Unavailable),
            (400, "Chat not found", ChatNotFound),
            (500, "Internal Server Error", Unavailable),
        ],
    );
}

#[test]
fn forum_topics_errors_are_classified_by_code_then_message() {
    use ListForumTopicsSourceError::{ChatNotFound, InvalidData, Unauthorized, Unavailable};
    assert_classified(
        map_forum_topics_error,
        &[
            (401, "Unauthorized", Unauthorized),
            (401, "SESSION_REVOKED", Unauthorized),
            (403, "MESSAGE_AUTHOR_REQUIRED", Unavailable),
            (400, "Chat not found", ChatNotFound),
            (400, "CHANNEL_FORUM_MISSING", InvalidData),
        ],
    );
}

#[test]
fn send_message_errors_are_classified_by_code_then_message() {
    use SendMessageSourceError::{ChatNotFound, Unauthorized, Unavailable};
    assert_classified(
        map_send_message_error,
        &[
            (401, "Unauthorized", Unauthorized),
            (401, "SESSION_REVOKED", Unauthorized),
            (403, "MESSAGE_AUTHOR_REQUIRED", Unavailable),
            (400, "Chat not found", ChatNotFound),
            (403, "CHAT_WRITE_FORBIDDEN", Unavailable),
        ],
    );
}

#[test]
fn edit_message_errors_are_classified_by_code_then_message() {
    use EditMessageSourceError::{MessageNotFound, Unauthorized, Unavailable};
    assert_classified(
        map_edit_message_error,
        &[
            (401, "Unauthorized", Unauthorized),
            (401, "SESSION_REVOKED", Unauthorized),
            (403, "MESSAGE_AUTHOR_REQUIRED", Unavailable),
            (400, "MESSAGE_AUTHOR_REQUIRED", Unavailable),
            (400, "Message not found", MessageNotFound),
            (400, "Message can't be edited", Unavailable),
        ],
    );
}

#[test]
fn request_code_errors_are_classified_by_code_then_message() {
    assert_classified(
        map_request_code_error,
        &[
            (400, "PHONE_NUMBER_INVALID", AuthBackendError::InvalidPhone),
            (
                400,
                "API_ID_PUBLISHED_FLOOD",
                AuthBackendError::ApiCredentialsRejected,
            ),
            (
                400,
                "API_ID_INVALID",
                AuthBackendError::ApiCredentialsRejected,
            ),
            (
                429,
                "Too Many Requests: retry after 300",
                AuthBackendError::FloodWait { seconds: 300 },
            ),
            (
                420,
                "FLOOD_WAIT_67",
                AuthBackendError::FloodWait { seconds: 67 },
            ),
            (
                400,
                "PHONE_NUMBER_BANNED",
                AuthBackendError::Transient {
                    code: "AUTH_REQUEST_CODE_FAILED",
                    message: "TDLib request error 400: PHONE_NUMBER_BANNED".to_owned(),
                },
            ),
        ],
    );
}

#[test]
fn sign_in_errors_are_classified_by_code_then_message() {
    assert_classified(
        map_sign_in_error,
        &[
            (400, "PHONE_CODE_INVALID", AuthBackendError::InvalidCode),
            (400, "PHONE_CODE_EXPIRED", AuthBackendError::InvalidCode),
            (
                429,
                "Too Many Requests: retry after 60",
                AuthBackendError::FloodWait { seconds: 60 },
            ),
            (
                400,
                "SESSION_PASSWORD_NEEDED",
                AuthBackendError::Transient {
                    code: "AUTH_SIGN_IN_FAILED",
                    message: "TDLib request error 400: SESSION_PASSWORD_NEEDED".to_owned(),
                },
            ),
        ],
    );
}

#[test]
fn password_errors_are_classified_by_code_then_message() {
    assert_classified(
        map_password_error,
        &[
            (
                400,
                "PASSWORD_HASH_INVALID",
                AuthBackendError::WrongPassword,
            ),
            (
                429,
                "Too Many Requests: retry after 120",
                AuthBackendError::FloodWait { seconds: 120 },
            ),
            (
                500,
                "Internal Server Error",
                AuthBackendError::Transient {
                    code: "AUTH_PASSWORD_VERIFY_FAILED",
                    message: "TDLib request error 500: Internal Server Error".to_owned(),
                },
            ),
        ],
    );
}

#[test]
fn errors_that_never_reached_tdlib_are_unavailable() {
    let timeout = || TdLibError::Timeout {
        message: "waiting for response".to_owned(),
    };
    assert_eq!(
        map_list_chats_error(timeout()),
        ListChatsSourceError::Unavailable
    );
    assert_eq!(
        map_messages_error(timeout()),
        MessagesSourceError::Unavailable
    );
    assert_eq!(
        map_forum_topics_error(timeout()),
        ListForumTopicsSourceError::Unavailable
    );
    assert_eq!(
        map_send_message_error(timeout()),
        SendMessageSourceError::Unavailable
    );
    assert_eq!(
        map_edit_message_error(timeout()),
        EditMessageSourceError::Unavailable
    );
}

#[test]
fn internal_error_maps_to_unavailable_auth_backend() {
    let error = TdLibError::Internal {
        message: "auth state receiver lock poisoned".to_owned(),
    };
    assert_eq!(
        map_tdlib_error(error),
        AuthBackendError::Transient {
            code: "AUTH_BACKEND_UNAVAILABLE",
            message: "auth state receiver lock poisoned".to_owned(),
        }
    );
}

#[test]
fn forum_topics_error_chat_not_found_is_mapped() {
    let err = request(400, "Chat not found");
    assert_eq!(
        map_forum_topics_error(err),
        ListForumTopicsSourceError::ChatNotFound
    );
}

#[test]
fn forum_topics_error_not_a_forum_is_invalid_data() {
    let err = request(400, "The chat is not a forum");
    assert_eq!(
        map_forum_topics_error(err),
        ListForumTopicsSourceError::InvalidData
    );
}

#[test]
fn forum_topics_error_must_be_a_forum_is_invalid_data() {
    let err = request(400, "The supergroup must be a forum");
    assert_eq!(
        map_forum_topics_error(err),
        ListForumTopicsSourceError::InvalidData
    );
}

#[test]
fn forum_topics_error_unknown_falls_back_to_unavailable() {
    let err = request(500, "Internal Server Error");
    assert_eq!(
        map_forum_topics_error(err),
        ListForumTopicsSourceError::Unavailable
    );
}
