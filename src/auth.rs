//! Login with account and password.

use crate::{Error, Http, Result, Session};

pub(crate) fn md5_hex(s: &str) -> String {
    use md5::{Digest, Md5};
    Md5::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(serde::Deserialize)]
struct LoginData {
    #[serde(rename = "accessToken")]
    access_token: String,
    #[serde(rename = "userId", deserialize_with = "crate::lenient::id_string")]
    user_id: String,
}

/// How the password is sent to `/account/login`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum LoginMethod {
    /// `p1` = bcrypt of the MD5 hex digest, `p2` = its salt. What the production web client sends.
    #[default]
    Bcrypt,
    /// `pwd` = MD5 hex digest. The older form; opt-in only.
    Md5,
}

impl Http {
    /// Log in with the default method ([`LoginMethod::Bcrypt`]).
    pub async fn login(&self, email: &str, password: &str) -> Result<Session> {
        self.login_with(email, password, LoginMethod::default())
            .await
    }

    /// Log in with email and password (`POST /account/login`) using a chosen method.
    ///
    /// A reply that asks for a two-factor code is [`Error::TwoFactorRequired`].
    pub async fn login_with(
        &self,
        email: &str,
        password: &str,
        method: LoginMethod,
    ) -> Result<Session> {
        let data = self.login_raw(email, password, method).await?;
        if data.get("accessToken").is_none() && data.get("loginTicket").is_some() {
            return Err(Error::TwoFactorRequired);
        }
        let d: LoginData = serde_json::from_value(data).map_err(|source| Error::Decode {
            path: "/account/login".into(),
            source,
        })?;
        Ok(Session::new(d.access_token, d.user_id))
    }

    /// The `data` of the login reply, whether it holds a token or a two-factor challenge.
    pub(crate) async fn login_raw(
        &self,
        email: &str,
        password: &str,
        method: LoginMethod,
    ) -> Result<serde_json::Value> {
        let body = login_body(email, password, method)?;
        self.post_public("/account/login", &body).await
    }

    /// Log in and keep the refresh cookies COROS sets when asked to remember the login
    /// (`rmbm: 1`). Use [`Coros::refresh`](crate::Coros::refresh) with the result.
    pub(crate) async fn login_remembered(
        &self,
        email: &str,
        password: &str,
        method: LoginMethod,
    ) -> Result<Session> {
        let mut body = login_body(email, password, method)?;
        body["rmbm"] = serde_json::json!(1);
        let (data, cookies) = self.post_public_cookies("/account/login", &body).await?;
        if data.get("accessToken").is_none() && data.get("loginTicket").is_some() {
            return Err(Error::TwoFactorRequired);
        }
        let d: LoginData = serde_json::from_value(data).map_err(|source| Error::Decode {
            path: "/account/login".into(),
            source,
        })?;
        let mut s = Session::new(d.access_token, d.user_id);
        if !cookies.is_empty() {
            s.refresh_cookies = Some(crate::http::cookie_header(&cookies));
        }
        Ok(s)
    }
}

fn login_body(email: &str, password: &str, method: LoginMethod) -> Result<serde_json::Value> {
    {
        if email.is_empty() || password.is_empty() {
            return Err(Error::InvalidInput(
                "email and password are required".into(),
            ));
        }
        let digest = md5_hex(password);
        let mut body = serde_json::json!({"account": email, "accountType": 2});
        match method {
            LoginMethod::Md5 => body["pwd"] = serde_json::json!(digest),
            LoginMethod::Bcrypt => {
                let (p1, p2) = login_secret(&digest)?;
                body["p1"] = serde_json::json!(p1);
                body["p2"] = serde_json::json!(p2);
            }
        }
        Ok(body)
    }
}

/// `p1` = bcrypt (cost 10) of the MD5 hex digest with a fresh salt; `p2` = that salt as `$2b$10$<22 chars>`.
fn login_secret(md5_hex: &str) -> Result<(String, String)> {
    let parts =
        bcrypt::hash_with_result(md5_hex, 10).map_err(|e| Error::InvalidInput(e.to_string()))?;
    let p1 = parts.format_for_version(bcrypt::Version::TwoB);
    let p2 = format!("$2b$10${}", parts.get_salt());
    Ok((p1, p2))
}

#[cfg(test)]
mod tests {
    use super::md5_hex;
    #[test]
    fn md5_known_vectors() {
        assert_eq!(md5_hex(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
    }
}
