//! Tests for session refresh.
use coros::{Coros, Error, LoginMethod, Region, Session};
use serde_json::{json, Value};
use wiremock::matchers::{body_partial_json, header, header_exists, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn builder(s: &MockServer) -> coros::CorosBuilder {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .login_method(LoginMethod::Md5)
}

fn login_ok(token: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("set-cookie", "acct_uid_1=u1; Path=/; HttpOnly")
        .append_header("set-cookie", "acct_ext_1=ext1; Path=/; HttpOnly")
        .set_body_json(json!({"result": "0000", "data": {"accessToken": token, "userId": "u1"}}))
}

fn refresh_ok(token: &str, ext: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("set-cookie", format!("acct_ext_1={ext}; Path=/; HttpOnly"))
        .set_body_json(json!({"result": "0000", "data": {"accessToken": token}}))
}

fn code(c: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result": c, "message": "x"}))
}

#[tokio::test]
async fn remember_me_sends_rmbm_and_keeps_the_cookies() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .and(body_partial_json(json!({"rmbm": 1})))
        .respond_with(login_ok("t1"))
        .expect(1)
        .mount(&s)
        .await;
    let c = builder(&s)
        .remember_me(true)
        .login("a@b.c", "pw")
        .await
        .unwrap();
    let sess = c.session().unwrap();
    assert_eq!(sess.access_token(), "t1");
    assert!(sess.can_refresh());
    assert!(
        !format!("{sess:?}").contains("ext1"),
        "cookies are hidden from Debug"
    );
}

#[tokio::test]
async fn without_remember_me_there_is_no_rmbm_and_no_cookies() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(login_ok("t1"))
        .mount(&s)
        .await;
    let c = builder(&s).login("a@b.c", "pw").await.unwrap();
    assert!(!c.session().unwrap().can_refresh());
    let reqs = s.received_requests().await.unwrap();
    let body: Value = serde_json::from_slice(&reqs[0].body).unwrap();
    assert!(body.get("rmbm").is_none());
}

#[tokio::test]
async fn refresh_sends_only_the_cookies_and_rotates_them() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(login_ok("t1"))
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/account/refresh"))
        .and(wiremock::matchers::header_regex(
            "cookie",
            "acct_ext_1=ext1",
        ))
        .respond_with(refresh_ok("t2", "ext2"))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/account/refresh"))
        .and(wiremock::matchers::header_regex(
            "cookie",
            "acct_ext_1=ext2",
        ))
        .respond_with(refresh_ok("t3", "ext3"))
        .expect(1)
        .mount(&s)
        .await;
    let c = builder(&s)
        .remember_me(true)
        .login("a@b.c", "pw")
        .await
        .unwrap();
    c.refresh().await.unwrap();
    assert_eq!(c.session().unwrap().access_token(), "t2");
    assert_eq!(c.session().unwrap().user_id(), "u1");
    c.refresh().await.unwrap();
    assert_eq!(c.session().unwrap().access_token(), "t3");
    let reqs = s.received_requests().await.unwrap();
    let refresh = reqs
        .iter()
        .find(|r| r.url.path() == "/account/refresh")
        .unwrap();
    assert!(
        refresh.headers.get("accesstoken").is_none(),
        "no token header on refresh"
    );
}

#[tokio::test]
async fn refresh_needs_cookies_and_a_session() {
    let s = MockServer::start().await;
    let c = builder(&s)
        .session(Session::new("t", "u1"))
        .build()
        .unwrap();
    assert!(matches!(c.refresh().await, Err(Error::InvalidInput(_))));
    let c = builder(&s).build().unwrap();
    assert!(matches!(c.refresh().await, Err(Error::TokenInvalid)));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn an_expired_token_is_refreshed_before_logging_in_again() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(login_ok("t1"))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/account/refresh"))
        .respond_with(refresh_ok("t2", "ext2"))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/data"))
        .and(header("accessToken", "t1"))
        .respond_with(code("1019"))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/data"))
        .and(header("accessToken", "t2"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "data": {"v": 1}})),
        )
        .expect(1)
        .mount(&s)
        .await;
    let c = builder(&s)
        .remember_me(true)
        .credentials("a@b.c", "pw")
        .login("a@b.c", "pw")
        .await
        .unwrap();
    let v: Value = c.get_json("/data", &[]).await.unwrap();
    assert_eq!(v["v"], 1);
}

