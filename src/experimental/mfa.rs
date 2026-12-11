//! Two-factor login: password step, emailed code, verify.
//!
//! The flow comes from one source (the CorosLink project's reading of the production web client)
//! and has never been run against a real account.

use crate::{Coros, CorosBuilder, Error, Http, LoginMethod, Region, Result, Session};
use serde::Deserialize;
use serde_json::{json, Value};

/// The result of the password step.
#[derive(Debug)]
pub enum LoginOutcome {
    /// Signed in; no second factor was needed.
    Ready(Coros),
    /// A code is needed: call [`PendingLogin::send_code`] then [`PendingLogin::verify`].
    NeedsCode(Box<PendingLogin>),
}

struct Challenge {
    ticket: String,
    app_key: String,
    account: String,
    account_type: String,
    user_id: Option<String>,
}

/// A login waiting for its emailed code. Held in memory only.
pub struct PendingLogin {
    http: Http,
    challenge: Challenge,
    creds: (String, String),
    method: LoginMethod,
}

impl std::fmt::Debug for PendingLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingLogin").finish_non_exhaustive()
    }
}

impl PendingLogin {
    /// Ask COROS to email the 6-digit code (`POST /account/captcha`).
    pub async fn send_code(&self) -> Result<()> {
        let body = json!({
            "account": self.challenge.account,
            "codeType": 20,
            "lengthType": 2,
            "accountType": self.challenge.account_type,
        });
        self.http.post_public("/account/captcha", &body).await?;
        Ok(())
    }

    /// Finish the login with the 6-digit code (`POST /account/2fa/login/verify`).
    pub async fn verify(self, code: &str) -> Result<Coros> {
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::InvalidInput("the code is 6 digits".into()));
        }
        let body = json!({"loginTicket": self.challenge.ticket, "appKey": self.challenge.app_key, "code": code});
        let data = self
            .http
            .post_public("/account/2fa/login/verify", &body)
            .await?;
        let d: VerifyData = serde_json::from_value(data).map_err(|source| Error::Decode {
            path: "/account/2fa/login/verify".into(),
            source,
        })?;
        let user_id = d
            .user_id
            .or(self.challenge.user_id)
            .ok_or_else(|| Error::Api {
                code: "2fa-no-user".into(),
                message: "verify reply had no user id".into(),
            })?;
        let session = Session::new(d.access_token, user_id);
        Ok(Coros::from_parts_with(
            self.http,
            Some(self.creds),
            Some(session),
            self.method,
            false,
        ))
    }
}

#[derive(Deserialize)]
struct VerifyData {
    #[serde(rename = "accessToken")]
    access_token: String,
    #[serde(
        rename = "userId",
        default,
        deserialize_with = "crate::lenient::id_string_opt"
    )]
    user_id: Option<String>,
}

impl CorosBuilder {
    /// Password step that can stop at a two-factor challenge instead of failing.
    ///
    /// When the challenge names a region, the code is sent and checked on that region's server,
    /// except with a [`Region::Custom`] base, which is kept as is.
    pub async fn begin_login(self, email: &str, password: &str) -> Result<LoginOutcome> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(self.timeout)
            .user_agent(self.user_agent.clone())
            .build()?;
        let http = Http::with_client(self.region.base_url(), client);
        let data = http.login_raw(email, password, self.method).await?;
        let creds = (email.to_string(), password.to_string());
        if data.get("accessToken").is_some() {
            let d: LoginTokenData =
                serde_json::from_value(data).map_err(|source| Error::Decode {
                    path: "/account/login".into(),
                    source,
                })?;
            let session = Session::new(d.access_token, d.user_id);
            return Ok(LoginOutcome::Ready(Coros::from_parts_with(
                http,
                Some(creds),
                Some(session),
                self.method,
                false,
            )));
        }
        let text = |k: &str| crate::training::text(data.get(k)).filter(|s| !s.trim().is_empty());
        let (Some(ticket), Some(app_key)) = (text("loginTicket"), text("appKey")) else {
            return Err(Error::Api {
                code: "2fa-incomplete".into(),
                message: "incomplete two-factor challenge".into(),
            });
        };
        let challenge = Challenge {
            ticket,
            app_key,
            account: text("account").unwrap_or_else(|| email.to_string()),
            account_type: text("accountType2fa").unwrap_or_else(|| "2".into()),
            user_id: text("userId"),
        };
        let http = match (
            &self.region,
            crate::health::as_num(data.get("regionId").unwrap_or(&Value::Null)),
        ) {
            (Region::Custom(_), _) => http,
            (_, Some(id)) => match region_for_id(id as i64) {
                Some(r) => http.with_base(r.base_url()),
                None => http,
            },
            _ => http,
        };
        Ok(LoginOutcome::NeedsCode(Box::new(PendingLogin {
            http,
            challenge,
            creds,
            method: self.method,
        })))
    }
}

#[derive(Deserialize)]
struct LoginTokenData {
    #[serde(rename = "accessToken")]
    access_token: String,
    #[serde(rename = "userId", deserialize_with = "crate::lenient::id_string")]
    user_id: String,
}

/// Server for a challenge's region id: 1 US, 2 China, 3 Europe (4 Singapore is not a named region).
pub(crate) fn region_for_id(id: i64) -> Option<Region> {
    match id {
        1 => Some(Region::Us),
        2 => Some(Region::Cn),
        3 => Some(Region::Eu),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::region_for_id;
    use crate::Region;

    #[test]
    fn region_ids_map_to_servers() {
        assert_eq!(region_for_id(1), Some(Region::Us));
        assert_eq!(region_for_id(2), Some(Region::Cn));
        assert_eq!(region_for_id(3), Some(Region::Eu));
        assert_eq!(region_for_id(4), None);
        assert_eq!(region_for_id(0), None);
    }
}
