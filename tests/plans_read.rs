//! Tests for plans read.
use coros::{Coros, Error, Region, Session};
use serde_json::{json, Value};
use wiremock::matchers::{body_partial_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap()
}

fn reply(data: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":data}))
}

#[tokio::test]
async fn list_returns_plans() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/plan/query"))
        .respond_with(reply(json!({"dataList": [{"id": 1, "name": "Marathon"}, {"id": "2", "name": "10k"}, {"name": "no id"}]})))
        .mount(&s)
        .await;
    let p = client(&s).plans().await.unwrap();
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].id, "1");
    assert_eq!(p[1].name.as_deref(), Some("10k"));
}

#[tokio::test]
async fn list_pages_plans_by_offset() {
    let s = MockServer::start().await;
    let page = |lo: u64, hi: u64| -> Vec<Value> { (lo..hi).map(|i| json!({"id": i})).collect() };
    for (start, items) in [(0, page(0, 100)), (100, page(100, 130))] {
        Mock::given(method("POST"))
            .and(path("/training/plan/query"))
            .and(body_partial_json(
                json!({"startNo": start, "limitSize": 100}),
            ))
            .respond_with(reply(json!(items)))
            .mount(&s)
            .await;
    }
    let p = client(&s).plans().await.unwrap();
    assert_eq!(p.len(), 130);
    assert_eq!(p[129].id, "129");
}

#[tokio::test]
async fn detail_sorts_28_days() {
    let s = MockServer::start().await;
    let mut days: Vec<Value> = (0..28)
        .map(|d| json!({"dayNo": d, "programId": format!("w{d}")}))
        .collect();
    days.reverse();
    Mock::given(method("GET"))
        .and(path("/training/plan/detail"))
        .and(query_param("id", "9"))
        .respond_with(reply(json!({"id": 9, "name": "4 weeks", "entities": days})))
        .expect(1)
        .mount(&s)
        .await;
    let p = client(&s).plan("9").await.unwrap();
    assert_eq!(p.id, "9");
    assert_eq!(p.name.as_deref(), Some("4 weeks"));
    assert_eq!(p.days.len(), 28);
    assert!(p.days.windows(2).all(|w| w[0].offset_day < w[1].offset_day));
    assert_eq!(p.days[0].workout_id.as_deref(), Some("w0"));
    assert_eq!(p.days[27].offset_day, 27);
}

#[tokio::test]
async fn days_without_a_day_number_are_skipped() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(reply(
            json!({"id": 1, "entities": [{"programId": "x"}, {"dayNo": 3}, 5]}),
        ))
        .mount(&s)
        .await;
    let p = client(&s).plan("1").await.unwrap();
    assert_eq!(p.days.len(), 1);
    assert_eq!(p.days[0].workout_id, None);
}

#[tokio::test]
async fn empty_plan_has_no_days() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(reply(json!({"id": 1})))
        .mount(&s)
        .await;
    assert_eq!(client(&s).plan("1").await.unwrap().days.len(), 0);
}

#[tokio::test]
async fn empty_id_makes_no_request() {
    let s = MockServer::start().await;
    assert!(matches!(
        client(&s).plan("").await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn token_invalid_is_reported() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"1019"})))
        .mount(&s)
        .await;
    assert!(matches!(
        client(&s).plans().await.unwrap_err(),
        Error::TokenInvalid
    ));
}
