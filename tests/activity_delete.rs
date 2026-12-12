//! Tests for activity delete.
use coros::{Coros, Error, Region, Session, SportType};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap()
}

#[tokio::test]
async fn sends_exactly_one_request_with_that_id() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/activity/delete"))
        .and(query_param("labelId", "123"))
        .and(query_param("sportType", "100"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"0000"})))
        .expect(1)
        .mount(&s)
        .await;
    client(&s)
        .delete_activity("123", SportType::Run)
        .await
        .unwrap();
    assert_eq!(s.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn empty_id_makes_no_request() {
    let s = MockServer::start().await;
    assert!(matches!(
        client(&s)
            .delete_activity("", SportType::Run)
            .await
            .unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn ids_with_separators_are_refused() {
    let s = MockServer::start().await;
    let c = client(&s);
    for bad in ["1,2", "1 2", "1;2", "1&labelId=2"] {
        assert!(
            matches!(
                c.delete_activity(bad, SportType::Run).await.unwrap_err(),
                Error::InvalidInput(_)
            ),
            "{bad}"
        );
    }
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn server_error_is_reported() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"5001","message":"not yours"})),
        )
        .mount(&s)
        .await;
    let e = client(&s)
        .delete_activity("1", SportType::Run)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Api { ref message, .. } if message.starts_with("not yours (/")));
}

#[tokio::test]
async fn token_invalid_is_reported() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"1019"})))
        .mount(&s)
        .await;
    assert!(matches!(
        client(&s)
            .delete_activity("1", SportType::Run)
            .await
            .unwrap_err(),
        Error::TokenInvalid
    ));
}
