//! Tests for token store.
use coros::{Coros, Error, Http, Session};
use serde::Deserialize;
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn ok(v: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(v)
}

#[test]
fn save_then_load_round_trips() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("s.json");
    let s = Session::new("t", "u");
    s.save(&p).unwrap();
    assert_eq!(Session::load(&p).unwrap(), s);
}

#[cfg(unix)]
#[test]
fn saved_file_is_mode_0600() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("s.json");
    Session::new("t", "u").save(&p).unwrap();
    assert_eq!(
        std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn no_temp_file_left_behind() {
    let d = tempfile::tempdir().unwrap();
    Session::new("t", "u")
        .save(d.path().join("s.json"))
        .unwrap();
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
}

#[test]
fn load_missing_is_io_error() {
    let d = tempfile::tempdir().unwrap();
    assert!(matches!(
        Session::load(d.path().join("none")).unwrap_err(),
        Error::Io(_)
    ));
}

#[test]
fn load_bad_json_is_decode_error() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("s.json");
    std::fs::write(&p, "not json").unwrap();
    assert!(matches!(
        Session::load(&p).unwrap_err(),
        Error::Decode { .. }
    ));
}

#[derive(Deserialize, Debug)]
struct Empty {}

async fn login_mock(server: &MockServer, token: &str, times: u64) {
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(ok(
            json!({"result":"0000","data":{"accessToken":token,"userId":"u1"}}),
        ))
        .expect(times)
        .mount(server)
        .await;
}

#[tokio::test]
async fn saved_session_is_used_without_login() {
    let server = MockServer::start().await;
    login_mock(&server, "x", 0).await;
    Mock::given(method("GET"))
        .and(header("accessToken", "saved"))
        .respond_with(ok(json!({"result":"0000","data":{}})))
        .expect(1)
        .mount(&server)
        .await;
    let c = Coros::from_parts(
        Http::new(server.uri().parse().unwrap()),
        None,
        Some(Session::new("saved", "u1")),
    );
    c.get_json::<Empty>("/list", &[]).await.unwrap();
}

#[tokio::test]
async fn expired_token_logs_in_once_and_retries() {
    let server = MockServer::start().await;
    login_mock(&server, "fresh", 1).await;
    Mock::given(method("GET"))
        .and(header("accessToken", "old"))
        .respond_with(ok(json!({"result":"1019"})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(header("accessToken", "fresh"))
        .respond_with(ok(json!({"result":"0000","data":{}})))
        .expect(1)
        .mount(&server)
        .await;
    let c = Coros::from_parts(
        Http::new(server.uri().parse().unwrap()),
        Some(("a".into(), "b".into())),
        Some(Session::new("old", "u1")),
    );
    c.get_json::<Empty>("/list", &[]).await.unwrap();
    assert_eq!(c.session().unwrap().access_token(), "fresh");
}

#[tokio::test]
async fn repeated_1019_does_not_loop() {
    let server = MockServer::start().await;
    login_mock(&server, "fresh", 1).await;
    Mock::given(method("GET"))
        .respond_with(ok(json!({"result":"1019"})))
        .mount(&server)
        .await;
    let c = Coros::from_parts(
        Http::new(server.uri().parse().unwrap()),
        Some(("a".into(), "b".into())),
        Some(Session::new("old", "u1")),
    );
    let e = c.get_json::<Empty>("/list", &[]).await.unwrap_err();
    assert!(matches!(e, Error::TokenInvalid));
}

#[tokio::test]
async fn token_only_client_gets_1019_without_login() {
    let server = MockServer::start().await;
    login_mock(&server, "x", 0).await;
    Mock::given(method("GET"))
        .respond_with(ok(json!({"result":"1019"})))
        .mount(&server)
        .await;
    let c = Coros::from_parts(
        Http::new(server.uri().parse().unwrap()),
        None,
        Some(Session::new("old", "u1")),
    );
    assert!(matches!(
        c.get_json::<Empty>("/l", &[]).await.unwrap_err(),
        Error::TokenInvalid
    ));
}

#[tokio::test]
async fn no_session_with_credentials_logs_in_first() {
    let server = MockServer::start().await;
    login_mock(&server, "fresh", 1).await;
    Mock::given(method("GET"))
        .and(header("accessToken", "fresh"))
        .respond_with(ok(json!({"result":"0000","data":{}})))
        .expect(1)
        .mount(&server)
        .await;
    let c = Coros::from_parts(
        Http::new(server.uri().parse().unwrap()),
        Some(("a".into(), "b".into())),
        None,
    );
    c.get_json::<Empty>("/l", &[]).await.unwrap();
}

#[test]
fn save_never_touches_a_pre_existing_tmp_file() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("session.json");
    let decoy = dir.path().join("session.tmp");
    std::fs::write(&decoy, b"keep me").unwrap();
    coros::Session::new("tok", "uid").save(&target).unwrap();
    assert_eq!(std::fs::read(&decoy).unwrap(), b"keep me");
    assert_eq!(coros::Session::load(&target).unwrap().user_id(), "uid");
    let leftovers = std::fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(leftovers, 2, "only the target and the decoy remain");
}
