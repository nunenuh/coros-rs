//! Tests for workouts write.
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
        exercise_id: None,
        sets: None,
        rest_secs: None,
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
    assert_eq!(calc["sportType"], 1, "workouts use sport 1 for running");
    let ex = calc["exercises"].as_array().unwrap();
    assert_eq!(ex.len(), 3);
    assert_eq!(ex[0]["name"], "warmup");
    assert_eq!(ex[0]["sortNo"], 16_777_216);
    assert_eq!(ex[2]["sortNo"], 50_331_648);
    assert_eq!(ex[0]["targetType"], 2, "time");
    assert_eq!(ex[0]["targetValue"], 600);
    assert_eq!(ex[1]["targetType"], 5, "distance, in centimetres");
    assert_eq!(ex[1]["targetValue"], 300_000);
    assert_eq!(ex[1]["intensityType"], 2, "heart rate");
    assert_eq!(ex[1]["intensityValue"], 130_000);
    assert_eq!(ex[1]["intensityValueExtend"], 150_000);
    assert_eq!(ex[1]["intensityMultiplier"], 1000);
    assert_eq!(ex[0]["intensityType"], 0, "no target");
    assert_eq!(ex[0]["restType"], 3, "no automatic rest");
    assert_eq!(ex[0]["restValue"], 0);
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
            name: String::new(),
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
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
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
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn update_keeps_the_saved_program_and_replaces_name_and_steps() {
    let s = MockServer::start().await;
    mount_ok(&s).await;
    Mock::given(method("GET"))
        .and(path("/training/program/detail"))
        .respond_with(reply(json!({
            "id": "9", "name": "old", "sportType": 1, "pbVersion": 5, "region": 1,
            "exercises": [{"name": "old step"}, {"name": "another"}]
        })))
        .mount(&s)
        .await;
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
    assert_eq!(body["name"], "Easy 3");
    assert_eq!(body["pbVersion"], 5, "other saved fields are kept");
    assert_eq!(body["exercises"].as_array().unwrap().len(), 3);
    assert_eq!(body["exercises"][0]["name"], "warmup");
    assert_eq!(body["duration"], 900);
}

