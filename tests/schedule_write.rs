//! Tests for schedule write.
use chrono::NaiveDate;
use coros::{Coros, Error, Region, ScheduledItem, Session};
use serde_json::{json, Value};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap()
}

fn data(v: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":v}))
}

/// Serve the two reads that scheduling needs, and accept the write.
async fn serve(s: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/training/schedule/query"))
        .and(query_param("startDate", "20260305"))
        .and(query_param("endDate", "20260305"))
        .respond_with(data(json!({"maxIdInPlan": "41", "entities": []})))
        .mount(s)
        .await;
    Mock::given(method("GET"))
        .and(path("/training/program/detail"))
        .and(query_param("id", "w9"))
        .respond_with(data(
            json!({"id": "w9", "name": "easy", "pbVersion": 3, "exerciseBarChart": [{"x": 1}]}),
        ))
        .mount(s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/schedule/update"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"0000"})))
        .mount(s)
        .await;
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

async fn write_body(s: &MockServer) -> Value {
    let reqs = s.received_requests().await.unwrap();
    let w = reqs
        .iter()
        .find(|r| r.method.as_str() == "POST")
        .expect("a POST");
    serde_json::from_slice(&w.body).unwrap()
}

fn item(id_in_plan: Option<&str>, plan_id: Option<&str>) -> ScheduledItem {
    ScheduledItem {
        date: d(2026, 1, 8),
        id_in_plan: id_in_plan.map(String::from),
        plan_id: plan_id.map(String::from),
        workout_id: Some("w1".into()),
        status: Some(0),
        raw: json!({"planProgramId": "pp7"}),
    }
}

#[tokio::test]
async fn add_follows_the_real_flow_next_id_then_program_then_update() {
    let s = MockServer::start().await;
    serve(&s).await;
    client(&s)
        .schedule_workout("w9", d(2026, 3, 5))
        .await
        .unwrap();
    let b = write_body(&s).await;
    let e = &b["entities"][0];
    assert_eq!(e["happenDay"], "20260305");
    assert_eq!(e["idInPlan"], "42");
    assert_eq!(e["sortNoInSchedule"], 1);
    assert_eq!(e["exerciseBarChart"], json!([{"x": 1}]));
    assert_eq!(b["programs"][0]["id"], "w9");
    assert_eq!(b["programs"][0]["idInPlan"], "42");
    assert_eq!(b["versionObjects"], json!([{"id": "42", "status": 1}]));
    assert_eq!(b["pbVersion"], 3);
}

#[tokio::test]
async fn add_with_odd_workout_id_makes_no_request() {
    let s = MockServer::start().await;
    assert!(matches!(
        client(&s)
            .schedule_workout("", d(2026, 1, 1))
            .await
            .unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn remove_sends_status_3_version_object_with_the_entry_ids() {
    let s = MockServer::start().await;
    serve(&s).await;
    client(&s)
        .unschedule(&item(Some("5"), Some("p1")))
        .await
        .unwrap();
    let b = write_body(&s).await;
    assert_eq!(
        b["versionObjects"],
        json!([{"id": "5", "planProgramId": "pp7", "planId": "p1", "status": 3}])
    );
    assert_eq!(b["pbVersion"], 2);
    assert!(b.get("entities").is_none());
}

#[tokio::test]
async fn remove_needs_the_entry_ids() {
    let s = MockServer::start().await;
    let c = client(&s);
    assert!(matches!(
        c.unschedule(&item(None, Some("p"))).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        c.unschedule(&item(Some("5"), None)).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn server_error_is_reported() {
    let s = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result":"5001","message":"nope"})),
        )
        .mount(&s)
        .await;
    let e = client(&s)
        .schedule_workout("w", d(2026, 1, 1))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Api { ref code, .. } if code == "5001"));
}

#[tokio::test]
async fn past_days_are_allowed() {
    let s = MockServer::start().await;
    serve(&s).await;
    client(&s)
        .schedule_workout("w9", d(2026, 3, 5))
        .await
        .unwrap();
}
