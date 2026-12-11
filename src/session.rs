//! A signed-in COROS session.

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

/// Token and user id from a login. The token is hidden from `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub(crate) access_token: String,
    pub(crate) user_id: String,
    /// The `Cookie` header value COROS needs to refresh the token; only set by a login that
    /// asked to be remembered. A secret, like the token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) refresh_cookies: Option<String>,
}

impl Session {
    /// Build a session from parts.
    pub fn new(access_token: impl Into<String>, user_id: impl Into<String>) -> Self {
        Self {
            access_token: access_token.into(),
            user_id: user_id.into(),
            refresh_cookies: None,
        }
    }
    /// Whether this session holds what a token refresh needs (a login with `remember_me`).
    pub fn can_refresh(&self) -> bool {
        self.refresh_cookies.is_some()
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

impl Session {
    /// Save as JSON with mode 0600 (Unix), written atomically.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        use std::io::Write;
        let path = path.as_ref();
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(
            ".{}.{}.tmp",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let tmp = path.with_file_name(name);
        let json =
            serde_json::to_vec_pretty(self).map_err(|e| Error::InvalidInput(e.to_string()))?;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let res = opts
            .open(&tmp)
            .and_then(|mut f| f.write_all(&json))
            .and_then(|()| std::fs::rename(&tmp, path));
        if res.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(res?)
    }
    /// Load a saved session.
    pub fn load(path: impl AsRef<Path>) -> Result<Session> {
        let path = path.as_ref();
        let bytes = std::fs::read(path)?;
        serde_json::from_slice(&bytes).map_err(|source| Error::Decode {
            path: path.display().to_string(),
            source,
        })
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("user_id", &self.user_id)
            .field("access_token", &"<hidden>")
            .field("can_refresh", &self.can_refresh())
            .finish_non_exhaustive()
    }
}