#[tokio::test]
async fn only_supported_sports_are_accepted() {
    let s = MockServer::start().await;
    let d = WorkoutDraft {
        sport: SportType::PoolSwim,
        ..draft()
    };
    let c = client(&s);
    assert!(matches!(
        c.create_workout(&d).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        c.update_workout("1", &d).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn huge_steps_are_refused() {
    let s = MockServer::start().await;
    let c = client(&s);
    for end in [StepEnd::Time(1_000_000), StepEnd::Distance(u32::MAX)] {
        let d = WorkoutDraft {
            steps: vec![step("x", StepKind::Interval, end)],
            ..draft()
        };
        assert!(matches!(
            c.create_workout(&d).await.unwrap_err(),
            Error::InvalidInput(_)
        ));
    }
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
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
    let origins: Vec<String> = body["exercises"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["originId"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        origins,
        [
            "425895398452936705",
            "426109589008859136",
            "425895456971866112",
            "425895332954685440"
        ]
    );
}

mod copy_estimate {
    use chrono::NaiveDate;
    use coros::{Coros, Error, Region, Session};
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

    fn ok(data: Value) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "data": data}))
    }

    async fn program(s: &MockServer) {
        Mock::given(method("GET"))
            .and(path("/training/program/detail"))
            .and(query_param("id", "w1"))
            .respond_with(ok(json!({"id": "w1", "name": "Old", "pbVersion": 4,
                                    "exercises": [{"sortNo": 1}]})))
            .mount(s)
            .await;
    }

    async fn sent(s: &MockServer, p: &str) -> Value {
        let reqs = s.received_requests().await.unwrap();
        let r = reqs.iter().find(|r| r.url.path() == p).expect("request");
        serde_json::from_slice(&r.body).unwrap()
    }

    #[tokio::test]
    async fn copy_sends_the_program_with_the_new_name() {
        let s = MockServer::start().await;
        program(&s).await;
        Mock::given(method("POST"))
            .and(path("/training/program/copy"))
            .and(query_param("id", "w1"))
            .and(query_param("region", "1"))
            .respond_with(ok(json!({"id": "w2"})))
            .expect(1)
            .mount(&s)
            .await;
        let id = client(&s).copy_workout("w1", " Copy ").await.unwrap();
        assert_eq!(id, "w2");
        let b = sent(&s, "/training/program/copy").await;
        assert_eq!(b["name"], "Copy");
        assert_eq!(b["exercises"][0]["sortNo"], 1);
    }

    #[tokio::test]
    async fn copy_accepts_a_plain_id_reply() {
        let s = MockServer::start().await;
        program(&s).await;
        Mock::given(method("POST"))
            .and(path("/training/program/copy"))
            .respond_with(ok(json!("w9")))
            .mount(&s)
            .await;
        assert_eq!(client(&s).copy_workout("w1", "x").await.unwrap(), "w9");
    }

    #[tokio::test]
    async fn estimate_sends_entity_and_program_and_reads_the_totals() {
        let s = MockServer::start().await;
        program(&s).await;
        Mock::given(method("POST"))
            .and(path("/training/program/estimate"))
            .respond_with(ok(json!({"distance": 1000, "distanceDisplayUnit": 1,
                "duration": 600, "trainingLoad": 40, "sets": 1, "pitch": 0,
                "currentDaySum": {"trainingLoad": 40}})))
            .expect(1)
            .mount(&s)
            .await;
        let day = NaiveDate::from_ymd_opt(2030, 5, 6).unwrap();
        let e = client(&s).estimate_workout("w1", day).await.unwrap();
        assert_eq!(e.distance, Some(1000.0));
        assert_eq!(e.duration_s, Some(600.0));
        assert_eq!(e.training_load, Some(40.0));
        assert_eq!(e.distance_display_unit, Some(1));
        assert_eq!(e.raw["currentDaySum"]["trainingLoad"], 40);
        let b = sent(&s, "/training/program/estimate").await;
        assert_eq!(b["entity"]["happenDay"], "20300506");
        assert_eq!(b["program"]["id"], "w1");
    }

    #[tokio::test]
    async fn bad_input_makes_no_request() {
        let s = MockServer::start().await;
        let c = client(&s);
        let day = NaiveDate::from_ymd_opt(2030, 5, 6).unwrap();
        for name in ["", "  "] {
            assert!(matches!(
                c.copy_workout("w1", name).await,
                Err(Error::InvalidInput(_))
            ));
        }
        assert!(matches!(
            c.copy_workout("../x", "ok").await,
            Err(Error::InvalidInput(_))
        ));
        assert!(matches!(
            c.estimate_workout("", day).await,
            Err(Error::InvalidInput(_))
        ));
        assert_eq!(s.received_requests().await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn rejection_comes_back_as_api() {
        let s = MockServer::start().await;
        program(&s).await;
        Mock::given(method("POST"))
            .and(path("/training/program/copy"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"result": "1001", "message": "x"})),
            )
            .mount(&s)
            .await;
        let e = client(&s).copy_workout("w1", "x").await.unwrap_err();
        assert!(matches!(e, Error::Api { .. }), "{e:?}");
    }
}

mod sports {
    use super::*;

    fn lift(id: &str) -> DraftStep {
        DraftStep {
            exercise_id: Some(id.into()),
            sets: Some(3),
            rest_secs: Some(45),
            ..step("lift", StepKind::Interval, StepEnd::Reps(10))
        }
    }

    fn strength(steps: Vec<DraftStep>) -> WorkoutDraft {
        WorkoutDraft {
            name: "Legs".into(),
            sport: SportType::Strength,
            steps,
        }
    }

    async fn first_body(s: &MockServer) -> Value {
        let r = s.received_requests().await.unwrap();
        let r = r
            .iter()
            .find(|r| r.url.path() == "/training/program/calculate")
            .unwrap();
        serde_json::from_slice(&r.body).unwrap()
    }

