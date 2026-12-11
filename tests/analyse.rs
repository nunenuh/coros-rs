//! Tests for analyse.
use coros::{Coros, Error, Region, Session};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn read(data: Value) -> coros::Result<coros::Analyse> {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/analyse/query"))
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
        .analyse()
        .await
}

#[tokio::test]
async fn nested_values_are_found() {
    let a = read(json!({"summary": {"vo2max": 52.3, "lthr": 168, "staminaLevel": 71}, "trainingLoadRatio": 1.1, "x": 1}))
        .await
        .unwrap();
    assert_eq!(a.vo2max, Some(52.3));
    assert_eq!(a.lthr_bpm, Some(168.0));
    assert_eq!(a.stamina_pct, Some(71.0));
    assert_eq!(a.load_ratio, Some(1.1));
    assert_eq!(a.raw["x"], json!(1));
}

#[tokio::test]
async fn top_level_and_string_values_are_found() {
    let a = read(json!({"vo2Max": "50", "lthr": "170"})).await.unwrap();
    assert_eq!(a.vo2max, Some(50.0));
    assert_eq!(a.lthr_bpm, Some(170.0));
}

#[tokio::test]
async fn empty_is_all_none() {
    let a = read(json!({})).await.unwrap();
    assert_eq!(
        (a.vo2max, a.lthr_bpm, a.stamina_pct, a.load_ratio),
        (None, None, None, None)
    );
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
        c.analyse().await.unwrap_err(),
        Error::TokenInvalid
    ));
}

#[tokio::test]
async fn latest_day_of_t7day_list_supplies_the_load_ratio() {
    let a = read(json!({
        "dayList": [{"happenDay": 20261210, "trainingLoad": 10}],
        "t7dayList": [
            {"happenDay": 20261209, "trainingLoadRatio": 0.9},
            {"happenDay": 20261210, "trainingLoadRatio": 1.2}
        ]
    }))
    .await
    .unwrap();
    assert_eq!(a.load_ratio, Some(1.2));
}
