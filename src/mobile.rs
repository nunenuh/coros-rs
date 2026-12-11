//! The COROS phone-app API: its own host, login and token. Used for sleep stages,
//! which the Training Hub web API does not return.
//!
//! The login scheme (AES-128-CBC of the account and the MD5 of the password, keyed by a
//! per-request `appKey`) and the request shapes come from the open-source `coros-mcp`
//! project and were checked on a real US account.

use crate::{Error, Result};
use aes::cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use url::Url;

const IV: &[u8; 16] = b"weloop3_2015_03#";

/// Encrypt `plain` for the mobile login: XOR with the key bytes (repeating), then
/// AES-128-CBC with PKCS7 padding, then base64. `key` must be 16 ASCII bytes.
pub(crate) fn encrypt(plain: &str, key: &str) -> Result<String> {
    let k: [u8; 16] = key
        .as_bytes()
        .try_into()
        .map_err(|_| Error::InvalidInput("appKey must be 16 bytes".into()))?;
    let xored: Vec<u8> = plain
        .bytes()
        .enumerate()
        .map(|(i, b)| b ^ k[i % 16])
        .collect();
    let ct = cbc::Encryptor::<aes::Aes128>::new(&k.into(), IV.into())
        .encrypt_padded_vec_mut::<Pkcs7>(&xored);
    Ok(base64::engine::general_purpose::STANDARD.encode(ct))
}

/// A fresh 16-digit key. COROS takes whatever the client picks, so it only needs to vary.
fn app_key() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let h = Sha256::digest(nanos.to_le_bytes());
    let n = u64::from_le_bytes(h[..8].try_into().expect("8 bytes")) % 9_000_000_000_000_000;
    (n + 1_000_000_000_000_000).to_string()
}

/// The login request body for `email` and `password`.
pub(crate) fn login_body(email: &str, password: &str) -> Result<Value> {
    let key = app_key();
    let md5 = {
        use md5::{Digest as _, Md5};
        let mut h = Md5::new();
        h.update(password.as_bytes());
        h.finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    Ok(json!({
        "account": format!("{}\n", encrypt(email, &key)?),
        "accountType": 2,
        "appKey": key,
        "clientType": 1,
        "hasHrCalibrated": 0,
        "kbValidity": 0,
        "pwd": format!("{}\n", encrypt(&md5, &key)?),
        "region": "310|Etc/UTC|US",
        "skipValidation": false,
    }))
}

/// The headers the phone app sends.
pub(crate) fn yfheader() -> String {
    json!({
        "appVersion": 1125917087236096u64,
        "clientType": 1,
        "language": "en-US",
        "mobileName": "sdk_gphone64_arm64,google,Google",
        "releaseType": 1,
        "systemVersion": "13",
        "timezone": 4,
        "versionCode": "404080400",
    })
    .to_string()
}

/// The mobile host for a web base URL. Unknown bases (tests) are used as they are.
pub(crate) fn mobile_base(web: &Url) -> Url {
    let host = match web.host_str() {
        Some("teamapi.coros.com") => "https://api.coros.com",
        Some("teameuapi.coros.com") => "https://apieu.coros.com",
        Some("teamcnapi.coros.com") => "https://apicn.coros.com",
        _ => return web.clone(),
    };
    Url::parse(host).expect("static url")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_matches_an_independent_implementation() {
        assert_eq!(
            encrypt("a@b.c", "1234567890123456").unwrap(),
            "h3sPgMvzNRUCjFJttaivAQ=="
        );
        assert_eq!(
            encrypt("0123456789abcdef0123456789abcdef", "1234567890123456").unwrap(),
            "AQpO/7P0thCFoiBmzeajimwc6tXs9Kjah9Gb8LQ/wY/vpgIdr5YuRFb3tjksZbSy"
        );
    }

    #[test]
    fn key_length_is_checked() {
        assert!(encrypt("x", "short").is_err());
    }

    #[test]
    fn app_key_is_sixteen_digits() {
        let k = app_key();
        assert_eq!(k.len(), 16);
        assert!(k.bytes().all(|b| b.is_ascii_digit()));
    }

    #[test]
    fn hosts_follow_the_region() {
        let m = |s: &str| mobile_base(&Url::parse(s).unwrap()).to_string();
        assert_eq!(m("https://teamapi.coros.com"), "https://api.coros.com/");
        assert_eq!(m("https://teameuapi.coros.com"), "https://apieu.coros.com/");
        assert_eq!(m("https://teamcnapi.coros.com"), "https://apicn.coros.com/");
        assert_eq!(m("http://127.0.0.1:9/"), "http://127.0.0.1:9/");
    }
}
