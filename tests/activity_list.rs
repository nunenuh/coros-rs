//! Tests for activity list.
use chrono::NaiveDate;
use coros::{ActivityQuery, Coros, Error, Region, Session, SportType};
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

fn item(i: u64) -> Value {
    json!({"labelId": i.to_string(), "name": format!("a{i}"), "sportType": 100, "date": 20260101,
           "startTime": 1000, "endTime": 2000, "totalTime": 600, "distance": 5000, "avgHr": 150,
           "calorie": 512000, "trainingLoad": 80, "ascent": 10, "descent": 12, "extraKey": 1})
}

/// Mount pages for `total` items at `size` per page; `report_pages` = whether totalPage is sent.
async fn mount_pages(s: &MockServer, total: u64, size: u64, report_pages: bool) {
    let pages = total.div_ceil(size).max(1);
    for p in 1..=pages + 1 {
        let lo = (p - 1) * size;
        let hi = (p * size).min(total);
        let items: Vec<Value> = if lo < total {
            (lo..hi).map(item).collect()
        } else {
            vec![]
        };
        let mut data = json!({"dataList": items, "count": total});
        if report_pages {
            data["totalPage"] = json!(pages);
        }
        Mock::given(method("GET"))
            .and(path("/activity/query"))
            .and(query_param("pageNumber", p.to_string()))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":data})),
            )
            .mount(s)
            .await;
    }
}

async fn requests(s: &MockServer) -> usize {
    s.received_requests().await.unwrap().len()
}

fn q(size: u16) -> ActivityQuery {
    ActivityQuery {
        page_size: size,
        ..Default::default()
    }
}

#[tokio::test]
async fn three_pages_in_order() {
    let s = MockServer::start().await;
    mount_pages(&s, 250, 100, true).await;
    let all = client(&s).activities(&q(100)).await.unwrap();
    assert_eq!(all.len(), 250);
    assert_eq!(all[0].label_id, "0");
    assert_eq!(all[249].label_id, "249");
    assert_eq!(requests(&s).await, 3);
}

#[tokio::test]
async fn exact_multiple_stops_at_total_page() {
    let s = MockServer::start().await;
    mount_pages(&s, 200, 100, true).await;
    assert_eq!(client(&s).activities(&q(100)).await.unwrap().len(), 200);
    assert_eq!(requests(&s).await, 2);
}

#[tokio::test]
async fn without_total_page_an_empty_page_ends_it() {
    let s = MockServer::start().await;
    mount_pages(&s, 200, 100, false).await;
    assert_eq!(client(&s).activities(&q(100)).await.unwrap().len(), 200);
    assert_eq!(requests(&s).await, 3);
}

#[tokio::test]
async fn empty_account_is_one_call() {
    let s = MockServer::start().await;
    mount_pages(&s, 0, 100, true).await;
    assert_eq!(client(&s).activities(&q(100)).await.unwrap().len(), 0);
    assert_eq!(requests(&s).await, 1);
}

#[tokio::test]
async fn filters_are_sent_as_day_ints_and_codes() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/activity/query"))
        .and(query_param("startDay", "20260101"))
        .and(query_param("endDay", "20260131"))
        .and(query_param("modeList", "102,100"))
        .and(query_param("size", "50"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"0000","data":{"dataList":[]}})),
        )
        .expect(1)
        .mount(&s)
        .await;
    let query = ActivityQuery {
        from: NaiveDate::from_ymd_opt(2026, 1, 1),
        to: NaiveDate::from_ymd_opt(2026, 1, 31),
        sports: vec![SportType::TrailRun, SportType::Run],
        page_size: 50,
    };
    client(&s).activities(&query).await.unwrap();
}

#[tokio::test]
async fn bad_range_and_sizes_make_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    let bad = ActivityQuery {
        from: NaiveDate::from_ymd_opt(2026, 2, 1),
        to: NaiveDate::from_ymd_opt(2026, 1, 1),
        ..Default::default()
    };
    assert!(matches!(
        c.activities(&bad).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        c.activities(&q(0)).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        c.activities(&q(201)).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(requests(&s).await, 0);
}

#[tokio::test]
async fn fields_are_typed_and_extra_is_kept() {
    let s = MockServer::start().await;
    mount_pages(&s, 1, 100, true).await;
    let a = &client(&s).activities(&q(100)).await.unwrap()[0];
    assert_eq!(a.sport, SportType::Run);
    assert_eq!(a.date, Some(20260101));
    assert_eq!(a.distance_m, Some(5000.0));
    assert_eq!(a.duration_s, Some(600.0));
    assert_eq!(a.avg_hr_bpm, Some(150.0));
    assert_eq!(a.training_load, Some(80.0));
    assert_eq!(a.calories_cal, Some(512000.0));
    assert_eq!(a.calories_kcal(), Some(512.0));
    assert_eq!(a.extra["extraKey"], json!(1));
}

#[tokio::test]
async fn big_numeric_id_is_kept_exactly() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"result":"0000","data":{"dataList":[{"labelId":476543210987654321}],"totalPage":1}}"#,
        ))
        .mount(&s)
        .await;
    let all = client(&s).activities(&q(100)).await.unwrap();
    assert_eq!(all[0].label_id, "476543210987654321");
}

#[tokio::test]
async fn endless_full_pages_stop_at_the_cap() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"0000","data":{"dataList":[item(1)]}})),
        )
        .mount(&s)
        .await;
    let e = client(&s).activities(&q(1)).await.unwrap_err();
    assert!(matches!(e, Error::PageLimit));
    assert_eq!(requests(&s).await, 1000);
}

#[tokio::test]
async fn single_page_api_returns_page_info() {
    let s = MockServer::start().await;
    mount_pages(&s, 250, 100, true).await;
    let p = client(&s).activities_page(&q(100), 3).await.unwrap();
    assert_eq!(p.items.len(), 50);
    assert_eq!(p.count, Some(250));
    assert_eq!(p.total_pages, Some(3));
}

#[tokio::test]
async fn short_page_ends_it_even_without_total_page() {
    let s = MockServer::start().await;
    mount_pages(&s, 150, 100, false).await;
    assert_eq!(client(&s).activities(&q(100)).await.unwrap().len(), 150);
    assert_eq!(requests(&s).await, 2);
}
