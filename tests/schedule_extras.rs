//! Tests for schedule extras.
use chrono::NaiveDate;
use coros::{Coros, Error, Region, Session};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path, query_param};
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

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[tokio::test]
async fn summary_is_typed() {
    let s = MockServer::start().await;
    let sum = |load: i64| {
        json!({"actualCount": 1, "actualDistance": "5000", "actualDuration": 1800,
               "actualTrainingLoad": load, "actualAti": 23, "actualCti": 33,
               "planCount": 2, "planDistance": "8000", "planDuration": 2400,
               "planTrainingLoad": 90})
    };
    Mock::given(method("GET"))
        .and(path("/training/schedule/querysum"))
        .and(query_param("startDate", "20261207"))
        .and(query_param("endDate", "20261220"))
        .respond_with(ok(json!({
            "dayTrainSums": [{"happenDay": 20261207, "dayTrainSum": sum(40), "sumByType": []},
                             {"happenDay": "x", "dayTrainSum": sum(1)}, "junk"],
            "todayTrainingSum": sum(7),
            "weekTrains": [{"firstDayInWeek": "20261207", "weekTrainSum": sum(55)}]
        })))
        .expect(1)
        .mount(&s)
        .await;
    let r = client(&s)
        .schedule_summary(d(2026, 12, 7), d(2026, 12, 20))
        .await
        .unwrap();
    assert_eq!(r.days.len(), 1, "bad days and non-objects are skipped");
    assert_eq!(r.days[0].date, d(2026, 12, 7));
    assert_eq!(r.days[0].sum.actual_training_load, Some(40.0));
    assert_eq!(
        r.days[0].sum.actual_distance,
        Some(5000.0),
        "text distance is parsed"
    );
    assert_eq!(r.days[0].sum.plan_duration_s, Some(2400.0));
    assert_eq!(r.today.unwrap().actual_training_load, Some(7.0));
    assert_eq!(r.weeks[0].first_day, d(2026, 12, 7));
    assert_eq!(r.weeks[0].sum.actual_training_load, Some(55.0));
}

#[tokio::test]
async fn an_empty_summary_is_empty() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/training/schedule/querysum"))
        .respond_with(ok(json!({})))
        .mount(&s)
        .await;
    let r = client(&s)
        .schedule_summary(d(2026, 1, 1), d(2026, 1, 2))
        .await
        .unwrap();
    assert!(r.days.is_empty() && r.weeks.is_empty() && r.today.is_none());
}

#[tokio::test]
async fn copy_and_delete_week_send_the_web_apps_query() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/schedule/copyWeek"))
        .and(query_param("sourceFirstDayOfWeek", "20270607"))
        .and(query_param("targetFirstDayOfWeek", "20270614"))
        .respond_with(ok(Value::Null))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/schedule/deleteWeek"))
        .and(query_param("targetFirstDayOfWeek", "20270614"))
        .respond_with(ok(Value::Null))
        .expect(1)
        .mount(&s)
        .await;
    let c = client(&s);
    c.copy_week(d(2027, 6, 7), d(2027, 6, 14)).await.unwrap();
    c.delete_week(d(2027, 6, 14)).await.unwrap();
}

#[tokio::test]
async fn start_and_quit_plan_send_the_web_apps_query() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/schedule/executeSubPlan"))
        .and(query_param("subPlanId", "p1"))
        .and(query_param("startDay", "20270607"))
        .respond_with(ok(Value::Null))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/training/schedule/quitSubPlan"))
        .and(query_param("subPlanId", "r9"))
        .respond_with(ok(Value::Null))
        .expect(1)
        .mount(&s)
        .await;
    let c = client(&s);
    c.start_plan("p1", d(2027, 6, 7)).await.unwrap();
    c.quit_plan("r9").await.unwrap();
}

#[tokio::test]
async fn running_plans_ask_for_status_1() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/training/plan/query"))
        .and(body_json(json!({"statusList": [1]})))
        .respond_with(ok(json!([{"id": "r9", "name": "Run"}, {"name": "no id"}])))
        .expect(1)
        .mount(&s)
        .await;
    let r = client(&s).running_plans().await.unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].id, "r9");
}

#[tokio::test]
async fn bad_input_makes_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    assert!(matches!(
        c.schedule_summary(d(2026, 2, 1), d(2026, 1, 1)).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.copy_week(d(2027, 6, 7), d(2027, 6, 7)).await,
        Err(Error::InvalidInput(_))
    ));
    for id in ["", "../x"] {
        assert!(matches!(
            c.start_plan(id, d(2027, 6, 7)).await,
            Err(Error::InvalidInput(_))
        ));
        assert!(matches!(c.quit_plan(id).await, Err(Error::InvalidInput(_))));
    }
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn rejection_comes_back_as_api() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "1001", "message": "x"})),
        )
        .mount(&s)
        .await;
    let e = client(&s).delete_week(d(2027, 6, 7)).await.unwrap_err();
    assert!(matches!(e, Error::Api { .. }), "{e:?}");
}
