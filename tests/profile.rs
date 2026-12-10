use coros::{Coros, Region, Session};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn read(data: serde_json::Value) -> coros::Result<coros::Profile> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/account/query"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":data})),
        )
        .mount(&server)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(server.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    c.profile().await
}

#[tokio::test]
async fn known_fields_are_typed() {
    let p = read(
        json!({"nickname":"Runner","height":180,"weight":70.5,"maxHr":190,"rhr":50,"lthr":170}),
    )
    .await
    .unwrap();
    assert_eq!(p.nickname.as_deref(), Some("Runner"));
    assert_eq!(p.height_cm, Some(180.0));
    assert_eq!(p.weight_kg, Some(70.5));
    assert_eq!(p.max_hr_bpm, Some(190.0));
    assert_eq!(p.resting_hr_bpm, Some(50.0));
    assert_eq!(p.lthr_bpm, Some(170.0));
}

#[tokio::test]
async fn unknown_keys_are_kept() {
    let p = read(json!({"nickname":"R","newThing":{"a":1}}))
        .await
        .unwrap();
    assert_eq!(p.extra["newThing"], json!({"a":1}));
    assert!(!p.extra.contains_key("nickname"));
}

#[tokio::test]
async fn missing_fields_are_none() {
    let p = read(json!({})).await.unwrap();
    assert_eq!(p.nickname, None);
    assert_eq!(p.lthr_bpm, None);
}

#[tokio::test]
async fn numeric_strings_are_accepted() {
    let p = read(json!({"height":"181","rhr":"49.5"})).await.unwrap();
    assert_eq!(p.height_cm, Some(181.0));
    assert_eq!(p.resting_hr_bpm, Some(49.5));
}

#[tokio::test]
async fn wrong_types_become_none_not_errors() {
    let p = read(json!({"height":{"x":1},"nickname":5,"lthr":null}))
        .await
        .unwrap();
    assert_eq!(p.height_cm, None);
    assert_eq!(p.nickname, None);
    assert_eq!(p.lthr_bpm, None);
}
