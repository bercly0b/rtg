use serde::Serialize;

use crate::infra::config::AgentAccess;

use super::{AccountSource, AgentError};

/// The answer of `rtg agent whoami`.
#[derive(Debug, Serialize)]
pub struct WhoAmI {
    id: i64,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    access: AgentAccess,
}

pub fn whoami(source: &impl AccountSource, access: AgentAccess) -> Result<WhoAmI, AgentError> {
    let account = source
        .account()
        .map_err(|_| AgentError::internal("Telegram did not tell which account is signed in."))?;

    Ok(WhoAmI {
        id: account.id,
        name: account.name,
        username: account.username,
        access,
    })
}
