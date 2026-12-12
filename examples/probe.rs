//! Read-only probe against a real COROS account.
//!
//! Needs `COROS_EMAIL`, `COROS_PASSWORD` and optionally `COROS_REGION` (us/eu/cn) in the
//! environment or a gitignored `.env`. Prints only status, counts and key names: never values.
//! In `.env`, single-quote the password: an unquoted `$` is read as a variable.

use coros::{Coros, Error, Region};
use serde_json::Value;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    let (email, password, region) = match read_env(|k| std::env::var(k).ok()) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let region: Region = region.parse().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    let c = match Coros::builder()
        .region(region)
        .login(&email, &password)
        .await
    {
        Ok(c) => {
            println!("login: ok");
            c
        }
        Err(e) => {
            println!("login: FAILED ({e})");
            if matches!(e, Error::BadCredentials) {
                eprintln!("If the password has a `$`, put it in single quotes in .env.");
            }
            std::process::exit(1);
        }
    };
    let calls: [(&str, Vec<(&str, String)>); 4] = [
        ("/account/query", vec![]),
        (
            "/activity/query",
            vec![("pageNumber", "1".into()), ("size", "1".into())],
        ),
        ("/dashboard/query", vec![]),
        ("/analyse/query", vec![]),
    ];
    for (path, query) in calls {
        match c.get_json::<Value>(path, &query).await {
            Ok(v) => println!("{path}: ok {}", describe(&v)),
            Err(e) => println!("{path}: error ({e})"),
        }
    }
}

/// Names and JSON types of keys, never values.
fn describe(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(_) => "bool".into(),
        Value::Number(_) => "number".into(),
        Value::String(_) => "string".into(),
        Value::Array(a) => {
            let first = a
                .first()
                .map(|f| format!("<{}>", describe(f)))
                .unwrap_or_default();
            format!("array[{}]{first}", a.len())
        }
        Value::Object(m) => {
            let parts: Vec<String> = m
                .iter()
                .map(|(k, v)| format!("{k}:{}", describe(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

/// Read settings through `get`; names the first missing variable.
fn read_env(get: impl Fn(&str) -> Option<String>) -> Result<(String, String, String), String> {
    let need = |k: &str| {
        get(k)
            .filter(|v| !v.is_empty())
            .ok_or(format!("{k} is not set (see README)"))
    };
    let region = get("COROS_REGION")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "us".into());
    Ok((need("COROS_EMAIL")?, need("COROS_PASSWORD")?, region))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn single_quotes_keep_a_dollar_sign_in_the_env_file() {
        let text = "COROS_PASSWORD='ab$cdEF12'\n";
        let (_, value) = dotenvy::from_read_iter(text.as_bytes())
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(value, "ab$cdEF12");
    }

    #[test]
    fn describe_shows_key_names_and_types_but_never_values() {
        let d = describe(&json!({"nickname":"SECRET-NAME","hr":170,"list":[{"c":1.5}],"n":null}));
        assert!(d.contains("nickname:string"), "{d}");
        assert!(d.contains("hr:number"), "{d}");
        assert!(d.contains("list:array[1]"), "{d}");
        assert!(d.contains("c:number"), "{d}");
        assert!(d.contains("n:null"), "{d}");
        assert!(!d.contains("SECRET-NAME") && !d.contains("170"), "{d}");
    }

    #[test]
    fn describe_handles_scalars_and_empty() {
        assert_eq!(describe(&json!(5)), "number");
        assert_eq!(describe(&json!({})), "{}");
    }

    #[test]
    fn env_missing_names_the_variable() {
        let e = read_env(|k| (k != "COROS_EMAIL").then(|| "x".to_string())).unwrap_err();
        assert!(e.contains("COROS_EMAIL"), "{e}");
        let e = read_env(|k| (k != "COROS_PASSWORD").then(|| "x".to_string())).unwrap_err();
        assert!(e.contains("COROS_PASSWORD"), "{e}");
    }

    #[test]
    fn env_region_defaults_to_us() {
        let (_, _, r) = read_env(|k| (k != "COROS_REGION").then(|| "x".to_string())).unwrap();
        assert_eq!(r, "us");
    }
}
