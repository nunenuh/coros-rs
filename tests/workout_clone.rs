//! Tests for workout clone.
use coros::{Coros, Error, Region, Session};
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

fn reply(data: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":data}))
}

async fn serve(s: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/training/program/detail"))
        .and(query_param("id", "w1"))
        .and(query_param("supportRestExercise", "1"))
        .respond_with(reply(json!({
            "id": "w1", "userId": "u", "createTimestamp": 5, "planId": "p", "originId": 9,
            "sourceId": "s", "name": "Original", "sportType": 1, "exercises": [{"sortNo": 1}],
            "pbVersion": 5
        })))
        .mount(s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/program/calculate"))
        .respond_with(reply(
            json!({"planDistance": "1000", "planDuration": 600, "exerciseBarChart": [1]}),
        ))
        .mount(s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/program/add"))
        .respond_with(reply(json!("w2")))
        .mount(s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/program/update"))
        .respond_with(reply(Value::Null))
        .mount(s)
        .await;
}

async fn posted(s: &MockServer, p: &str) -> Value {
    let reqs = s.received_requests().await.unwrap();
    let r = reqs.iter().find(|r| r.url.path() == p).expect("request");
    serde_json::from_slice(&r.body).unwrap()
}

#[tokio::test]
async fn duplicate_resets_ids_renames_calculates_and_adds() {
    let s = MockServer::start().await;
    serve(&s).await;
    let id = client(&s).duplicate_workout("w1", "Copy").await.unwrap();
    assert_eq!(id, "w2");
    let add = posted(&s, "/training/program/add").await;
    assert_eq!(add["name"], "Copy");
    assert_eq!(add["sportType"], 1);
    assert_eq!(add["exercises"], json!([{"sortNo": 1}]));
    for gone in [
        "id",
        "userId",
        "createTimestamp",
        "planId",
        "originId",
        "sourceId",
    ] {
        assert!(add.get(gone).is_none(), "{gone} must be reset");
    }
    assert_eq!(add["distance"], "1000");
    assert_eq!(add["duration"], 600);
}

#[tokio::test]
async fn rename_sends_the_full_program_with_the_new_name() {
    let s = MockServer::start().await;
    serve(&s).await;
    client(&s).rename_workout("w1", "New").await.unwrap();
    let up = posted(&s, "/training/program/update").await;
    assert_eq!(up["id"], "w1");
    assert_eq!(up["name"], "New");
    assert_eq!(up["pbVersion"], 5);
}

#[tokio::test]
async fn bad_ids_or_names_make_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    assert!(matches!(
        c.duplicate_workout("a b", "x").await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.duplicate_workout("w1", "  ").await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.rename_workout("w1", "").await,
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}
