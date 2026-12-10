//! The client type.

use crate::{Error, Http, Region, Result, Session};
use serde::de::DeserializeOwned;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// COROS client. Cheap to clone.
#[derive(Clone)]
pub struct Coros {
    inner: Arc<Inner>,
}

struct Inner {
    http: Http,
    creds: Option<(String, String)>,
    session: Mutex<Option<Session>>,
}

/// Builds a [`Coros`] client.
#[derive(Debug, Clone)]
pub struct CorosBuilder {
    region: Region,
    timeout: Duration,
    user_agent: String,
    session: Option<Session>,
    creds: Option<(String, String)>,
}

impl CorosBuilder {
    /// Choose the region (default: US).
    pub fn region(mut self, region: Region) -> Self {
        self.region = region;
        self
    }
    /// Per-request timeout (default 30 s).
    pub fn timeout(mut self, t: Duration) -> Self {
        self.timeout = t;
        self
    }
    /// Override the User-Agent.
    pub fn user_agent(mut self, ua: impl Into<String>) -> Self {
        self.user_agent = ua.into();
        self
    }
    /// Start from a saved session (no login call).
    pub fn session(mut self, s: Session) -> Self {
        self.session = Some(s);
        self
    }
    /// Keep credentials for lazy login and re-login on 1019.
    pub fn credentials(mut self, email: impl Into<String>, password: impl Into<String>) -> Self {
        self.creds = Some((email.into(), password.into()));
        self
    }
    /// Build without any network call.
    pub fn build(self) -> Result<Coros> {
        let client = reqwest::Client::builder()
            .timeout(self.timeout)
            .user_agent(self.user_agent)
            .build()?;
        let http = Http::with_client(self.region.base_url(), client);
        Ok(Coros::from_parts(http, self.creds, self.session))
    }
    /// Log in now and return a ready client.
    pub async fn login(self, email: &str, password: &str) -> Result<Coros> {
        let client = self.credentials(email, password).build()?;
        client.relogin().await?;
        Ok(client)
    }
}

impl Coros {
    /// Start building a client.
    pub fn builder() -> CorosBuilder {
        CorosBuilder {
            region: Region::Us,
            timeout: Duration::from_secs(30),
            user_agent: concat!("coros-rs/", env!("CARGO_PKG_VERSION")).into(),
            session: None,
            creds: None,
        }
    }

    #[doc(hidden)]
    pub fn from_parts(
        http: Http,
        creds: Option<(String, String)>,
        session: Option<Session>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                http,
                creds,
                session: Mutex::new(session),
            }),
        }
    }

    /// The current session, if any.
    pub fn session(&self) -> Option<Session> {
        self.inner.session.lock().unwrap().clone()
    }

    #[doc(hidden)]
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T> {
        if self.session().is_none() && self.inner.creds.is_some() {
            self.relogin().await?;
        }
        let s = self.session();
        match self.inner.http.get_json(path, query, s.as_ref()).await {
            Err(Error::TokenInvalid) if self.inner.creds.is_some() => {
                self.relogin().await?;
                let s = self.session();
                self.inner.http.get_json(path, query, s.as_ref()).await
            }
            other => other,
        }
    }

    async fn relogin(&self) -> Result<()> {
        let (email, password) = self.inner.creds.as_ref().expect("checked by callers");
        let s = self.inner.http.login(email, password).await?;
        *self.inner.session.lock().unwrap() = Some(s);
        Ok(())
    }
}
