//! A signed-in COROS session.

use std::fmt;

/// Token and user id from a login. The token is hidden from `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    pub(crate) access_token: String,
    pub(crate) user_id: String,
}

impl Session {
    /// Build a session from parts.
    pub fn new(access_token: impl Into<String>, user_id: impl Into<String>) -> Self {
        Self {
            access_token: access_token.into(),
            user_id: user_id.into(),
        }
    }
    /// The COROS user id.
    pub fn user_id(&self) -> &str {
        &self.user_id
    }
    /// The access token (secret).
    pub fn access_token(&self) -> &str {
        &self.access_token
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("user_id", &self.user_id)
            .field("access_token", &"<hidden>")
            .finish()
    }
}
