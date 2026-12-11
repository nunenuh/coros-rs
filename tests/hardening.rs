//! Tests for hardening.
use coros::{Coros, Error, Region};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[test]
fn build_rejects_plain_http_custom_region() {
    let r = Region::Custom("http://example.com".parse().unwrap());
    let e = Coros::builder().region(r).build().unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)), "{e:?}");
}

#[test]
fn build_accepts_https_and_localhost_custom_region() {
    for u in [
        "https://example.com",
        "http://localhost:1",
        "http://127.0.0.1:1",
    ] {
        Coros::builder()
            .region(Region::Custom(u.parse().unwrap()))
            .build()
            .unwrap();
    }
}

#[tokio::test]
async fn redirects_are_not_followed() {
    let s = MockServer::start().await;
    let other = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/account/query"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", format!("{}/steal", other.uri())),
        )
        .mount(&s)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(coros::Session::new("tok", "uid"))
        .build()
        .unwrap();
    let e = c.profile().await.unwrap_err();
    assert!(matches!(e, Error::Status { status: 302, .. }), "{e:?}");
    assert_eq!(other.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn oversized_api_reply_is_refused() {
    let s = MockServer::start().await;
    let big = "x".repeat(coros::MAX_API_BYTES + 1);
    Mock::given(method("GET"))
        .and(path("/account/query"))
        .respond_with(ResponseTemplate::new(200).set_body_string(big))
        .mount(&s)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(coros::Session::new("tok", "uid"))
        .build()
        .unwrap();
    let e = c.profile().await.unwrap_err();
    assert!(matches!(e, Error::TooLarge { .. }), "{e:?}");
}
