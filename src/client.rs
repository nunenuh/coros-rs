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

impl std::fmt::Debug for Coros {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Coros")
            .field("session", &self.session())
            .finish_non_exhaustive()
    }
}

struct Inner {
    http: Http,
    creds: Option<(String, String)>,
    method: crate::LoginMethod,
    remember: bool,
    session: Mutex<Option<Session>>,
    mobile_token: Mutex<Option<String>>,
}

/// Builds a [`Coros`] client.
#[derive(Clone)]
pub struct CorosBuilder {
    pub(crate) region: Region,
    pub(crate) timeout: Duration,
    pub(crate) user_agent: String,
    pub(crate) session: Option<Session>,
    pub(crate) creds: Option<(String, String)>,
    pub(crate) method: crate::LoginMethod,
    pub(crate) remember: bool,
    pub(crate) s3_override: Option<url::Url>,
}

impl std::fmt::Debug for CorosBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CorosBuilder")
            .field("region", &self.region)
            .field("timeout", &self.timeout)
            .field("user_agent", &self.user_agent)
            .field("session", &self.session)
            .field(
                "credentials",
                &self.creds.as_ref().map(|(email, _)| (email, "<hidden>")),
            )
            .finish()
    }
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
    ///
    /// The password is held in memory only, for re-login. It is never written by
    /// [`Session::save`] and never shown by `Debug`.
    pub fn credentials(mut self, email: impl Into<String>, password: impl Into<String>) -> Self {
        self.creds = Some((email.into(), password.into()));
        self
    }
    /// Choose how the password is sent (default: bcrypt `p1`/`p2`). There is no automatic fallback.
    pub fn login_method(mut self, m: crate::LoginMethod) -> Self {
        self.method = m;
        self
    }
    /// Ask COROS to remember the login (`rmbm`), so the session can be renewed with
    /// [`Coros::refresh`] and is renewed automatically when the token expires. Off by default.
    pub fn remember_me(mut self, yes: bool) -> Self {
        self.remember = yes;
        self
    }
    /// Send S3 uploads to this base instead of AWS. For tests against a fake server.
    #[doc(hidden)]
    pub fn s3_endpoint(mut self, url: url::Url) -> Self {
        self.s3_override = Some(url);
        self
    }
    /// Build without any network call.
    pub fn build(self) -> Result<Coros> {
        if !crate::region::url_allowed(&self.region.base_url()) {
            return Err(Error::InvalidInput(
                "region base URL must be https (or http on localhost)".into(),
            ));
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(self.timeout)
            .user_agent(self.user_agent)
            .build()?;
        let http =
            Http::with_client(self.region.base_url(), client).with_s3_override(self.s3_override);
        Ok(Coros::from_parts_with(
            http,
            self.creds,
            self.session,
            self.method,
            self.remember,
        ))
    }
    /// Log in now and return a ready client.
    pub async fn login(self, email: &str, password: &str) -> Result<Coros> {
        let client = self.credentials(email, password).build()?;
        client.relogin().await?;
        Ok(client)
    }
}

impl Coros {
    /// COROS's numeric region id, from the host: 1 US (default), 2 China, 3 Europe.
    pub(crate) fn region_id(&self) -> i64 {
        match self.http().base().host_str() {
            Some(h) if h.contains("cnapi") => 2,
            Some(h) if h.contains("euapi") => 3,
            _ => 1,
        }
    }

    /// Start building a client.
    pub fn builder() -> CorosBuilder {
        CorosBuilder {
            region: Region::Us,
            timeout: Duration::from_secs(30),
            user_agent: concat!("coros-rs/", env!("CARGO_PKG_VERSION")).into(),
            session: None,
            creds: None,
            method: crate::LoginMethod::default(),
            remember: false,
            s3_override: None,
        }
    }

    #[doc(hidden)]
    pub fn from_parts(
        http: Http,
        creds: Option<(String, String)>,
        session: Option<Session>,
    ) -> Self {
        Self::from_parts_with(http, creds, session, crate::LoginMethod::default(), false)
    }

