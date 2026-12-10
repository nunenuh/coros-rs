use coros::{Coros, Error, PlanDraft, PlanDraftDay, Region, Session};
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

fn reply(data: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":data}))
}

fn draft() -> PlanDraft {
    PlanDraft {
        name: "Week 1".into(),
        days: (0..7)
            .map(|d| PlanDraftDay {
                offset_day: d,
                workout_id: format!("w{d}"),
            })
            .collect(),
    }
}

async fn body(s: &MockServer) -> Value {
    serde_json::from_slice(&s.received_requests().await.unwrap()[0].body).unwrap()
}

#[tokio::test]
async fn create_sends_the_days_and_returns_the_id() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/plan/add"))
        .respond_with(reply(json!({"id": 31})))
        .mount(&s)
        .await;
    assert_eq!(client(&s).create_plan(&draft()).await.unwrap(), "31");
    let b = body(&s).await;
    assert_eq!(b["name"], "Week 1");
    assert_eq!(b["entities"].as_array().unwrap().len(), 7);
    assert_eq!(b["entities"][3]["dayNo"], 3);
    assert_eq!(b["entities"][3]["programId"], "w3");
}

#[tokio::test]
async fn a_bare_id_reply_works_too() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(reply(json!("abc")))
        .mount(&s)
        .await;
    assert_eq!(client(&s).create_plan(&draft()).await.unwrap(), "abc");
}

#[tokio::test]
async fn reply_without_an_id_is_an_error() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(reply(json!({})))
        .mount(&s)
        .await;
    assert!(matches!(
        client(&s).create_plan(&draft()).await.unwrap_err(),
        Error::Api { .. }
    ));
}

#[tokio::test]
async fn invalid_drafts_make_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    let bad = [
        PlanDraft {
            days: vec![],
            ..draft()
        },
        PlanDraft {
            name: " ".into(),
            ..draft()
        },
        PlanDraft {
            days: vec![PlanDraftDay {
                offset_day: 0,
                workout_id: "".into(),
            }],
            ..draft()
        },
    ];
    for b in &bad {
        assert!(
            matches!(c.create_plan(b).await.unwrap_err(), Error::InvalidInput(_)),
            "{b:?}"
        );
    }
    assert!(s.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn delete_sends_only_that_id() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/plan/delete"))
        .respond_with(reply(Value::Null))
        .mount(&s)
        .await;
    client(&s).delete_plan("31").await.unwrap();
    assert_eq!(body(&s).await, json!(["31"]));
}

#[tokio::test]
async fn delete_with_empty_id_makes_no_request() {
    let s = MockServer::start().await;
    assert!(matches!(
        client(&s).delete_plan("").await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(s.received_requests().await.unwrap().is_empty());
}
