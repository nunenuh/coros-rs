use coros::{Coros, DraftStep, Error, Region, Session, SportType, StepEnd, StepKind, WorkoutDraft};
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

fn step(name: &str, kind: StepKind, end: StepEnd) -> DraftStep {
    DraftStep {
        name: name.into(),
        kind,
        end,
        hr_target: None,
    }
}

fn draft() -> WorkoutDraft {
    WorkoutDraft {
        name: "Easy 3".into(),
        sport: SportType::Run,
        steps: vec![
            step("warmup", StepKind::Warmup, StepEnd::Time(600)),
            DraftStep {
                hr_target: Some((130, 150)),
                ..step("main", StepKind::Interval, StepEnd::Distance(3000))
            },
            step("cooldown", StepKind::Cooldown, StepEnd::Time(300)),
        ],
    }
}

async fn paths(s: &MockServer) -> Vec<String> {
    s.received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_string())
        .collect()
}

async fn mount_ok(s: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/training/program/calculate"))
        .respond_with(reply(
            json!({"planDistance": "3000", "planDuration": 900, "planTrainingLoad": 40, "planSets": 3, "exerciseBarChart": [1, 2, 3]}),
        ))
        .mount(s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/program/add"))
        .respond_with(reply(json!("777")))
        .mount(s)
        .await;
}

#[tokio::test]
async fn create_calls_calculate_then_add_and_returns_the_id() {
    let s = MockServer::start().await;
    mount_ok(&s).await;
    let id = client(&s).create_workout(&draft()).await.unwrap();
    assert_eq!(id, "777");
    assert_eq!(
        paths(&s).await,
        ["/training/program/calculate", "/training/program/add"]
    );
    let reqs = s.received_requests().await.unwrap();
    let calc: Value = serde_json::from_slice(&reqs[0].body).unwrap();
    assert_eq!(calc["name"], "Easy 3");
    assert_eq!(calc["sportType"], 100);
    let ex = calc["exercises"].as_array().unwrap();
    assert_eq!(ex.len(), 3);
    assert_eq!(ex[0]["sortNo"], 1);
    assert_eq!(ex[2]["sortNo"], 3);
    assert_eq!(ex[0]["duration"], 600);
    assert_eq!(ex[1]["distance"], 3000);
    assert_eq!(ex[1]["targetValue"], 130);
    assert_eq!(ex[1]["targetValueExtend"], 150);
    let add: Value = serde_json::from_slice(&reqs[1].body).unwrap();
    assert_eq!(
        add["distance"], "3000",
        "plan* values are copied onto the program"
    );
    assert_eq!(add["duration"], 900);
    assert_eq!(add["trainingLoad"], 40);
    assert_eq!(add["totalSets"], 3);
    assert_eq!(add["exerciseBarChart"], json!([1, 2, 3]));
    assert_eq!(add["name"], "Easy 3", "the draft is kept");
    assert!(add.get("planDistance").is_none());
}

#[tokio::test]
async fn id_may_be_an_object_with_id() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/program/calculate"))
        .respond_with(reply(json!({})))
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/program/add"))
        .respond_with(reply(json!({"id": 55})))
        .mount(&s)
        .await;
    assert_eq!(client(&s).create_workout(&draft()).await.unwrap(), "55");
}

#[tokio::test]
async fn invalid_drafts_make_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    let mut cases = vec![
        WorkoutDraft {
            steps: vec![],
            ..draft()
        },
        WorkoutDraft {
            name: "".into(),
            ..draft()
        },
        WorkoutDraft {
            steps: vec![step("x", StepKind::Rest, StepEnd::Time(0))],
            ..draft()
        },
        WorkoutDraft {
            steps: vec![step("x", StepKind::Rest, StepEnd::Distance(0))],
            ..draft()
        },
    ];
    for hr in [(10, 150), (130, 300), (160, 140)] {
        cases.push(WorkoutDraft {
            steps: vec![DraftStep {
                hr_target: Some(hr),
                ..step("x", StepKind::Interval, StepEnd::Time(60))
            }],
            ..draft()
        });
    }
    for bad in &cases {
        let e = c.create_workout(bad).await.unwrap_err();
        assert!(matches!(e, Error::InvalidInput(_)), "{bad:?}");
    }
    assert!(matches!(
        c.update_workout("1", &cases[0]).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(s.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn failed_calculate_means_no_add() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/program/calculate"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"5001","message":"bad program"})),
        )
        .mount(&s)
        .await;
    let e = client(&s).create_workout(&draft()).await.unwrap_err();
    assert!(matches!(e, Error::Api { .. }));
    assert_eq!(paths(&s).await, ["/training/program/calculate"]);
}

#[tokio::test]
async fn delete_sends_only_that_id() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/program/delete"))
        .respond_with(reply(Value::Null))
        .mount(&s)
        .await;
    client(&s).delete_workout("42").await.unwrap();
    let body: Value =
        serde_json::from_slice(&s.received_requests().await.unwrap()[0].body).unwrap();
    assert_eq!(body, json!(["42"]));
}

#[tokio::test]
async fn delete_with_empty_id_makes_no_request() {
    let s = MockServer::start().await;
    assert!(matches!(
        client(&s).delete_workout("").await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(s.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn update_keeps_the_id() {
    let s = MockServer::start().await;
    mount_ok(&s).await;
    Mock::given(method("POST"))
        .and(path("/training/program/update"))
        .respond_with(reply(Value::Null))
        .mount(&s)
        .await;
    client(&s).update_workout("9", &draft()).await.unwrap();
    let reqs = s.received_requests().await.unwrap();
    let upd = reqs
        .iter()
        .find(|r| r.url.path() == "/training/program/update")
        .unwrap();
    let body: Value = serde_json::from_slice(&upd.body).unwrap();
    assert_eq!(body["id"], "9");
    assert_eq!(body["duration"], 900);
}

#[tokio::test]
async fn step_kinds_map_to_their_codes() {
    let s = MockServer::start().await;
    mount_ok(&s).await;
    let d = WorkoutDraft {
        steps: vec![
            step("a", StepKind::Warmup, StepEnd::Time(60)),
            step("b", StepKind::Interval, StepEnd::Time(60)),
            step("c", StepKind::Cooldown, StepEnd::Time(60)),
            step("d", StepKind::Rest, StepEnd::Time(60)),
        ],
        ..draft()
    };
    client(&s).create_workout(&d).await.unwrap();
    let body: Value =
        serde_json::from_slice(&s.received_requests().await.unwrap()[0].body).unwrap();
    let codes: Vec<i64> = body["exercises"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["exerciseType"].as_i64().unwrap())
        .collect();
    assert_eq!(codes, [1, 2, 3, 4]);
}
