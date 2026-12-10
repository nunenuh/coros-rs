//! HTTP client and the COROS response envelope.

use crate::{Error, Result};
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

const BODY_CUT: usize = 2048;

/// Low-level client. Public only for tests; use the facade instead.
#[doc(hidden)]
#[derive(Clone)]
pub struct Http {
    client: reqwest::Client,
    base: Url,
}

impl Http {
    /// Build a client for a base URL.
    pub fn new(base: Url) -> Self {
        Self {
            client: reqwest::Client::new(),
            base,
        }
    }

    /// GET a path and decode `data` from the envelope.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        token: Option<&str>,
    ) -> Result<T> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let mut req = self.client.get(url).query(query);
        if let Some(t) = token {
            req = req.header("accessToken", t);
        }
        decode(path, req.send().await?).await
    }
}

async fn decode<T: DeserializeOwned>(path: &str, resp: reqwest::Response) -> Result<T> {
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        let mut body = text;
        body.truncate(floor_boundary(&body, BODY_CUT));
        return Err(Error::Status {
            status: status.as_u16(),
            body,
        });
    }
    let decode_err = |source| Error::Decode {
        path: path.to_string(),
        source,
    };
    let v: Value = serde_json::from_str(&text).map_err(decode_err)?;
    let code = match v.get("result") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    match code.as_str() {
        "0000" | "1000" => {
            let data = v.get("data").cloned().unwrap_or(Value::Null);
            serde_json::from_value(data).map_err(decode_err)
        }
        "1019" => Err(Error::TokenInvalid),
        "1030" => Err(Error::BadCredentials),
        _ => Err(Error::Api {
            code,
            message: v
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        }),
    }
}

fn floor_boundary(s: &str, max: usize) -> usize {
    let mut i = max.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}
