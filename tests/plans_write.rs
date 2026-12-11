use coros::{Coros, Error, PlanDraft, PlanDraftDay, Region, Session};
use serde_json::{json, Value};
use wiremock::matchers::{method, path, path_regex};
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

/// Serve the reads and the calculate step; `add_reply` is what `plan/add` returns.
async fn serve(s: &MockServer, add_reply: Value) {
    Mock::given(method("GET"))
        .and(path_regex(r"^/training/program/detail$"))
        .respond_with(reply(json!({
            "id": "src", "userId": "u", "name": "src", "sportType": 1, "pbVersion": 4,
            "exercises": [{"sortNo": 1}], "exerciseBarChart": [{"x": 1}]
        })))
        .mount(s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/program/calculate"))
        .respond_with(reply(
            json!({"planDuration": 600, "exerciseBarChart": [{"x": 2}]}),
        ))
        .mount(s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/plan/add"))
        .respond_with(reply(add_reply))
        .mount(s)
        .await;
}

async fn add_body(s: &MockServer) -> Value {
    let reqs = s.received_requests().await.unwrap();
    let r = reqs
        .iter()
        .find(|r| r.url.path() == "/training/plan/add")
        .expect("plan/add request");
    serde_json::from_slice(&r.body).unwrap()
}

async fn body(s: &MockServer) -> Value {
    serde_json::from_slice(&s.received_requests().await.unwrap()[0].body).unwrap()
}

#[tokio::test]
async fn create_builds_the_real_library_plan_body_and_returns_the_id() {
    let s = MockServer::start().await;
    serve(&s, json!("31")).await;
    assert_eq!(client(&s).create_plan(&draft()).await.unwrap(), "31");
    let b = add_body(&s).await;
    assert_eq!(b["name"], "Week 1");
    assert_eq!(b["entities"].as_array().unwrap().len(), 7);
    assert_eq!(b["programs"].as_array().unwrap().len(), 7);
    assert_eq!(b["entities"][3]["dayNo"], 3);
    assert_eq!(b["entities"][3]["idInPlan"], 4);
    assert_eq!(b["entities"][3]["happenDay"], "");
    assert_eq!(b["programs"][3]["idInPlan"], 4);
    assert!(b["programs"][3].get("id").is_none(), "source ids are reset");
    assert_eq!(b["programs"][3]["duration"], 600);
    assert_eq!(b["maxIdInPlan"], 7);
    assert_eq!(b["totalDay"], 7);
    assert_eq!(b["unit"], 1);
    assert_eq!(b["pbVersion"], 4);
    assert_eq!(b["versionObjects"][6], json!({"id": 7, "status": 1}));
    assert!(b["programs"][0]["name"].as_str().is_some());
}

#[tokio::test]
async fn an_object_id_reply_works_too() {
    let s = MockServer::start().await;
    serve(&s, json!({"id": 31})).await;
    assert_eq!(client(&s).create_plan(&draft()).await.unwrap(), "31");
}

#[tokio::test]
async fn reply_without_an_id_is_an_error() {
    let s = MockServer::start().await;
    serve(&s, json!({})).await;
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
