//! HTTP client and the COROS response envelope.

use crate::{Error, Result};
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

const BODY_CUT: usize = 2048;

/// Largest JSON reply accepted from the API, in bytes.
pub const MAX_API_BYTES: usize = 16 * 1024 * 1024;
/// Largest activity file accepted by `download`, in bytes.
pub const MAX_DOWNLOAD_BYTES: usize = 512 * 1024 * 1024;

/// Read a body, stopping with `TooLarge` once it passes `limit`.
pub(crate) async fn read_capped(mut resp: reqwest::Response, limit: usize) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if out.len() + chunk.len() > limit {
            return Err(Error::TooLarge { limit });
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Low-level client. Public only for tests; use the facade instead.
#[doc(hidden)]
#[derive(Clone)]
pub struct Http {
    client: reqwest::Client,
    base: Url,
    s3_override: Option<Url>,
}

impl Http {
    /// The base URL requests go to.
    pub(crate) fn base(&self) -> &Url {
        &self.base
    }

    /// Build a client for a base URL.
    pub fn new(base: Url) -> Self {
        Self {
            client: reqwest::Client::new(),
            base,
            s3_override: None,
        }
    }

    /// Build with a preconfigured reqwest client (timeouts, user agent).
    pub fn with_client(base: Url, client: reqwest::Client) -> Self {
        Self {
            client,
            base,
            s3_override: None,
        }
    }

    /// Send S3 uploads to this base instead of AWS (tests only).
    pub(crate) fn with_s3_override(mut self, url: Option<Url>) -> Self {
        self.s3_override = url;
        self
    }

    pub(crate) fn s3_override(&self) -> Option<&Url> {
        self.s3_override.as_ref()
    }

    /// GET a path and decode `data` from the envelope.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        auth: Option<&crate::Session>,
    ) -> Result<T> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let req = self.client.get(url).query(query);
        decode(path, authed(req, auth).send().await?).await
    }

    /// Resolve an absolute or relative URL; refuses plain http except localhost.
    pub(crate) fn resolve(&self, s: &str) -> Result<Url> {
        let u = match Url::parse(s) {
            Ok(u) => u,
            Err(_) => self
                .base
                .join(s)
                .map_err(|e| Error::InvalidInput(e.to_string()))?,
        };
        if !crate::region::url_allowed(&u) {
            return Err(Error::InvalidInput(format!(
                "refusing to fetch {u}: not https"
            )));
        }
        if is_private_host(&u) {
            return Err(Error::InvalidInput(format!(
                "refusing to fetch {u}: private or link-local address"
            )));
        }
        Ok(u)
    }

    /// GET a URL without any COROS credentials; non-2xx is an error.
    pub(crate) async fn fetch(&self, url: &Url) -> Result<reqwest::Response> {
        let resp = self.client.get(url.clone()).send().await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let mut body = resp.text().await.unwrap_or_default();
        body.truncate(floor_boundary(&body, BODY_CUT));
        Err(Error::Status {
            status: status.as_u16(),
            body,
        })
    }

    /// POST with query parameters and an empty body.
    pub async fn post_query<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        auth: Option<&crate::Session>,
    ) -> Result<T> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        decode(
            path,
            authed(self.client.post(url).query(query), auth)
                .send()
                .await?,
        )
        .await
    }

    /// POST a multipart form with several text fields.
    pub(crate) async fn post_form_fields<T: DeserializeOwned>(
        &self,
        path: &str,
        fields: Vec<(String, String)>,
        auth: Option<&crate::Session>,
    ) -> Result<T> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let mut form = reqwest::multipart::Form::new();
        for (k, v) in fields {
            form = form.text(k, v);
        }
        decode(
            path,
            authed(self.client.post(url).multipart(form), auth)
                .send()
                .await?,
        )
        .await
    }

    /// POST a multipart form with one text field.
    pub(crate) async fn post_form_text<T: DeserializeOwned>(
        &self,
        path: &str,
        field: &str,
        text: String,
        auth: Option<&crate::Session>,
    ) -> Result<T> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let form = reqwest::multipart::Form::new().text(field.to_string(), text);
        decode(
            path,
            authed(self.client.post(url).multipart(form), auth)
                .send()
                .await?,
        )
        .await
    }

    /// GET the Training Hub web proxy's STS credentials. Its envelope is
    /// `{code, msg, data}` (code 200 is success) and it wants cookies, not headers.
    pub(crate) async fn sts(&self, base: &Url, auth: &crate::Session) -> Result<Value> {
        let url = base
            .join("api/proxy/oss/sts")
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let csrf = "coros-rs-csrf-token-0001";
        let resp = self
            .client
            .get(url)
            .header(
                "cookie",
                format!(
                    "CPL-coros-token={}; CPL-coros-region=1; csrfToken={csrf}",
                    auth.access_token()
                ),
            )
            .header("x-csrf-token", csrf)
            .send()
            .await?;
        let status = resp.status();
        let text = String::from_utf8_lossy(&read_capped(resp, MAX_API_BYTES).await?).into_owned();
        if !status.is_success() {
            let mut body = text;
            body.truncate(floor_boundary(&body, BODY_CUT));
            return Err(Error::Status {
                status: status.as_u16(),
                body,
            });
        }
        let v: Value = serde_json::from_str(&text).map_err(|source| Error::Decode {
            path: "/api/proxy/oss/sts".into(),
            source,
        })?;
        match v.get("code").and_then(Value::as_i64) {
            Some(200) => Ok(v.get("data").cloned().unwrap_or(Value::Null)),
            Some(401) => Err(Error::TokenInvalid),
            _ => Err(api_error(
                v.get("code")
                    .map(std::string::ToString::to_string)
                    .unwrap_or_default(),
                v.get("msg").and_then(Value::as_str).unwrap_or("sts failed"),
                "/api/proxy/oss/sts",
            )),
        }
    }

    /// PUT bytes to a URL with the given headers; non-2xx is an error. No COROS credentials.
    pub(crate) async fn put_bytes(
        &self,
        url: Url,
        headers: &[(String, String)],
        body: Vec<u8>,
    ) -> Result<()> {
        let mut req = self.client.put(url);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        let resp = req.body(body).send().await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }
        let mut body = resp.text().await.unwrap_or_default();
        body.truncate(floor_boundary(&body, BODY_CUT));
        Err(Error::Status {
            status: status.as_u16(),
            body,
        })
    }

    /// The same client against another host (used when a challenge names another region).
    #[cfg(feature = "experimental")]
    pub(crate) fn with_base(&self, base: Url) -> Http {
        Http {
            client: self.client.clone(),
            base,
            s3_override: self.s3_override.clone(),
        }
    }

    /// POST to a pre-login path with the language header the web client sends; returns the `data` value.
    pub(crate) async fn post_public(&self, path: &str, body: &Value) -> Result<Value> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let req = self
            .client
            .post(url)
            .header(
                "YFHeader",
                serde_json::json!({"language": "en-US"}).to_string(),
            )
            .json(body);
        decode(path, req.send().await?).await
    }

    /// Like [`Http::post_public`], also returning the cookies the reply set (name and value,
    /// empty values dropped, later ones replacing earlier ones).
    pub(crate) async fn post_public_cookies(
        &self,
        path: &str,
        body: &Value,
    ) -> Result<(Value, Vec<(String, String)>)> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let resp = self
            .client
            .post(url)
            .header(
                "YFHeader",
                serde_json::json!({"language": "en-US"}).to_string(),
            )
            .json(body)
            .send()
            .await?;
        let cookies = cookies_of(resp.headers(), &[]);
        Ok((decode(path, resp).await?, cookies))
    }

    /// `POST /account/refresh` with only the refresh cookies (the web app sends no token).
    /// Returns the new token and the cookies, which rotate on every call.
    pub(crate) async fn refresh_token(
        &self,
        cookie_header: &str,
    ) -> Result<(String, Vec<(String, String)>)> {
        let url = self
            .base
            .join("account/refresh")
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let resp = self
            .client
            .post(url)
            .header("cookie", cookie_header)
            .send()
            .await?;
        let old = parse_cookie_header(cookie_header);
        let cookies = cookies_of(resp.headers(), &old);
        let data: Value = decode("/account/refresh", resp).await?;
        let token = data
            .get("accessToken")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| Error::Api {
                code: "no-token".into(),
                message: "refresh returned no token".into(),
            })?;
        Ok((token.to_string(), cookies))
    }

    /// POST to the phone-app API (its own host) and return the envelope's `data`.
    /// Sends the app's headers; `token` goes in the `accesstoken` header.
    pub(crate) async fn mobile_post(
        &self,
        path: &str,
        token: Option<&str>,
        body: &Value,
    ) -> Result<Value> {
        let url = crate::mobile::mobile_base(&self.base)
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let mut req = self
            .client
            .post(url)
            .header("user-agent", "okhttp/4.12.0")
            .header("yfheader", crate::mobile::yfheader())
            .header(
                "request-time",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis())
                    .to_string(),
            )
            .json(body);
        if let Some(t) = token {
            req = req.header("accesstoken", t);
        }
        decode(path, req.send().await?).await
    }

    /// POST a JSON body with query parameters and decode `data` from the envelope.
    pub(crate) async fn post_json_query<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        body: &Value,
        auth: Option<&crate::Session>,
    ) -> Result<T> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        decode(
            path,
            authed(self.client.post(url).query(query).json(body), auth)
                .send()
                .await?,
        )
        .await
    }

    /// POST a JSON body and decode `data` from the envelope.
    pub async fn post_json<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &Value,
        auth: Option<&crate::Session>,
    ) -> Result<T> {
        let url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        decode(
            path,
            authed(self.client.post(url).json(body), auth)
                .send()
                .await?,
        )
        .await
    }
}

