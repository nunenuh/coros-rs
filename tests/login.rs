//! Tests for login.
use coros::{Error, Http, LoginMethod, Session};
use serde::Deserialize;
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const HUNTER2_MD5: &str = "2ab96390c7dbe3439de74d0c9b0b1767";

fn ok(v: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(v)
}

#[tokio::test]
async fn good_login_sends_md5_and_returns_session() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .and(body_partial_json(
            json!({"account":"a@b.c","accountType":2,"pwd":HUNTER2_MD5}),
        ))
        .respond_with(ok(
            json!({"result":"0000","data":{"accessToken":"tok","userId":"u1"}}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    let s = http
        .login_with("a@b.c", "hunter2", LoginMethod::Md5)
        .await
        .unwrap();
    assert_eq!(s.user_id(), "u1");
    assert_eq!(s.access_token(), "tok");
}

#[tokio::test]
async fn numeric_user_id_is_accepted() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok(
            json!({"result":"0000","data":{"accessToken":"t","userId":12345}}),
        ))
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    assert_eq!(http.login("a", "b").await.unwrap().user_id(), "12345");
}

#[tokio::test]
async fn wrong_password_is_bad_credentials() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok(json!({"result":"1030"})))
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    let e = http.login("a", "b").await.unwrap_err();
    assert!(matches!(e, Error::BadCredentials));
}

#[tokio::test]
async fn empty_input_makes_no_request() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok(json!({})))
        .expect(0)
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    assert!(matches!(
        http.login("", "x").await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        http.login("x", "").await.unwrap_err(),
        Error::InvalidInput(_)
    ));
}

#[test]
fn debug_hides_token() {
    let s = Session::new("SECRET-TOKEN", "u1");
    let d = format!("{s:?}");
    assert!(!d.contains("SECRET-TOKEN"), "{d}");
    assert!(d.contains("u1"));
}

#[tokio::test]
async fn errors_do_not_contain_password() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok(json!({"result":"1030"})))
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    let e = http
        .login("a", "hunter2-plain")
        .await
        .unwrap_err()
        .to_string();
    assert!(!e.contains("hunter2") && !e.contains(HUNTER2_MD5));
}

#[derive(Deserialize)]
struct Empty {}

