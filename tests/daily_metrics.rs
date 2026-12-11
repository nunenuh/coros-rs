//! Tests for daily metrics.
use chrono::{Datelike, Duration, NaiveDate};
use coros::{Coros, Error, Region, Session};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn int(date: NaiveDate) -> i64 {
    date.year() as i64 * 10000 + date.month() as i64 * 100 + date.day() as i64
}

fn parse(v: &str) -> NaiveDate {
    NaiveDate::parse_from_str(v, "%Y%m%d").unwrap()
}

/// Answers with one row per requested day, plus one extra row for the day before `startDay`
/// (to mimic servers that overlap at the edges).
struct Days;
impl Respond for Days {
    fn respond(&self, r: &Request) -> ResponseTemplate {
        let q: std::collections::HashMap<_, _> = r.url.query_pairs().into_owned().collect();
        let (a, b) = (parse(&q["startDay"]), parse(&q["endDay"]));
        let mut rows = vec![json!({"happenDay": int(a - Duration::days(1)), "trainingLoad": 1})];
        let mut cur = a;
        while cur <= b {
            rows.push(
                json!({"happenDay": int(cur), "trainingLoad": 10, "avgSleepHrv": 60, "rhr": 50}),
            );
            cur += Duration::days(1);
        }
        ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":{"dayList": rows}}))
    }
}

async fn setup() -> (MockServer, Coros) {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/analyse/dayDetail/query"))
        .respond_with(Days)
        .mount(&s)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    (s, c)
}

async fn calls(s: &MockServer) -> usize {
    s.received_requests().await.unwrap().len()
}

#[tokio::test]
async fn thirty_days_is_one_request_with_typed_rows() {
    let (s, c) = setup().await;
    let rows = c
        .daily_metrics(d(2026, 1, 1), d(2026, 1, 30))
        .await
        .unwrap();
    assert_eq!(calls(&s).await, 1);
    assert_eq!(
        rows.len(),
        31,
        "30 days plus the overlap day the server adds"
    );
    let r = rows.iter().find(|r| r.date == d(2026, 1, 15)).unwrap();
    assert_eq!(r.training_load, Some(10.0));
    assert_eq!(r.hrv_ms, Some(60.0));
    assert_eq!(r.resting_hr_bpm, Some(50.0));
    assert_eq!(r.raw["rhr"], json!(50));
}

#[tokio::test]
async fn a_year_is_three_requests_sorted_without_duplicates() {
    let (s, c) = setup().await;
    let rows = c
        .daily_metrics(d(2026, 1, 1), d(2026, 12, 31))
        .await
        .unwrap();
    assert_eq!(calls(&s).await, 3);
    assert!(
        rows.windows(2).all(|w| w[0].date < w[1].date),
        "sorted and unique"
    );
    let days: Vec<_> = rows.iter().filter(|r| r.date >= d(2026, 1, 1)).collect();
    assert_eq!(days.len(), 365);
    let edge = d(2026, 1, 1) + Duration::days(167);
    let r = rows.iter().find(|r| r.date == edge).unwrap();
    assert_eq!(
        r.training_load,
        Some(10.0),
        "the real row wins over the overlap row"
    );
}

#[tokio::test]
async fn range_edges_168_and_169_days() {
    let (s, c) = setup().await;
    c.daily_metrics(d(2026, 1, 1), d(2026, 1, 1) + Duration::days(167))
        .await
        .unwrap();
    assert_eq!(calls(&s).await, 1);
    c.daily_metrics(d(2026, 1, 1), d(2026, 1, 1) + Duration::days(168))
        .await
        .unwrap();
    assert_eq!(calls(&s).await, 3, "1 + 2");
}

#[tokio::test]
async fn request_dates_are_yyyymmdd() {
    let (s, c) = setup().await;
    c.daily_metrics(d(2026, 3, 5), d(2026, 3, 9)).await.unwrap();
    let r = &s.received_requests().await.unwrap()[0];
    let q: std::collections::HashMap<_, _> = r.url.query_pairs().into_owned().collect();
    assert_eq!(q["startDay"], "20260305");
    assert_eq!(q["endDay"], "20260309");
}

#[tokio::test]
async fn from_after_to_makes_no_request() {
    let (s, c) = setup().await;
    let e = c
        .daily_metrics(d(2026, 2, 1), d(2026, 1, 1))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)));
    assert_eq!(calls(&s).await, 0);
}

#[tokio::test]
async fn rows_without_a_valid_date_are_skipped() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":{"dayList":[
            {"trainingLoad": 5}, {"happenDay": "bad"}, {"happenDay": 20260102, "trainingLoad": 7}, 3
        ]}})))
        .mount(&s)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    let rows = c.daily_metrics(d(2026, 1, 1), d(2026, 1, 5)).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].date, d(2026, 1, 2));
}

#[tokio::test]
async fn a_range_ending_at_the_last_representable_date_does_not_panic() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/analyse/dayDetail/query"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"0000","data":{"dayList":[]}})),
        )
        .mount(&s)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    let to = NaiveDate::MAX;
    let from = to - Duration::days(3);
    let _ = c.daily_metrics(from, to).await;
}
