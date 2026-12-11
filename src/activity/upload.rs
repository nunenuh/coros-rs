//! Upload a FIT file. This call changes the user's account.

use super::s3::{authorization, hex, sha256_hex, store_zip, Signing};
use crate::{Coros, Error, Result};
use base64::Engine;
use md5::{Digest, Md5};
use serde_json::{json, Value};
use std::path::Path;
use url::Url;

/// Largest file accepted, in bytes.
pub const MAX_FIT_BYTES: usize = 25 * 1024 * 1024;

/// A FIT file starts with a header (12 or 14 bytes) that has ".FIT" at bytes 8..12.
fn is_fit(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && (bytes[0] == 12 || bytes[0] == 14) && &bytes[8..12] == b".FIT"
}

struct Sts {
    bucket: String,
    region: String,
    access_key_id: String,
    secret_access_key: String,
    session_token: String,
}

/// The STS reply holds base64 JSON, followed by a few extra characters after the padding.
fn decode_sts(data: &Value) -> Result<Sts> {
    let bad = |m: &str| Error::Api {
        code: "sts".into(),
        message: m.into(),
    };
    let cr = data
        .get("credentials")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("no credentials"))?;
    let end = cr.rfind('=').map_or(cr.len(), |i| i + 1);
    let raw = base64::engine::general_purpose::STANDARD
        .decode(&cr[..end])
        .map_err(|_| bad("credentials are not base64"))?;
    let j: Value = serde_json::from_slice(&raw).map_err(|_| bad("credentials are not JSON"))?;
    let get = |k: &str| {
        j.get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .ok_or_else(|| bad(&format!("credentials miss {k}")))
    };
    Ok(Sts {
        bucket: get("Bucket")?,
        region: get("Region")?,
        access_key_id: get("AccessKeyId")?,
        secret_access_key: get("SecretAccessKey")?,
        session_token: get("SessionToken")?,
    })
}

impl Coros {
    /// Where the Training Hub web proxy (STS credentials) lives for this client.
    fn sts_base(&self) -> Result<Url> {
        let base = self.http().base();
        match base.host_str() {
            Some("teamapi.coros.com") => Ok(Url::parse("https://training.coros.com").expect("url")),
            Some("teameuapi.coros.com" | "teamcnapi.coros.com") => Err(Error::InvalidInput(
                "upload is only worked out for the US region".into(),
            )),
            _ => Ok(base.clone()),
        }
    }

    /// Upload FIT bytes. Returns the import reply's data (it holds an `importId`).
    ///
    /// Flow taken from a reference client and a captured STS request: STS credentials from the
    /// Training Hub web proxy, a stored zip `<md5>/<file>` PUT to S3 with an AWS SigV4
    /// signature, then `POST /activity/fit/import` with a `jsonParameter` form field.
    /// The bytes must start with a FIT header and be at most [`MAX_FIT_BYTES`].
    pub async fn upload_fit(&self, file_name: &str, bytes: Vec<u8>) -> Result<Value> {
        if !is_fit(&bytes) {
            return Err(Error::InvalidInput(
                "not a FIT file (missing .FIT header)".into(),
            ));
        }
        if bytes.len() > MAX_FIT_BYTES {
            return Err(Error::InvalidInput(format!(
                "file is larger than {MAX_FIT_BYTES} bytes"
            )));
        }
        if file_name.is_empty()
            || !file_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        {
            return Err(Error::InvalidInput(
                "file name may only hold letters, digits, '.', '_' and '-'".into(),
            ));
        }
        let user_id = self
            .session()
            .map(|s| s.user_id().to_string())
            .ok_or(Error::TokenInvalid)?;
        let md5 = hex(&Md5::digest(&bytes));
        let sts = decode_sts(&self.sts(&self.sts_base()?).await?)?;

        let zip = store_zip(&format!("{md5}/{file_name}"), &bytes);
        let object = format!("fit_zip/{user_id}/{md5}.zip");
        let (url, host) = match self.http().s3_override() {
            Some(o) => {
                let u = o
                    .join(&object)
                    .map_err(|e| Error::InvalidInput(e.to_string()))?;
                let h = match u.port() {
                    Some(p) => format!("{}:{p}", u.host_str().unwrap_or_default()),
                    None => u.host_str().unwrap_or_default().to_string(),
                };
                (u, h)
            }
            None => {
                let h = format!("{}.s3.{}.amazonaws.com", sts.bucket, sts.region);
                (
                    Url::parse(&format!("https://{h}/{object}"))
                        .map_err(|e| Error::InvalidInput(e.to_string()))?,
                    h,
                )
            }
        };
        let payload_hash = sha256_hex(&zip);
        let amz_date = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let auth = authorization(&Signing {
            method: "PUT",
            path: url.path(),
            headers: &[
                ("host", &host),
                ("x-amz-content-sha256", &payload_hash),
                ("x-amz-date", &amz_date),
                ("x-amz-security-token", &sts.session_token),
            ],
            payload_hash: &payload_hash,
            region: &sts.region,
            service: "s3",
            access_key_id: &sts.access_key_id,
            secret_access_key: &sts.secret_access_key,
            amz_date: &amz_date,
        });
        let size = zip.len();
        self.http()
            .put_bytes(
                url,
                &[
                    ("x-amz-content-sha256".into(), payload_hash),
                    ("x-amz-date".into(), amz_date),
                    ("x-amz-security-token".into(), sts.session_token.clone()),
                    ("authorization".into(), auth),
                    ("content-type".into(), "application/octet-stream".into()),
                ],
                zip,
            )
            .await?;

        let body = json!({
            "source": 1,
            "timezone": local_timezone(),
            "bucket": sts.bucket,
            "md5": md5,
            "size": size,
            "object": object,
            "serviceName": "aws",
            "oriFileName": file_name,
        });
        self.post_form_text("/activity/fit/import", "jsonParameter", body.to_string())
            .await
    }

    /// Upload a FIT file from disk.
    pub async fn upload_fit_file(&self, path: impl AsRef<Path>) -> Result<Value> {
        let path = path.as_ref();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::InvalidInput("path has no usable file name".into()))?;
        if std::fs::metadata(path)?.len() > MAX_FIT_BYTES as u64 {
            return Err(Error::InvalidInput(format!(
                "file is larger than {MAX_FIT_BYTES} bytes"
            )));
        }
        let bytes = std::fs::read(path)?;
        self.upload_fit(name, bytes).await
    }
}

/// The local UTC offset in quarter hours, the unit the COROS import expects
/// (UTC+8 is 32), as the web client sends it.
fn local_timezone() -> i32 {
    use chrono::Offset;
    chrono::Local::now().offset().fix().local_minus_utc() / 900
}
