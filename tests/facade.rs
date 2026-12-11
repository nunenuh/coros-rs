//! Tests for facade.
use coros::{Coros, Error, Region, Session};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn ok(v: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(v)
}
fn region(s: &MockServer) -> Region {
    Region::Custom(s.uri().parse().unwrap())
}
#[derive(Deserialize, Debug)]
struct Empty {}

#[tokio::test]
async fn builder_login_makes_one_login_call() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(ok(
            json!({"result":"0000","data":{"accessToken":"t","userId":"u"}}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let c = Coros::builder()
        .region(region(&server))
        .login("a@b.c", "pw")
        .await
        .unwrap();
    assert_eq!(c.session().unwrap().user_id(), "u");
}

#[tokio::test]
async fn builder_login_bad_password_is_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok(json!({"result":"1030"})))
        .mount(&server)
        .await;
    let e = Coros::builder()
        .region(region(&server))
        .login("a", "b")
        .await
        .err()
        .unwrap();
    assert!(matches!(e, Error::BadCredentials));
}

#[tokio::test]
async fn with_session_makes_no_login_and_sends_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok(json!({})))
        .expect(0)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(header("accessToken", "saved"))
        .respond_with(ok(json!({"result":"0000","data":{}})))
        .expect(1)
        .mount(&server)
        .await;
    let c = Coros::builder()
        .region(region(&server))
        .session(Session::new("saved", "u"))
        .build()
        .unwrap();
    c.get_json::<Empty>("/x", &[]).await.unwrap();
    assert_eq!(c.session().unwrap().access_token(), "saved");
}

#[tokio::test]
async fn timeout_is_applied() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ok(json!({"result":"0000","data":{}})).set_delay(Duration::from_secs(2)))
        .mount(&server)
        .await;
    let c = Coros::builder()
        .region(region(&server))
        .timeout(Duration::from_millis(100))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    match c.get_json::<Empty>("/x", &[]).await.unwrap_err() {
        Error::Http(e) => assert!(e.is_timeout()),
        o => panic!("{o:?}"),
    }
}

#[tokio::test]
async fn user_agent_is_sent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header("user-agent", "my-app/1"))
        .respond_with(ok(json!({"result":"0000","data":{}})))
        .expect(1)
        .mount(&server)
        .await;
    let c = Coros::builder()
        .region(region(&server))
        .user_agent("my-app/1")
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    c.get_json::<Empty>("/x", &[]).await.unwrap();
}

#[test]
fn client_is_clone_send_sync() {
    fn check<T: Clone + Send + Sync>() {}
    check::<Coros>();
}

#[test]
fn default_user_agent_names_the_crate() {
    let ua = format!("{:?}", Coros::builder());
    assert!(ua.contains("coros-rs/"), "{ua}");
}

#[test]
fn default_timeout_is_30_seconds() {
    let d = format!("{:?}", Coros::builder());
    assert!(d.contains("timeout: 30s"), "{d}");
}

#[test]
fn builder_debug_never_shows_the_password() {
    let d = format!(
        "{:?}",
        Coros::builder()
            .credentials("a@b.c", "hunter2-plain")
            .session(Session::new("SECRET-TOKEN", "u"))
    );
    assert!(!d.contains("hunter2-plain"), "{d}");
    assert!(!d.contains("SECRET-TOKEN"), "{d}");
    assert!(d.contains("timeout: 30s") && d.contains("coros-rs/"), "{d}");
}
