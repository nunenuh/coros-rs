//! Tests for health sleep.
use chrono::NaiveDate;
use coros::{Coros, Error, Region, Session};
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .credentials("me@example.com", "pw")
        .session(Session::new("webtok", "u"))
        .build()
        .unwrap()
}

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn login_ok(token: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "result": "0000", "message": "OK", "data": {"accessToken": token}
    }))
}

fn sleep_reply() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "result": "0000", "message": "OK",
        "data": {"statisticData": {"dayDataList": [
            {"happenDay": 20261202, "performance": 80,
             "sleepData": {"totalSleepTime": 420, "deepTime": 90, "lightTime": 200,
                           "eyeTime": 100, "wakeTime": 30, "shortSleepTime": 25,
                           "avgHeartRate": 55, "minHeartRate": 48, "maxHeartRate": 70}},
            {"happenDay": 20261201, "performance": -1,
             "sleepData": {"totalSleepTime": 309, "deepTime": 100, "lightTime": 146,
                           "eyeTime": 63, "wakeTime": 9, "shortSleepTime": 0}},
            {"happenDay": 20261203, "sleepData": {}},
            {"happenDay": "bad", "sleepData": {"totalSleepTime": 1}}
        ]}}
    }))
}

async fn mount_login(s: &MockServer, token: &str) {
    Mock::given(method("POST"))
        .and(path("/coros/user/login"))
        .and(body_partial_json(
            json!({"accountType": 2, "clientType": 1}),
        ))
        .respond_with(login_ok(token))
        .mount(s)
        .await;
}

#[tokio::test]
async fn reads_nights_sorted_with_stages() {
    let s = MockServer::start().await;
    mount_login(&s, "mobtok").await;
    Mock::given(method("POST"))
        .and(path("/coros/data/statistic/daily"))
        .and(header("accesstoken", "mobtok"))
        .and(body_partial_json(json!({
            "allDeviceSleep": 1, "dataType": [5], "startTime": 20261201, "endTime": 20261203,
            "statisticType": 1
        })))
        .respond_with(sleep_reply())
        .expect(1)
        .mount(&s)
        .await;
    let nights = client(&s)
        .sleep(day(2026, 12, 1), day(2026, 12, 3))
        .await
        .unwrap();
    // The bad-date row is skipped; the empty night keeps its date with no numbers.
    assert_eq!(nights.len(), 3);
    assert_eq!(nights[0].date, day(2026, 12, 1));
    assert_eq!(nights[0].total_minutes, Some(309.0));
    assert_eq!(nights[0].deep_minutes, Some(100.0));
    assert_eq!(nights[0].light_minutes, Some(146.0));
    assert_eq!(nights[0].rem_minutes, Some(63.0));
    assert_eq!(nights[0].awake_minutes, Some(9.0));
    assert_eq!(nights[0].score, None); // -1 means no score
    assert_eq!(nights[1].date, day(2026, 12, 2));
    assert_eq!(nights[1].nap_minutes, Some(25.0));
    assert_eq!(nights[1].avg_hr_bpm, Some(55.0));
    assert_eq!(nights[1].min_hr_bpm, Some(48.0));
    assert_eq!(nights[1].max_hr_bpm, Some(70.0));
    assert_eq!(nights[1].score, Some(80.0));
    assert_eq!(nights[2].date, day(2026, 12, 3));
    assert_eq!(nights[2].total_minutes, None);
    assert_eq!(nights[1].raw["happenDay"], 20261202);
}

#[tokio::test]
async fn mobile_login_runs_once_for_two_calls() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/coros/user/login"))
        .respond_with(login_ok("mobtok"))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/coros/data/statistic/daily"))
        .respond_with(sleep_reply())
        .mount(&s)
        .await;
    let c = client(&s);
    c.sleep(day(2026, 12, 1), day(2026, 12, 3)).await.unwrap();
    c.sleep(day(2026, 12, 1), day(2026, 12, 3)).await.unwrap();
}

#[tokio::test]
async fn expired_mobile_token_logs_in_again_once() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/coros/user/login"))
        .respond_with(login_ok("mobtok"))
        .expect(2)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/coros/data/statistic/daily"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "1019", "message": "x"})),
        )
        .up_to_n_times(1)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/coros/data/statistic/daily"))
        .respond_with(sleep_reply())
        .mount(&s)
        .await;
    let n = client(&s)
        .sleep(day(2026, 12, 1), day(2026, 12, 3))
        .await
        .unwrap();
    assert_eq!(n.len(), 3);
}

#[tokio::test]
async fn bad_mobile_login_is_bad_credentials() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/coros/user/login"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "1030", "message": "bad"})),
        )
        .mount(&s)
        .await;
    let e = client(&s)
        .sleep(day(2026, 12, 1), day(2026, 12, 3))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::BadCredentials), "{e:?}");
}

#[tokio::test]
async fn login_without_a_token_is_an_error() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/coros/user/login"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":{}})))
        .mount(&s)
        .await;
    let e = client(&s)
        .sleep(day(2026, 12, 1), day(2026, 12, 3))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Api { .. }), "{e:?}");
}

#[tokio::test]
async fn needs_credentials_and_a_sane_range() {
    let s = MockServer::start().await;
    let no_creds = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    let e = no_creds
        .sleep(day(2026, 12, 1), day(2026, 12, 3))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)), "{e:?}");
    let c = client(&s);
    assert!(matches!(
        c.sleep(day(2026, 12, 3), day(2026, 12, 1)).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.sleep(day(2020, 1, 1), day(2026, 12, 1)).await,
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn empty_range_gives_no_nights() {
    let s = MockServer::start().await;
    mount_login(&s, "mobtok").await;
    Mock::given(method("POST"))
        .and(path("/coros/data/statistic/daily"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "result": "0000", "data": {"statisticData": {}}
        })))
        .mount(&s)
        .await;
    let n = client(&s)
        .sleep(day(2026, 12, 1), day(2026, 12, 1))
        .await
        .unwrap();
    assert_eq!(n.len(), 0);
}

#[tokio::test]
async fn login_body_is_encrypted_not_plain() {
    let s = MockServer::start().await;
    mount_login(&s, "mobtok").await;
    Mock::given(method("POST"))
        .and(path("/coros/data/statistic/daily"))
        .respond_with(sleep_reply())
        .mount(&s)
        .await;
    client(&s)
        .sleep(day(2026, 12, 1), day(2026, 12, 3))
        .await
        .unwrap();
    let reqs = s.received_requests().await.unwrap();
    let login = reqs
        .iter()
        .find(|r| r.url.path() == "/coros/user/login")
        .unwrap();
    let body = String::from_utf8_lossy(&login.body).into_owned();
    assert!(!body.contains("me@example.com"), "{body}");
    assert!(!body.contains("\"pw\""), "{body}");
    let v: serde_json::Value = serde_json::from_slice(&login.body).unwrap();
    let key = v["appKey"].as_str().unwrap();
    assert_eq!(key.len(), 16);
    assert!(key.bytes().all(|b| b.is_ascii_digit()));
    assert!(v["account"].as_str().unwrap().ends_with('\n'));
    assert!(v["pwd"].as_str().unwrap().ends_with('\n'));
}
