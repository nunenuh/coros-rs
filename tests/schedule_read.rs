use chrono::NaiveDate;
use coros::{Coros, Error, Region, Session, SportType};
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

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[tokio::test]
async fn params_and_sorted_typed_items() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/training/schedule/query"))
        .and(query_param("startDate", "20260105"))
        .and(query_param("endDate", "20260111"))
        .and(query_param("supportRestExercise", "1"))
        .respond_with(reply(json!({"entities": [
            {"happenDay": 20260108, "idInPlan": 7, "planId": "p1", "programId": "w2", "status": 1},
            {"happenDay": 20260106, "idInPlan": "5", "planId": "p1", "programId": "w1", "status": 0},
            {"happenDay": 20260110}
        ]})))
        .expect(1)
        .mount(&s)
        .await;
    let items = client(&s)
        .schedule(d(2026, 1, 5), d(2026, 1, 11))
        .await
        .unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].date, d(2026, 1, 6));
    assert_eq!(items[0].id_in_plan.as_deref(), Some("5"));
    assert_eq!(items[0].workout_id.as_deref(), Some("w1"));
    assert_eq!(items[1].id_in_plan.as_deref(), Some("7"));
    assert_eq!(items[1].plan_id.as_deref(), Some("p1"));
    assert_eq!(items[1].status, Some(1));
    assert_eq!(items[2].plan_id, None);
    assert_eq!(items[2].raw["happenDay"], json!(20260110));
}

#[tokio::test]
async fn entries_without_a_valid_day_are_skipped() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(reply(json!({"entities": [{"programId": "x"}, {"happenDay": "no"}, 4, {"happenDay": 20260102}]})))
        .mount(&s)
        .await;
    let items = client(&s)
        .schedule(d(2026, 1, 1), d(2026, 1, 3))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
}

#[tokio::test]
async fn from_after_to_makes_no_request() {
    let s = MockServer::start().await;
    let e = client(&s)
        .schedule(d(2026, 2, 1), d(2026, 1, 1))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)));
    assert!(s.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn exercise_catalogue_for_a_sport() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/exercise/query"))
        .and(body_partial_json(json!({"sportType": 402})))
        .respond_with(reply(
            json!([{"id": 11, "name": "Squat"}, {"id": "12", "name": "Lunge"}, {"name": "no id"}]),
        ))
        .expect(1)
        .mount(&s)
        .await;
    let ex = client(&s).exercises(SportType::Strength).await.unwrap();
    assert_eq!(ex.len(), 2);
    assert_eq!(ex[0].id, "11");
    assert_eq!(ex[1].name.as_deref(), Some("Lunge"));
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
            .schedule(d(2026, 1, 1), d(2026, 1, 2))
            .await
            .unwrap_err(),
        Error::TokenInvalid
    ));
}
