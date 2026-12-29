use tdlib_rs::enums::{UserStatus, UserType};
use tdlib_rs::types::{Supergroup, User, Usernames, VerificationStatus};

use crate::telegram::tdlib_mappers::format_user_name;

/// What the cache keeps of a TDLib `User`: only the fields its readers use.
///
/// A full `User` takes 856 bytes inline and owns its profile photo on the
/// heap (see ADR 0005).
#[derive(Debug, Clone)]
pub struct CachedUser {
    pub first_name: String,
    pub last_name: String,
    /// The first active username.
    pub username: Option<String>,
    pub status: UserStatus,
    pub is_bot: bool,
    pub is_scam: bool,
    pub is_fake: bool,
}

/// What the cache keeps of a TDLib `Supergroup`.
#[derive(Debug, Clone)]
pub struct CachedSupergroup {
    pub is_forum: bool,
    /// The first active username.
    pub username: Option<String>,
    pub is_scam: bool,
    pub is_fake: bool,
}

impl CachedUser {
    pub fn display_name(&self) -> String {
        format_user_name(&self.first_name, &self.last_name)
    }
}

impl From<User> for CachedUser {
    fn from(user: User) -> Self {
        let (is_scam, is_fake) = scam_and_fake(user.verification_status.as_ref());
        Self {
            first_name: user.first_name,
            last_name: user.last_name,
            username: first_active_username(user.usernames),
            status: user.status,
            is_bot: matches!(user.r#type, UserType::Bot(_)),
            is_scam,
            is_fake,
        }
    }
}

impl From<Supergroup> for CachedSupergroup {
    fn from(supergroup: Supergroup) -> Self {
        let (is_scam, is_fake) = scam_and_fake(supergroup.verification_status.as_ref());
        Self {
            is_forum: supergroup.is_forum,
            username: first_active_username(supergroup.usernames),
            is_scam,
            is_fake,
        }
    }
}

fn first_active_username(usernames: Option<Usernames>) -> Option<String> {
    usernames.and_then(|usernames| usernames.active_usernames.into_iter().next())
}

fn scam_and_fake(verification: Option<&VerificationStatus>) -> (bool, bool) {
    verification.map_or((false, false), |status| (status.is_scam, status.is_fake))
}
