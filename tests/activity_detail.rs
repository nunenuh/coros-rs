//! Tests for activity detail.
use coros::{Coros, Error, Region, Session, SportType};
use serde_json::{json, Value};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u7"))
        .build()
        .unwrap()
}

async fn serve(s: &MockServer, data: Value) {
    Mock::given(method("POST"))
        .and(path("/activity/detail/query"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":data})),
        )
        .mount(s)
        .await;
}

fn run_fixture() -> Value {
    let laps: Vec<Value> = (1..=5)
        .map(|i| json!({"lapIndex": i, "distance": 1000, "time": 300 + i, "avgHr": 150 + i, "cadence": 180}))
        .collect();
    json!({"summary": {"labelId": "42", "sportType": 100, "distance": 5000}, "lapList": laps, "zoneList": [1, 2]})
}

#[tokio::test]
async fn run_with_five_laps_and_raw() {
    let s = MockServer::start().await;
    serve(&s, run_fixture()).await;
    let d = client(&s).activity("42", SportType::Run).await.unwrap();
    assert_eq!(d.laps.len(), 5);
    assert_eq!(d.laps[0].index, Some(1));
    assert_eq!(d.laps[4].time_s, Some(305.0));
    assert_eq!(d.laps[2].avg_hr_bpm, Some(153.0));
    assert_eq!(d.laps[0].extra["cadence"], json!(180));
    assert_eq!(d.summary.unwrap().distance_m, Some(5000.0));
    assert_eq!(d.raw["zoneList"], json!([1, 2]));
}

#[tokio::test]
async fn strength_without_laps_is_ok() {
    let s = MockServer::start().await;
    serve(&s, json!({"summary": {"labelId": "9", "sportType": 402}})).await;
    let d = client(&s).activity("9", SportType::Strength).await.unwrap();
    assert_eq!(d.laps.len(), 0);
}

#[tokio::test]
async fn missing_or_bad_summary_is_none_not_error() {
    let s = MockServer::start().await;
    serve(&s, json!({"summary": "not an object", "lapList": []})).await;
    let d = client(&s).activity("9", SportType::Run).await.unwrap();
    assert!(d.summary.is_none());
    assert_eq!(d.raw["summary"], json!("not an object"));
}

#[tokio::test]
async fn request_carries_id_sport_and_user() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/detail/query"))
        .and(query_param("labelId", "476543210987654321"))
        .and(query_param("sportType", "102"))
        .and(query_param("userId", "u7"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":{}})))
        .expect(1)
        .mount(&s)
        .await;
    client(&s)
        .activity("476543210987654321", SportType::TrailRun)
        .await
        .unwrap();
}

#[tokio::test]
async fn empty_id_makes_no_request() {
    let s = MockServer::start().await;
    let e = client(&s).activity("", SportType::Run).await.unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)));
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
        client(&s).activity("1", SportType::Run).await.unwrap_err(),
        Error::TokenInvalid
    ));
}

#[tokio::test]
async fn a_malformed_lap_is_skipped_not_fatal() {
    let s = MockServer::start().await;
    serve(&s, json!({"lapList": [7, {"lapIndex": 2}, "x"]})).await;
    let d = client(&s).activity("1", SportType::Run).await.unwrap();
    assert_eq!(d.laps.len(), 1);
    assert_eq!(d.laps[0].index, Some(2));
    assert_eq!(d.raw["lapList"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn gzip_compressed_reply_is_decoded() {
    use flate2::{write::GzEncoder, Compression};
    use std::io::Write;
    let s = MockServer::start().await;
    let body = json!({"result":"0000","data":run_fixture()}).to_string();
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(body.as_bytes()).unwrap();
    Mock::given(method("POST"))
        .and(path("/activity/detail/query"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-encoding", "gzip")
                .set_body_bytes(gz.finish().unwrap()),
        )
        .mount(&s)
        .await;
    let d = client(&s).activity("42", SportType::Run).await.unwrap();
    assert_eq!(d.laps.len(), 5);
}

#[tokio::test]
async fn real_shape_summary_without_label_id_and_grouped_laps() {
    let s = MockServer::start().await;
    serve(
        &s,
        json!({
            "summary": {"sportType": 100, "distance": 5000, "totalTime": 1500, "avgHr": 150},
            "lapList": [
                {"type": 1, "lapDistance": 1000, "fastLapIndexList": [1],
                 "lapItemList": [
                    {"lapIndex": 1, "distance": 1000, "avgHr": 150, "time": 300},
                    {"lapIndex": 2, "distance": 1000, "avgHr": 152, "time": 301}
                 ]},
                {"type": 2, "lapItemList": [{"lapIndex": 3, "distance": 500, "avgHr": 160}]}
            ]
        }),
    )
    .await;
    let d = client(&s).activity("42", SportType::Run).await.unwrap();
    let sum = d.summary.unwrap();
    assert_eq!(sum.label_id, "42");
    assert_eq!(sum.distance_m, Some(5000.0));
    assert_eq!(d.laps.len(), 3);
    assert_eq!(d.laps[2].index, Some(3));
    assert_eq!(d.laps[0].time_s, Some(300.0));
}