#[tokio::test]
async fn later_calls_send_token_and_yfheader() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header("accessToken", "tok"))
        .and(header("yfheader", r#"{"userId":"u1"}"#))
        .respond_with(ok(json!({"result":"0000","data":{}})))
        .expect(1)
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    http.get_json::<Empty>("/x", &[], Some(&Session::new("tok", "u1")))
        .await
        .unwrap();
}

mod bcrypt_login {
    use super::*;
    use md5::{Digest, Md5};
    use std::sync::{Arc, Mutex};
    use wiremock::{Request, Respond};

    fn md5_hex(s: &str) -> String {
        Md5::digest(s.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Behaves like the real server: recomputes bcrypt(md5(password), p2) and compares it with p1.
    struct Server {
        password: &'static str,
        bodies: Arc<Mutex<Vec<serde_json::Value>>>,
    }
    impl Respond for Server {
        fn respond(&self, r: &Request) -> ResponseTemplate {
            let b: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
            self.bodies.lock().unwrap().push(b.clone());
            let ok = match (b["p1"].as_str(), b["p2"].as_str()) {
                (Some(p1), Some(p2)) if b.get("pwd").is_none() => {
                    p2.len() == 29
                        && p1.starts_with(p2)
                        && bcrypt::verify(md5_hex(self.password), p1).unwrap_or(false)
                }
                _ => false,
            };
            if ok {
                ResponseTemplate::new(200).set_body_json(
                    json!({"result":"0000","data":{"accessToken":"tok","userId":"u1"}}),
                )
            } else {
                ResponseTemplate::new(200).set_body_json(json!({"result":"1030"}))
            }
        }
    }

    async fn setup(
        password: &'static str,
    ) -> (MockServer, Arc<Mutex<Vec<serde_json::Value>>>, Http) {
        let s = MockServer::start().await;
        let bodies = Arc::new(Mutex::new(Vec::new()));
        Mock::given(method("POST"))
            .and(path("/account/login"))
            .respond_with(Server {
                password,
                bodies: bodies.clone(),
            })
            .mount(&s)
            .await;
        let http = Http::new(s.uri().parse().unwrap());
        (s, bodies, http)
    }

    #[tokio::test]
    async fn default_login_sends_p1_p2_and_no_pwd_and_the_server_accepts_it() {
        let (_s, bodies, http) = setup("hunter2").await;
        let session = http.login("a@b.c", "hunter2").await.unwrap();
        assert_eq!(session.access_token(), "tok");
        let b = bodies.lock().unwrap()[0].clone();
        assert_eq!(b["account"], "a@b.c");
        assert_eq!(b["accountType"], 2);
        assert!(b.get("pwd").is_none(), "no raw digest: {b}");
        assert!(b.get("rmbm").is_none());
        let p2 = b["p2"].as_str().unwrap();
        assert_eq!(p2.len(), 29);
        assert!(
            p2.starts_with("$2b$10$") || p2.starts_with("$2a$10$"),
            "{p2}"
        );
        assert!(
            b["p1"].as_str().unwrap().starts_with(p2),
            "p2 is the salt prefix of p1"
        );
    }

    #[tokio::test]
    async fn the_hash_is_of_the_md5_hex_not_the_plain_password() {
        let (_s, bodies, http) = setup("hunter2").await;
        http.login("a", "hunter2").await.unwrap();
        let p1 = bodies.lock().unwrap()[0]["p1"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(bcrypt::verify(HUNTER2_MD5, &p1).unwrap());
        assert!(!bcrypt::verify("hunter2", &p1).unwrap());
    }

    #[tokio::test]
    async fn every_login_uses_a_fresh_salt() {
        let (_s, bodies, http) = setup("hunter2").await;
        http.login("a", "hunter2").await.unwrap();
        http.login("a", "hunter2").await.unwrap();
        let b = bodies.lock().unwrap();
        assert_ne!(b[0]["p2"], b[1]["p2"]);
    }

    #[tokio::test]
    async fn wrong_password_is_one_request_and_bad_credentials() {
        let (s, _b, http) = setup("hunter2").await;
        let e = http.login("a", "wrong").await.unwrap_err();
        assert!(matches!(e, Error::BadCredentials));
        assert_eq!(
            s.received_requests().await.unwrap().len(),
            1,
            "no automatic second attempt"
        );
    }

    #[tokio::test]
    async fn the_login_request_carries_the_language_header() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(header("yfheader", r#"{"language":"en-US"}"#))
            .respond_with(ok(
                json!({"result":"0000","data":{"accessToken":"t","userId":"u"}}),
            ))
            .expect(1)
            .mount(&s)
            .await;
        Http::new(s.uri().parse().unwrap())
            .login("a", "b")
            .await
            .unwrap();
    }

    #[test]
    fn a_published_bcrypt_vector_verifies() {
        // From the crypt_blowfish (OpenWall) test suite.
        assert!(bcrypt::verify(
            "U*U",
            "$2a$05$CCCCCCCCCCCCCCCCCCCCC.E5YPO9kmyuRGyh0XouQYb4YMJKvyOeW"
        )
        .unwrap());
    }

    #[tokio::test]
    async fn two_factor_challenge_is_its_own_error_not_a_decode_error() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ok(json!({"result":"0000","data":{"loginTicket":"tk","appKey":"k","account":"x","accountType2fa":1,"regionId":1}})))
            .mount(&s)
            .await;
        let e = Http::new(s.uri().parse().unwrap())
            .login("a", "b")
            .await
            .unwrap_err();
        assert!(matches!(e, Error::TwoFactorRequired), "{e:?}");
    }

    #[tokio::test]
    async fn relogin_after_1019_uses_the_same_method() {
        use coros::Coros;
        for (method_, field) in [(LoginMethod::Md5, "pwd"), (LoginMethod::Bcrypt, "p1")] {
            let s = MockServer::start().await;
            let bodies = Arc::new(Mutex::new(Vec::new()));
            struct Any(Arc<Mutex<Vec<serde_json::Value>>>);
            impl Respond for Any {
                fn respond(&self, r: &Request) -> ResponseTemplate {
                    self.0
                        .lock()
                        .unwrap()
                        .push(serde_json::from_slice(&r.body).unwrap());
                    ResponseTemplate::new(200).set_body_json(
                        json!({"result":"0000","data":{"accessToken":"fresh","userId":"u"}}),
                    )
                }
            }
            Mock::given(method("POST"))
                .and(path("/account/login"))
                .respond_with(Any(bodies.clone()))
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(header("accessToken", "old"))
                .respond_with(ok(json!({"result":"1019"})))
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(header("accessToken", "fresh"))
                .respond_with(ok(json!({"result":"0000","data":{}})))
                .mount(&s)
                .await;
            let c = Coros::builder()
                .region(coros::Region::Custom(s.uri().parse().unwrap()))
                .credentials("a", "pw")
                .login_method(method_)
                .session(Session::new("old", "u"))
                .build()
                .unwrap();
            c.get_json::<serde_json::Value>("/x", &[]).await.unwrap();
            let b = bodies.lock().unwrap();
            assert_eq!(b.len(), 1);
            assert!(b[0].get(field).is_some(), "{method_:?}: {}", b[0]);
        }
    }

    #[tokio::test]
    async fn a_reply_with_both_a_token_and_a_ticket_is_a_normal_login() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ok(
                json!({"result":"0000","data":{"accessToken":"t","userId":"u","loginTicket":"x"}}),
            ))
            .mount(&s)
            .await;
        assert!(Http::new(s.uri().parse().unwrap())
            .login("a", "b")
            .await
            .is_ok());
    }
}
