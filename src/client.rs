//! The client type.

use crate::{Error, Http, Result, Session};
use serde::de::DeserializeOwned;
use std::sync::{Arc, Mutex};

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

impl Coros {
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
