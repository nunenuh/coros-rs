//! Tests for dashboard.
use coros::{Coros, Error, Region, Session};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn read(data: Value) -> coros::Result<coros::Dashboard> {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/dashboard/query"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":data})),
        )
        .mount(&s)
        .await;
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap()
        .dashboard()
        .await
}

fn full() -> Value {
    json!({
        "sleepHrvData": {"avgSleepHrv": 62, "sleepHrvBase": 58},
        "summaryInfo": {"rhr": 48, "lthr": 168},
        "runScoreList": [
            {"type": 1, "distance": 5000, "duration": 1260},
            {"type": 2, "distance": 10000, "duration": "2640"},
            {"type": 3, "duration": 5900}
        ],
        "other": 1
    })
}

#[tokio::test]
async fn full_fixture_is_typed() {
    let d = read(full()).await.unwrap();
    let h = d.hrv.unwrap();
    assert_eq!(h.avg_ms, Some(62.0));
    assert_eq!(h.baseline_ms, Some(58.0));
    assert_eq!(d.resting_hr_bpm, Some(48.0));
    assert_eq!(d.lthr_bpm, Some(168.0));
    assert_eq!(d.race_predictions.len(), 3);
    assert_eq!(d.race_predictions[0].distance_m, Some(5000.0));
    assert_eq!(d.race_predictions[0].time_s, Some(1260.0));
    assert_eq!(d.race_predictions[1].time_s, Some(2640.0));
    assert_eq!(d.race_predictions[2].distance_m, None);
    assert_eq!(d.race_predictions[2].kind, Some(3));
    assert_eq!(d.raw["other"], json!(1));
}

#[tokio::test]
async fn top_level_values_are_found_too() {
    let d = read(json!({"rhr": 50, "lthr": 170})).await.unwrap();
    assert_eq!(d.resting_hr_bpm, Some(50.0));
    assert_eq!(d.lthr_bpm, Some(170.0));
}

#[tokio::test]
async fn empty_dashboard_is_all_none() {
    let d = read(json!({})).await.unwrap();
    assert!(d.hrv.is_none());
    assert_eq!(d.resting_hr_bpm, None);
    assert_eq!(d.lthr_bpm, None);
    assert_eq!(d.race_predictions.len(), 0);
}

#[tokio::test]
async fn odd_prediction_entries_are_skipped() {
    let d = read(json!({"runScoreList": [5, {"duration": 100}, null]}))
        .await
        .unwrap();
    assert_eq!(d.race_predictions.len(), 1);
}

#[tokio::test]
async fn token_invalid_is_reported() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"1019"})))
        .mount(&s)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    assert!(matches!(
        c.dashboard().await.unwrap_err(),
        Error::TokenInvalid
    ));
}

#[tokio::test]
async fn hrv_nested_under_summary_info_as_the_real_reply_has_it() {
    let d = read(json!({
        "summaryInfo": {
            "rhr": 48, "lthr": 168,
            "sleepHrvData": {"avgSleepHrv": 62, "sleepHrvBase": 58, "sleepHrvList": []}
        }
    }))
    .await
    .unwrap();
    let h = d.hrv.unwrap();
    assert_eq!(h.avg_ms, Some(62.0));
    assert_eq!(h.baseline_ms, Some(58.0));
    assert_eq!(d.resting_hr_bpm, Some(48.0));
    assert_eq!(d.race_predictions.len(), 0);
}
