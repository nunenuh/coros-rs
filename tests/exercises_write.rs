//! Tests for exercises write.
use coros::{Coros, Error, ExerciseDraft, ExerciseEdit, Region, Session};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u7"))
        .build()
        .unwrap()
}

fn ok(data: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "data": data}))
}

fn draft() -> ExerciseDraft {
    ExerciseDraft {
        name: " Step-up ".into(),
        overview: "box step-ups".into(),
        part: 2,
        muscle: Some(7),
        equipment: Some(16),
    }
}

async fn catalogue(s: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/training/exercise/query"))
        .respond_with(ok(json!([
            {"id": "own1", "name": "Mine", "access": 1, "exerciseType": 2, "sportType": 4,
             "overview": "o", "part": [2], "createTimestamp": 5},
            {"id": "own2", "name": "Step-up", "access": 1, "createTimestamp": 9},
            {"id": "own3", "name": "Step-up", "access": 1, "createTimestamp": 3},
            {"id": "sys1", "name": "T1120", "access": 0}
        ])))
        .mount(s)
        .await;
}

async fn sent(s: &MockServer, p: &str) -> Value {
    let reqs = s.received_requests().await.unwrap();
    let r = reqs.iter().find(|r| r.url.path() == p).expect("request");
    serde_json::from_slice(&r.body).unwrap()
}

#[tokio::test]
async fn add_sends_the_web_apps_form() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/exercise/add"))
        .respond_with(ok(json!("new1")))
        .expect(1)
        .mount(&s)
        .await;
    assert_eq!(client(&s).add_exercise(&draft()).await.unwrap(), "new1");
    let b = sent(&s, "/training/exercise/add").await;
    assert_eq!(b["name"], "Step-up");
    assert_eq!(b["sportType"], 4);
    assert_eq!(b["exerciseType"], 2);
    assert_eq!(b["access"], 1);
    assert_eq!(b["part"], json!([2]));
    assert_eq!(b["muscle"], json!([7]));
    assert_eq!(b["equipment"], json!([16]));
    assert_eq!(b["restValue"], 30);
    assert_eq!(b["targetValue"], 15);
}

#[tokio::test]
async fn without_an_id_in_the_reply_the_newest_match_is_found() {
    let s = MockServer::start().await;
    catalogue(&s).await;
    Mock::given(method("POST"))
        .and(path("/training/exercise/add"))
        .respond_with(ok(Value::Null))
        .mount(&s)
        .await;
    assert_eq!(client(&s).add_exercise(&draft()).await.unwrap(), "own2");
}

#[tokio::test]
async fn update_sends_the_exercise_with_the_change() {
    let s = MockServer::start().await;
    catalogue(&s).await;
    Mock::given(method("POST"))
        .and(path("/training/exercise/update"))
        .respond_with(ok(Value::Null))
        .expect(1)
        .mount(&s)
        .await;
    client(&s)
        .update_exercise("own1", &ExerciseEdit::new().name("Renamed"))
        .await
        .unwrap();
    let b = sent(&s, "/training/exercise/update").await;
    assert_eq!(b["id"], "own1");
    assert_eq!(b["name"], "Renamed");
    assert_eq!(b["overview"], "o", "unchanged fields are kept");
    assert_eq!(b["part"], json!([2]));
}

#[tokio::test]
async fn delete_sends_the_id_list() {
    let s = MockServer::start().await;
    catalogue(&s).await;
    Mock::given(method("POST"))
        .and(path("/training/exercise/delete"))
        .and(body_json(json!(["own1"])))
        .respond_with(ok(Value::Null))
        .expect(1)
        .mount(&s)
        .await;
    client(&s).delete_exercise("own1").await.unwrap();
}

#[tokio::test]
async fn catalogue_and_unknown_exercises_are_refused_without_a_write() {
    let s = MockServer::start().await;
    catalogue(&s).await;
    let c = client(&s);
    for id in ["sys1", "nope"] {
        assert!(
            matches!(c.delete_exercise(id).await, Err(Error::InvalidInput(_))),
            "{id}"
        );
        assert!(matches!(
            c.update_exercise(id, &ExerciseEdit::new().name("x")).await,
            Err(Error::InvalidInput(_))
        ));
    }
    let writes = s
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.method.as_str() == "POST")
        .count();
    assert_eq!(writes, 0);
}

#[tokio::test]
async fn bad_input_makes_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    let mut d = draft();
    d.name = "  ".into();
    assert!(matches!(
        c.add_exercise(&d).await,
        Err(Error::InvalidInput(_))
    ));
    d.name = "x".repeat(101);
    assert!(matches!(
        c.add_exercise(&d).await,
        Err(Error::InvalidInput(_))
    ));
    let mut d = draft();
    d.part = 0;
    d.muscle = None;
    assert!(matches!(
        c.add_exercise(&d).await,
        Err(Error::InvalidInput(_))
    ));
    d.part = -1;
    assert!(matches!(
        c.add_exercise(&d).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.delete_exercise("../x").await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.update_exercise("own1", &ExerciseEdit::new()).await,
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn rejection_comes_back_as_api() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/exercise/add"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "1001", "message": "x"})),
        )
        .mount(&s)
        .await;
    let e = client(&s).add_exercise(&draft()).await.unwrap_err();
    assert!(matches!(e, Error::Api { .. }), "{e:?}");
}
