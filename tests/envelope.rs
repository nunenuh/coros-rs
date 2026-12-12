//! Tests for envelope.
use coros::{Error, Http};
use serde::Deserialize;
use serde_json::json;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Deserialize, Debug, PartialEq)]
struct X {
    x: u32,
}

async fn read(template: ResponseTemplate) -> Result<X, Error> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(template)
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    http.get_json::<X>("/t", &[], None).await
}

fn ok(v: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(v)
}

#[tokio::test]
async fn result_0000_returns_data() {
    let r = read(ok(json!({"result":"0000","data":{"x":1}})))
        .await
        .unwrap();
    assert_eq!(r, X { x: 1 });
}

#[tokio::test]
async fn result_1000_returns_data() {
    let r = read(ok(json!({"result":"1000","data":{"x":2}})))
        .await
        .unwrap();
    assert_eq!(r.x, 2);
}

#[tokio::test]
async fn result_1019_is_token_invalid() {
    let e = read(ok(json!({"result":"1019","message":"token invalid"})))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::TokenInvalid));
}

#[tokio::test]
async fn result_1030_is_bad_credentials() {
    let e = read(ok(json!({"result":"1030"}))).await.unwrap_err();
    assert!(matches!(e, Error::BadCredentials));
}

#[tokio::test]
async fn unknown_code_keeps_code_and_message() {
    let e = read(ok(json!({"result":"5001","message":"busy"})))
        .await
        .unwrap_err();
    match e {
        Error::Api { code, message } => {
            assert_eq!(code, "5001");
            assert_eq!(message, "busy (/t)");
        }
        o => panic!("{o:?}"),
    }
}

#[tokio::test]
async fn numeric_result_is_accepted() {
    let r = read(ok(json!({"result":1000,"data":{"x":3}})))
        .await
        .unwrap();
    assert_eq!(r.x, 3);
}

#[tokio::test]
async fn success_with_missing_data_is_decode_error() {
    let e = read(ok(json!({"result":"0000"}))).await.unwrap_err();
    assert!(matches!(e, Error::Decode { path, .. } if path == "/t"));
}

#[tokio::test]
async fn http_500_is_status_error() {
    let e = read(ResponseTemplate::new(500).set_body_string("boom"))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Status { status: 500, ref body } if body == "boom"));
}

#[tokio::test]
async fn long_error_body_is_cut_to_2kb() {
    let e = read(ResponseTemplate::new(500).set_body_string("a".repeat(10_000)))
        .await
        .unwrap_err();
    match e {
        Error::Status { body, .. } => assert_eq!(body.len(), 2048),
        o => panic!("{o:?}"),
    }
}

#[tokio::test]
async fn html_body_is_decode_error_naming_path() {
    let e = read(ResponseTemplate::new(200).set_body_string("<html>"))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Decode { path, .. } if path == "/t"));
}

#[tokio::test]
async fn token_is_sent_as_header() {
    use wiremock::matchers::header;
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header("accessToken", "t1"))
        .respond_with(ok(json!({"result":"0000","data":{"x":1}})))
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    let r = http
        .get_json::<X>("/t", &[], Some(&coros::Session::new("t1", "u1")))
        .await
        .unwrap();
    assert_eq!(r.x, 1);
}

#[tokio::test]
async fn the_same_code_from_two_calls_can_be_told_apart() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ok(
            json!({"result":"11002","message":"The data was not found"}),
        ))
        .mount(&server)
        .await;
    let http = Http::new(server.uri().parse().unwrap());
    let query = [("id", "424242".to_string())];
    let plan = http
        .get_json::<X>("training/plan/detail", &query, None)
        .await
        .unwrap_err()
        .to_string();
    let workout = http
        .get_json::<X>("/training/program/detail", &query, None)
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        plan,
        "coros error 11002: The data was not found (/training/plan/detail)"
    );
    assert_eq!(
        workout,
        "coros error 11002: The data was not found (/training/program/detail)"
    );
}

#[tokio::test]
async fn an_error_without_a_message_still_names_the_path() {
    let e = read(ok(json!({"result":"5001"}))).await.unwrap_err();
    assert_eq!(e.to_string(), "coros error 5001: (/t)");
}