#[tokio::test]
async fn a_failed_refresh_falls_back_to_a_new_login_or_reports_the_expiry() {
    for with_creds in [true, false] {
        let s = MockServer::start().await;
        let logins = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = logins.clone();
        Mock::given(method("POST"))
            .and(path("/account/login"))
            .respond_with(move |_: &Request| {
                let k = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                login_ok(&format!("t{}", k + 1))
            })
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/account/refresh"))
            .respond_with(code("5012"))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/data"))
            .and(header("accessToken", "t1"))
            .respond_with(code("1019"))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/data"))
            .and(header("accessToken", "t2"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "data": {}})),
            )
            .mount(&s)
            .await;
        // Log in once with credentials, then build the client under test from that session.
        let first = builder(&s)
            .remember_me(true)
            .login("a@b.c", "pw")
            .await
            .unwrap();
        let mut b = builder(&s)
            .remember_me(true)
            .session(first.session().unwrap());
        if with_creds {
            b = b.credentials("a@b.c", "pw");
        }
        let c = b.build().unwrap();
        let r: coros::Result<Value> = c.get_json("/data", &[]).await;
        if with_creds {
            r.unwrap();
            assert_eq!(logins.load(std::sync::atomic::Ordering::SeqCst), 2);
        } else {
            assert!(matches!(r, Err(Error::TokenInvalid)), "{r:?}");
        }
    }
}

#[tokio::test]
async fn logout_ends_the_session() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(login_ok("t1"))
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/account/logout"))
        .and(header("accessToken", "t1"))
        .and(header_exists("yfheader"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "message": "OK"})),
        )
        .expect(1)
        .mount(&s)
        .await;
    let c = builder(&s).login("a@b.c", "pw").await.unwrap();
    c.logout().await.unwrap();
    assert!(c.session().is_none());
    c.logout().await.unwrap();
}

#[tokio::test]
async fn logging_out_an_invalid_token_counts_as_logged_out() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/logout"))
        .respond_with(code("1019"))
        .mount(&s)
        .await;
    let c = builder(&s)
        .session(Session::new("dead", "u1"))
        .build()
        .unwrap();
    c.logout().await.unwrap();
    assert!(c.session().is_none());
}

#[tokio::test]
async fn other_logout_errors_keep_the_session() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/logout"))
        .respond_with(code("1001"))
        .mount(&s)
        .await;
    let c = builder(&s)
        .session(Session::new("t", "u1"))
        .build()
        .unwrap();
    assert!(matches!(c.logout().await, Err(Error::Api { .. })));
    assert!(c.session().is_some());
}

#[tokio::test]
async fn saved_sessions_keep_the_refresh_cookies() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.json");
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(login_ok("t1"))
        .mount(&s)
        .await;
    let c = builder(&s)
        .remember_me(true)
        .login("a@b.c", "pw")
        .await
        .unwrap();
    c.session().unwrap().save(&file).unwrap();
    let back = Session::load(&file).unwrap();
    assert!(back.can_refresh());
    // A session saved without cookies still loads and has none.
    let plain = Session::new("t", "u");
    plain.save(dir.path().join("p.json")).unwrap();
    assert!(!Session::load(dir.path().join("p.json"))
        .unwrap()
        .can_refresh());
    let text = std::fs::read_to_string(dir.path().join("p.json")).unwrap();
    assert!(!text.contains("refresh"));
}