fn authed(req: reqwest::RequestBuilder, auth: Option<&crate::Session>) -> reqwest::RequestBuilder {
    match auth {
        Some(a) => req.header("accessToken", a.access_token()).header(
            "yfheader",
            serde_json::json!({"userId": a.user_id()}).to_string(),
        ),
        None => req,
    }
}

async fn decode<T: DeserializeOwned>(path: &str, resp: reqwest::Response) -> Result<T> {
    let status = resp.status();
    let text = String::from_utf8_lossy(&read_capped(resp, MAX_API_BYTES).await?).into_owned();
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
        _ => {
            let message = v.get("message").and_then(Value::as_str);
            Err(api_error(code, message.unwrap_or_default(), path))
        }
    }
}

/// An [`Error::Api`] whose message ends with the endpoint path, so a log line says which call failed.
/// `path` is the endpoint only: query values are passed separately and never reach it.
fn api_error(code: String, message: &str, path: &str) -> Error {
    let at = format!("(/{})", path.trim_start_matches('/'));
    let message = if message.is_empty() {
        at
    } else {
        format!("{message} {at}")
    };
    Error::Api { code, message }
}

fn floor_boundary(s: &str, max: usize) -> usize {
    let mut i = max.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// True for IP-literal hosts in private, link-local, unspecified or unique-local ranges.
/// IPv4 loopback stays allowed so tests can use a local fake server.
fn is_private_host(u: &Url) -> bool {
    match u.host() {
        Some(url::Host::Ipv4(ip)) => {
            ip.is_private() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast()
        }
        Some(url::Host::Ipv6(ip)) => {
            ip.is_unspecified()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
                || ip.is_loopback()
        }
        _ => false,
    }
}

/// `name=value` pairs set by a reply, merged over `old`; an empty value removes the cookie.
fn cookies_of(
    headers: &reqwest::header::HeaderMap,
    old: &[(String, String)],
) -> Vec<(String, String)> {
    let mut jar: Vec<(String, String)> = old.to_vec();
    for v in headers.get_all(reqwest::header::SET_COOKIE) {
        let Ok(text) = v.to_str() else { continue };
        let Some((name, value)) = text.split(';').next().unwrap_or("").split_once('=') else {
            continue;
        };
        jar.retain(|(n, _)| n != name.trim());
        if !value.is_empty() {
            jar.push((name.trim().to_string(), value.to_string()));
        }
    }
    jar
}

fn parse_cookie_header(h: &str) -> Vec<(String, String)> {
    h.split("; ")
        .filter_map(|c| c.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// A `Cookie` header value from pairs.
pub(crate) fn cookie_header(jar: &[(String, String)]) -> String {
    jar.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}
