mod chats;
mod history;
mod search;
mod skill;
mod stub;
mod unread;
mod write;

use std::cell::Cell;

use super::{error::AgentErrorCode, *};

struct StubSession {
    authorized: Result<bool, AuthorizationUnknown>,
    sync: Result<(), SyncError>,
    account: Result<Account, AccountUnavailable>,
    synced_before_command: Cell<bool>,
}

impl StubSession {
    fn signed_in() -> Self {
        Self {
            authorized: Ok(true),
            sync: Ok(()),
            account: Ok(Account {
                id: 123456789,
                name: "Ivan Petrov".to_owned(),
                username: Some("ivanp".to_owned()),
            }),
            synced_before_command: Cell::new(false),
        }
    }
}

impl AgentSession for StubSession {
    fn is_authorized(&mut self) -> Result<bool, AuthorizationUnknown> {
        self.authorized
    }

    fn wait_until_synced(&self, _timeout: Duration) -> Result<(), SyncError> {
        self.synced_before_command.set(true);
        self.sync
    }
}

impl AccountSource for StubSession {
    fn account(&self) -> Result<Account, AccountUnavailable> {
        assert!(self.synced_before_command.get());
        self.account.clone()
    }
}

fn run_whoami(session: &mut StubSession, access: AgentAccess) -> Result<String, AgentError> {
    answer(session, |session| whoami(session, access))
}

#[test]
fn whoami_answers_with_the_account_and_the_agent_access() {
    let answer = run_whoami(&mut StubSession::signed_in(), AgentAccess::Read);

    assert_eq!(
        answer.as_deref(),
        Ok(r#"{"id":123456789,"name":"Ivan Petrov","username":"ivanp","access":"read"}"#)
    );
}

#[test]
fn whoami_leaves_out_the_username_an_account_does_not_have() {
    let mut session = StubSession::signed_in();
    session.account = Ok(Account {
        id: 7,
        name: "Anna".to_owned(),
        username: None,
    });

    let answer = run_whoami(&mut session, AgentAccess::All);

    assert_eq!(
        answer.as_deref(),
        Ok(r#"{"id":7,"name":"Anna","access":"all"}"#)
    );
}

#[test]
fn whoami_fails_as_internal_when_the_account_is_unavailable() {
    let mut session = StubSession::signed_in();
    session.account = Err(AccountUnavailable);

    let error = run_whoami(&mut session, AgentAccess::Read).expect_err("no account");

    assert_eq!(error.code, AgentErrorCode::Internal);
}

#[test]
fn a_command_without_a_signed_in_session_fails_and_never_runs() {
    let mut session = StubSession::signed_in();
    session.authorized = Ok(false);

    let error = run_whoami(&mut session, AgentAccess::Read).expect_err("not signed in");

    assert_eq!(error, AgentError::not_logged_in());
    assert!(!session.synced_before_command.get());
}

#[test]
fn an_unknown_authorization_is_an_internal_error_not_a_missing_sign_in() {
    let mut session = StubSession::signed_in();
    session.authorized = Err(AuthorizationUnknown);

    let error = run_whoami(&mut session, AgentAccess::Read).expect_err("unknown");

    assert_eq!(error.code, AgentErrorCode::Internal);
}

#[test]
fn a_command_fails_instead_of_answering_before_the_session_has_caught_up() {
    for (sync_error, expected) in [
        (SyncError::Network, AgentError::network()),
        (SyncError::Timeout, AgentError::sync_timeout()),
    ] {
        let mut session = StubSession::signed_in();
        session.sync = Err(sync_error);
        session.account = Err(AccountUnavailable);

        let error = run_whoami(&mut session, AgentAccess::Read).expect_err("not synced");

        assert_eq!(error, expected);
    }
}

#[test]
fn reading_is_allowed_unless_agent_access_is_off() {
    assert_eq!(
        ensure_reading_allowed(AgentAccess::Off),
        Err(AgentError::agent_access_off())
    );
    assert_eq!(ensure_reading_allowed(AgentAccess::Read), Ok(()));
    assert_eq!(ensure_reading_allowed(AgentAccess::All), Ok(()));
}

#[test]
fn lock_failures_map_to_their_error_codes() {
    assert_eq!(
        AgentError::from(AgentLockError::TuiRunning),
        AgentError::tui_running()
    );
    assert_eq!(AgentError::from(AgentLockError::Busy), AgentError::busy());
}

#[test]
fn writing_is_allowed_only_when_agent_access_is_all() {
    assert_eq!(
        ensure_writing_allowed(AgentAccess::Off),
        Err(AgentError::agent_access_off())
    );
    assert_eq!(
        ensure_writing_allowed(AgentAccess::Read),
        Err(AgentError::write_not_allowed())
    );
    assert_eq!(ensure_writing_allowed(AgentAccess::All), Ok(()));
}

#[test]
fn the_write_log_names_the_command_the_chat_and_the_message() {
    assert_eq!(
        write_log_line("send", -1001234567890, Some(55512360)),
        "agent write command: send chat_id=-1001234567890 message_id=55512360"
    );
    assert_eq!(
        write_log_line("mark-read", 987654321, None),
        "agent write command: mark-read chat_id=987654321"
    );
}