    #[tokio::test]
    async fn bike_drafts_use_sport_2_and_the_bike_catalogue() {
        let s = MockServer::start().await;
        mount_ok(&s).await;
        let d = WorkoutDraft {
            sport: SportType::IndoorBike,
            ..draft()
        };
        client(&s).create_workout(&d).await.unwrap();
        let b = first_body(&s).await;
        assert_eq!(b["sportType"], 2);
        let ex = b["exercises"].as_array().unwrap();
        assert!(ex.iter().all(|e| e["sportType"] == 2));
        assert_eq!(ex[1]["overview"], "sid_bike_dist_speed");
        assert_eq!(ex[1]["targetValue"], 300_000);
        assert_eq!(ex[1]["intensityType"], 2);
    }

    #[tokio::test]
    async fn strength_lift_is_copied_from_the_catalogue_with_sets_reps_rest() {
        let s = MockServer::start().await;
        mount_ok(&s).await;
        Mock::given(method("GET"))
            .and(path("/training/exercise/query"))
            .respond_with(reply(json!([
                {"id": "5", "sportType": 4, "exerciseType": 2, "name": "T1001",
                 "overview": "sid_strength_squat", "createTimestamp": 1, "userId": "u",
                 "restType": 1, "restValue": 30, "targetType": 3, "targetValue": 12, "sets": 1},
                {"id": "6", "sportType": 1, "exerciseType": 2}
            ])))
            .mount(&s)
            .await;
        let d = strength(vec![
            step("w", StepKind::Warmup, StepEnd::Time(300)),
            lift("5"),
        ]);
        client(&s).create_workout(&d).await.unwrap();
        let b = first_body(&s).await;
        assert_eq!(b["sportType"], 4);
        let ex = b["exercises"].as_array().unwrap();
        assert_eq!(ex[0]["overview"], "sid_strength_warm_up");
        let l = &ex[1];
        assert_eq!(l["originId"], "5");
        assert_eq!(l["overview"], "sid_strength_squat");
        assert_eq!(
            (l["targetType"].clone(), l["targetValue"].clone()),
            (json!(3), json!(10))
        );
        assert_eq!(
            (l["sets"].clone(), l["restValue"].clone()),
            (json!(3), json!(45))
        );
        assert!(l.get("id").is_none() && l.get("userId").is_none());
        assert_eq!(l["sortNo"], 33_554_432);
    }

    #[tokio::test]
    async fn bad_strength_drafts_are_refused() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/training/exercise/query"))
            .respond_with(reply(json!([])))
            .mount(&s)
            .await;
        let c = client(&s);
        let no_id = DraftStep {
            exercise_id: None,
            ..lift("5")
        };
        let cases = [
            strength(vec![no_id]),
            strength(vec![step("x", StepKind::Interval, StepEnd::Time(60))]),
            strength(vec![step("x", StepKind::Warmup, StepEnd::Reps(5))]),
            WorkoutDraft {
                steps: vec![step("x", StepKind::Interval, StepEnd::Reps(5))],
                ..draft()
            },
            strength(vec![DraftStep {
                sets: Some(100),
                ..lift("5")
            }]),
            strength(vec![DraftStep {
                rest_secs: Some(3601),
                ..lift("5")
            }]),
            strength(vec![DraftStep {
                end: StepEnd::Reps(0),
                ..lift("5")
            }]),
            WorkoutDraft {
                sport: SportType::PoolSwim,
                ..draft()
            },
        ];
        for bad in &cases {
            let e = c.create_workout(bad).await.unwrap_err();
            assert!(matches!(e, Error::InvalidInput(_)), "{bad:?}");
        }
        assert_eq!(s.received_requests().await.unwrap().len(), 0);
        let e = c
            .create_workout(&strength(vec![lift("9")]))
            .await
            .unwrap_err();
        assert!(matches!(e, Error::InvalidInput(_)), "unknown exercise id");
    }
}
