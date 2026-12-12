//! Tests for workouts read.
use coros::{Coros, Error, Region, Session, SportType, Step};
use serde_json::{json, Value};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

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

fn prog(i: u64) -> Value {
    json!({"id": i.to_string(), "name": format!("w{i}"), "sportType": 100})
}

/// The list as COROS answers it: `startNo` is an item offset, `limitSize` a page size,
/// `pageNumber` and `size` are ignored, and past the end there is no `data` at all.
struct LikeCoros(u64);

impl Respond for LikeCoros {
    fn respond(&self, r: &Request) -> ResponseTemplate {
        let body: Value = serde_json::from_slice(&r.body).unwrap();
        let start = body["startNo"].as_u64().unwrap_or(0);
        let size = body["limitSize"].as_u64().unwrap_or(self.0);
        let page: Vec<Value> = (start..self.0).take(size as usize).map(prog).collect();
        if page.is_empty() {
            ResponseTemplate::new(200).set_body_json(json!({"result":"0000"}))
        } else {
            reply(json!(page))
        }
    }
}

fn ids(all: &[coros::WorkoutSummary]) -> Vec<String> {
    all.iter().map(|w| w.id.clone()).collect()
}

fn numbers(n: u64) -> Vec<String> {
    (0..n).map(|i| i.to_string()).collect()
}

#[tokio::test]
async fn list_returns_each_workout_once_at_any_count() {
    for (count, requests) in [(1, 1), (99, 1), (100, 2), (101, 2), (250, 3)] {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/training/program/query"))
            .respond_with(LikeCoros(count))
            .mount(&s)
            .await;
        let all = client(&s).workouts().await.unwrap();
        assert_eq!(ids(&all), numbers(count), "{count} workouts");
        assert_eq!(all[0].sport, SportType::Run);
        assert_eq!(s.received_requests().await.unwrap().len(), requests);
    }
}

#[tokio::test]
async fn list_stops_when_the_server_repeats_itself() {
    let s = MockServer::start().await;
    let items: Vec<Value> = (0..150).map(prog).collect();
    Mock::given(method("POST"))
        .respond_with(reply(json!(items)))
        .mount(&s)
        .await;
    let all = client(&s).workouts().await.unwrap();
    assert_eq!(ids(&all), numbers(150));
    assert_eq!(s.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn list_accepts_a_bare_array() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(reply(json!([prog(1), prog(2)])))
        .mount(&s)
        .await;
    assert_eq!(client(&s).workouts().await.unwrap().len(), 2);
}

#[tokio::test]
async fn list_empty_is_one_request() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(reply(json!({"dataList": []})))
        .mount(&s)
        .await;
    assert_eq!(client(&s).workouts().await.unwrap().len(), 0);
    assert_eq!(s.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn detail_orders_steps_and_keeps_unknown_as_other() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/training/program/detail"))
        .and(query_param("id", "42"))
        .respond_with(reply(json!({
            "id": 42, "name": "10x400", "sportType": 100,
            "exercises": [
                {"sortNo": 3, "name": "cooldown", "exerciseType": 3, "targetType": 2, "targetValue": 600},
                {"sortNo": 1, "name": "warmup", "exerciseType": 1, "duration": 900},
                {"sortNo": 2, "name": "interval", "exerciseType": 2, "distance": 400},
                "weird"
            ]
        })))
        .expect(1)
        .mount(&s)
        .await;
    let w = client(&s).workout("42").await.unwrap();
    assert_eq!(w.id, "42");
    assert_eq!(w.name.as_deref(), Some("10x400"));
    assert_eq!(w.steps.len(), 4);
    let names: Vec<_> = w
        .steps
        .iter()
        .map(|st| match st {
            Step::Typed { name, .. } => name.clone().unwrap(),
            _ => "?".to_string(),
        })
        .collect();
    assert_eq!(names, ["warmup", "interval", "cooldown", "?"]);
    match &w.steps[0] {
        Step::Typed {
            kind, duration_s, ..
        } => {
            assert_eq!(*kind, Some(1));
            assert_eq!(*duration_s, Some(900.0));
        }
        o => panic!("{o:?}"),
    }
    match &w.steps[1] {
        Step::Typed { distance_m, .. } => assert_eq!(*distance_m, Some(400.0)),
        o => panic!("{o:?}"),
    }
    assert_eq!(w.steps[3], Step::Other(json!("weird")));
}

#[tokio::test]
async fn detail_without_exercises_has_no_steps() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(reply(json!({"id": 1})))
        .mount(&s)
        .await;
    assert_eq!(client(&s).workout("1").await.unwrap().steps.len(), 0);
}

#[tokio::test]
async fn empty_id_makes_no_request() {
    let s = MockServer::start().await;
    assert!(matches!(
        client(&s).workout("").await.unwrap_err(),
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
        client(&s).workouts().await.unwrap_err(),
        Error::TokenInvalid
    ));
}
