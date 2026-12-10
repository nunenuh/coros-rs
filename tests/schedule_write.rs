use chrono::NaiveDate;
use coros::{Coros, Error, Region, ScheduledItem, Session};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap()
}

async fn ok(s: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/training/schedule/update"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"0000"})))
        .mount(s)
        .await;
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

async fn body(s: &MockServer) -> Value {
    serde_json::from_slice(&s.received_requests().await.unwrap()[0].body).unwrap()
}

fn item(id_in_plan: Option<&str>, plan_id: Option<&str>) -> ScheduledItem {
    ScheduledItem {
        date: d(2026, 1, 8),
        id_in_plan: id_in_plan.map(String::from),
        plan_id: plan_id.map(String::from),
        workout_id: Some("w1".into()),
        status: Some(0),
        raw: json!({}),
    }
}

#[tokio::test]
async fn add_sends_the_day_as_yyyymmdd_with_the_workout() {
    let s = MockServer::start().await;
    ok(&s).await;
    client(&s)
        .schedule_workout("w9", d(2026, 3, 5))
        .await
        .unwrap();
    let b = body(&s).await;
    assert_eq!(b["entities"][0]["happenDay"], 20260305);
    assert_eq!(b["entities"][0]["programId"], "w9");
    assert_eq!(b["programs"][0]["id"], "w9");
}

#[tokio::test]
async fn add_with_empty_workout_id_makes_no_request() {
    let s = MockServer::start().await;
    assert!(matches!(
        client(&s)
            .schedule_workout("", d(2026, 1, 1))
            .await
            .unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(s.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn remove_sends_status_3_with_the_entry_ids() {
    let s = MockServer::start().await;
    ok(&s).await;
    client(&s)
        .unschedule(&item(Some("5"), Some("p1")))
        .await
        .unwrap();
    let b = body(&s).await;
    let e = &b["entities"][0];
    assert_eq!(e["status"], 3);
    assert_eq!(e["idInPlan"], "5");
    assert_eq!(e["planId"], "p1");
    assert_eq!(e["happenDay"], 20260108);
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
    assert!(s.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn server_error_is_reported() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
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
    ok(&s).await;
    client(&s)
        .schedule_workout("w", d(2001, 1, 1))
        .await
        .unwrap();
}
