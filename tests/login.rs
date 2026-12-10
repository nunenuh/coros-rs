use coros::{Error, Http, Session};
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
    let s = http.login("a@b.c", "hunter2").await.unwrap();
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