    pub(crate) fn from_parts_with(
        http: Http,
        creds: Option<(String, String)>,
        session: Option<Session>,
        method: crate::LoginMethod,
        remember: bool,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                http,
                creds,
                method,
                remember,
                session: Mutex::new(session),
                mobile_token: Mutex::new(None),
            }),
        }
    }

    /// The current session, if any.
    pub fn session(&self) -> Option<Session> {
        self.inner.session.lock().unwrap().clone()
    }

    pub(crate) fn http(&self) -> &Http {
        &self.inner.http
    }

    /// Run a call with the session; log in first if there is none and credentials are held,
    /// and on 1019 log in once more and retry once.
    pub(crate) async fn authed<T, F, Fut>(&self, f: F) -> Result<T>
    where
        F: Fn(Option<Session>) -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        if self.session().is_none() && self.inner.creds.is_some() {
            self.relogin().await?;
        }
        match f(self.session()).await {
            Err(Error::TokenInvalid) => {
                // Renew with the refresh cookies first; a failed refresh falls through to a
                // fresh login when credentials are held.
                if self.session().is_some_and(|s| s.can_refresh()) && self.refresh().await.is_ok() {
                    return f(self.session()).await;
                }
                if self.inner.creds.is_some() {
                    self.relogin().await?;
                    f(self.session()).await
                } else {
                    Err(Error::TokenInvalid)
                }
            }
            other => other,
        }
    }

    #[doc(hidden)]
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T> {
        self.authed(|s| async move { self.inner.http.get_json(path, query, s.as_ref()).await })
            .await
    }

    /// POST a multipart form with one text field.
    pub(crate) async fn post_form_text<T: DeserializeOwned>(
        &self,
        path: &str,
        field: &str,
        text: String,
    ) -> Result<T> {
        self.authed(|s| {
            let text = text.clone();
            async move {
                self.inner
                    .http
                    .post_form_text(path, field, text, s.as_ref())
                    .await
            }
        })
        .await
    }

    /// POST a multipart form with several text fields.
    pub(crate) async fn post_form_fields<T: DeserializeOwned>(
        &self,
        path: &str,
        fields: Vec<(String, String)>,
    ) -> Result<T> {
        self.authed(|s| {
            let fields = fields.clone();
            async move {
                self.inner
                    .http
                    .post_form_fields(path, fields, s.as_ref())
                    .await
            }
        })
        .await
    }

    /// STS credentials from the Training Hub web proxy at `base`.
    pub(crate) async fn sts(&self, base: &url::Url) -> Result<serde_json::Value> {
        self.authed(|s| async move {
            match s {
                Some(sess) => self.inner.http.sts(base, &sess).await,
                None => Err(Error::TokenInvalid),
            }
        })
        .await
    }

    /// POST a JSON body.
    pub(crate) async fn post_json<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<T> {
        self.authed(|s| async move { self.inner.http.post_json(path, body, s.as_ref()).await })
            .await
    }

    /// POST a JSON body with query parameters.
    pub(crate) async fn post_json_query<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        body: &serde_json::Value,
    ) -> Result<T> {
        self.authed(|s| async move {
            self.inner
                .http
                .post_json_query(path, query, body, s.as_ref())
                .await
        })
        .await
    }

    /// POST with query parameters and no body. `with_user` adds the session's `userId`.
    pub(crate) async fn post_query<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        with_user: bool,
    ) -> Result<T> {
        self.authed(|s| async move {
            let mut q = query.to_vec();
            if let (true, Some(sess)) = (with_user, s.as_ref()) {
                q.push(("userId", sess.user_id().to_string()));
            }
            self.inner.http.post_query(path, &q, s.as_ref()).await
        })
        .await
    }

    /// POST to the phone-app API with its own login (needs the credentials the client
    /// was built with). Logs in on first use and once more on an expired token (1019).
    pub(crate) async fn mobile_post(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let Some((email, password)) = self.inner.creds.as_ref() else {
            return Err(Error::InvalidInput(
                "this call uses the phone-app login, which needs the account and password".into(),
            ));
        };
        for attempt in 0..2 {
            let cached = self.inner.mobile_token.lock().unwrap().clone();
            let token = match cached {
                Some(t) => t,
                None => {
                    let data = self
                        .inner
                        .http
                        .mobile_post(
                            "/coros/user/login",
                            None,
                            &crate::mobile::login_body(email, password)?,
                        )
                        .await?;
                    let t = data
                        .get("accessToken")
                        .and_then(serde_json::Value::as_str)
                        .filter(|t| !t.is_empty())
                        .ok_or_else(|| Error::Api {
                            code: "0000".into(),
                            message: "mobile login returned no accessToken".into(),
                        })?
                        .to_string();
                    *self.inner.mobile_token.lock().unwrap() = Some(t.clone());
                    t
                }
            };
            match self.inner.http.mobile_post(path, Some(&token), body).await {
                Err(Error::TokenInvalid) if attempt == 0 => {
                    *self.inner.mobile_token.lock().unwrap() = None;
                }
                other => return other,
            }
        }
        Err(Error::TokenInvalid)
    }

    async fn relogin(&self) -> Result<()> {
        let (email, password) = self.inner.creds.as_ref().expect("checked by callers");
        let s = if self.inner.remember {
            self.inner
                .http
                .login_remembered(email, password, self.inner.method)
                .await?
        } else {
            self.inner
                .http
                .login_with(email, password, self.inner.method)
                .await?
        };
        *self.inner.session.lock().unwrap() = Some(s);
        Ok(())
    }

    /// Renew the access token with the refresh cookies (`POST /account/refresh`).
    ///
    /// Needs a session from a login made with [`CorosBuilder::remember_me`]. COROS answers with
    /// a **new** token and rotates the cookies; the old token stops working at once, so every
    /// clone of this client picks the new one up, but another process holding the old token
    /// does not. Save the session again afterwards if you persist it.
    pub async fn refresh(&self) -> Result<()> {
        let session = self.session().ok_or(Error::TokenInvalid)?;
        let Some(cookies) = session.refresh_cookies.as_deref() else {
            return Err(Error::InvalidInput(
                "the session has no refresh cookies; log in with remember_me(true)".into(),
            ));
        };
        let (token, jar) = self.inner.http.refresh_token(cookies).await?;
        let mut renewed = Session::new(token, session.user_id.clone());
        renewed.refresh_cookies = Some(crate::http::cookie_header(&jar));
        *self.inner.session.lock().unwrap() = Some(renewed);
        Ok(())
    }

    /// End the session at COROS (`POST /account/logout`) and forget it here.
    ///
    /// A token that is already invalid counts as logged out. Later calls log in again if
    /// credentials are held; otherwise they fail with [`Error::TokenInvalid`].
    pub async fn logout(&self) -> Result<()> {
        let Some(session) = self.session() else {
            return Ok(());
        };
        let r: Result<serde_json::Value> = self
            .inner
            .http
            .post_query("/account/logout", &[], Some(&session))
            .await;
        match r {
            Ok(_) | Err(Error::TokenInvalid) => {
                *self.inner.session.lock().unwrap() = None;
                Ok(())
            }
            Err(e) => Err(e),
        }
    }
}
