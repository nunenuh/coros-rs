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

impl Http {
    /// Log in with email and password (`POST /account/login`).
    pub async fn login(&self, email: &str, password: &str) -> Result<Session> {
        if email.is_empty() || password.is_empty() {
            return Err(Error::InvalidInput(
                "email and password are required".into(),
            ));
        }
        let body = serde_json::json!({
            "account": email,
            "accountType": 2,
            "pwd": md5_hex(password),
        });
        let d: LoginData = self.post_json("/account/login", &body, None).await?;
        Ok(Session::new(d.access_token, d.user_id))
    }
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
