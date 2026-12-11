//! Tests for dashboard detail.
use coros::{Coros, Error, Region, Session, SportType};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn serve(p: &str, data: Value) -> (MockServer, Coros) {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(p))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "data": data})),
        )
        .expect(1)
        .mount(&s)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    (s, c)
}

fn detail() -> Value {
    json!({
        "detailList": [
            {"happenDay": 20261210, "ati": 23.0, "cti": 33, "tib": 10.0, "tiredRate": 33.0,
             "tiredRateNew": -10.0, "trainingLoad": 120, "t7d": 300, "t28d": 1001,
             "vo2max": 55, "staminaLevel": 71.5, "lthr": 170, "ltsp": 330,
             "distance": 12000.5, "duration": 3600, "cycleVo2max": 0, "extra": 1},
            "junk",
            {"happenDay": "20261211", "ati": "24"}
        ],
        "summaryInfo": {"ati": 23, "cti": 33, "tiredRate": 33, "tiredRateNew": -10,
                        "trainingLoadRatio": 0.69, "trainingLoadRatioState": 2,
                        "recomendTlInDays": 0},
        "sportDataList": [{"labelId": "482088091752890770", "sportType": 100, "mode": 8,
                           "distance": 1496.34, "duration": 2747, "avgHeartRate": 81,
                           "trainingLoad": 12, "totalElevation": 2}, 5]
    })
}

#[tokio::test]
async fn detail_is_typed_per_day() {
    let (_s, c) = serve("/dashboard/detail/query", detail()).await;
    let d = c.dashboard_detail().await.unwrap();
    assert_eq!(d.days.len(), 2, "non-objects are skipped");
    let x = &d.days[0];
    assert_eq!(x.day, Some(20_261_210));
    assert_eq!(x.ati, Some(23.0));
    assert_eq!(x.cti, Some(33.0));
    assert_eq!(x.training_load, Some(120.0));
    assert_eq!(x.t7d, Some(300.0));
    assert_eq!(x.t28d, Some(1001.0));
    assert_eq!(x.tib, Some(10.0));
    assert_eq!(x.tired_rate, Some(33.0));
    assert_eq!(x.vo2max, Some(55.0));
    assert_eq!(x.stamina_level, Some(71.5));
    assert_eq!(x.distance_m, Some(12000.5));
    assert_eq!(x.duration_s, Some(3600.0));
    assert_eq!(x.raw["extra"], 1, "unknown keys stay in raw");
    assert_eq!(
        d.days[1].day,
        Some(20_261_211),
        "numeric strings are accepted"
    );
    assert_eq!(d.days[1].ati, Some(24.0));
    let s = d.summary.unwrap();
    assert_eq!(s.training_load_ratio, Some(0.69));
    assert_eq!(s.training_load_ratio_state, Some(2));
    assert_eq!(d.activities.len(), 1);
    assert_eq!(d.activities[0].label_id, "482088091752890770");
    assert_eq!(d.activities[0].sport, SportType::from_code(100));
    assert_eq!(d.activities[0].distance_m, Some(1496.34));
    assert_eq!(d.activities[0].avg_hr_bpm, Some(81.0));
}

#[tokio::test]
async fn an_empty_detail_is_empty() {
    let (_s, c) = serve("/dashboard/detail/query", json!({})).await;
    let d = c.dashboard_detail().await.unwrap();
    assert!(d.days.is_empty() && d.activities.is_empty() && d.summary.is_none());
}

#[tokio::test]
async fn cycle_records_are_typed() {
    let (_s, c) = serve(
        "/dashboard/queryCycleRecord",
        json!({"allRecordList": [
            {"type": 1, "recordList": [
                {"type": 101, "record": 22380, "sportType": 203, "mode": 9, "subMode": 6,
                 "labelId": "42", "happenDay": 20261201, "labelIndex": 0},
                {"type": 13, "record": 5037}, 7]},
            {"type": 2, "recordList": []},
            "junk"
        ]}),
    )
    .await;
    let r = c.cycle_records().await.unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].cycle, 1);
    assert_eq!(r[0].records.len(), 2);
    let a = &r[0].records[0];
    assert_eq!(a.kind, 101);
    assert_eq!(a.value, Some(22380.0));
    assert_eq!(a.label_id.as_deref(), Some("42"));
    assert_eq!(a.day, Some(20_261_201));
    assert_eq!(a.sport, Some(SportType::from_code(203)));
    assert_eq!(r[0].records[1].sport, None);
    assert_eq!(r[1].records.len(), 0);
}

#[tokio::test]
async fn token_expiry_is_reported() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "1019", "message": "x"})),
        )
        .mount(&s)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    assert!(matches!(
        c.dashboard_detail().await,
        Err(Error::TokenInvalid)
    ));
    assert!(matches!(c.cycle_records().await, Err(Error::TokenInvalid)));
}
