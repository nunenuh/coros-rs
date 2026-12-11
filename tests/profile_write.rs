//! Tests for profile write.
use chrono::NaiveDate;
use coros::{ClimbConfig, Coros, Error, ProfileUpdate, Region, Session};
use serde_json::json;
use wiremock::matchers::{header_regex, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap()
}

async fn mount(s: &MockServer, p: &str) {
    Mock::given(method("POST"))
        .and(path(p))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "message": "OK"})),
        )
        .mount(s)
        .await;
}

/// The text of one multipart field, or None.
fn field(body: &[u8], name: &str) -> Option<String> {
    let text = String::from_utf8_lossy(body).into_owned();
    let key = format!("name=\"{name}\"\r\n\r\n");
    let start = text.find(&key)? + key.len();
    let end = text[start..].find("\r\n--")? + start;
    Some(text[start..end].to_string())
}

async fn sent(s: &MockServer, p: &str) -> Vec<u8> {
    let reqs = s.received_requests().await.unwrap();
    reqs.iter()
        .find(|r| r.url.path() == p)
        .unwrap()
        .body
        .clone()
}

#[tokio::test]
async fn ftp_is_sent_with_its_zone_ratios_as_a_multipart_form() {
    let s = MockServer::start().await;
    mount(&s, "/account/update").await;
    Mock::given(method("POST"))
        .and(path("/account/update"))
        .and(header_regex("content-type", "multipart/form-data"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"0000"})))
        .mount(&s)
        .await;
    client(&s)
        .update_profile(&ProfileUpdate::new().ftp(200.0, &[(0, 56.0), (1, 75.5)]))
        .await
        .unwrap();
    let b = sent(&s, "/account/update").await;
    assert_eq!(field(&b, "ftp").as_deref(), Some("200"));
    assert_eq!(
        field(&b, "cyclePowerZone").as_deref(),
        Some(r#"[{"index":0,"ratio":56},{"index":1,"ratio":75.5}]"#)
    );
    assert_eq!(field(&b, "lthr"), None, "only the asked fields are sent");
}

#[tokio::test]
async fn heart_rate_bases_set_their_zone_type() {
    let s = MockServer::start().await;
    mount(&s, "/account/update").await;
    let c = client(&s);
    c.update_profile(&ProfileUpdate::new().lthr(165.0, &[(0, 80.0)]))
        .await
        .unwrap();
    c.update_profile(&ProfileUpdate::new().max_hr(190.0, &[(0, 50.0)]))
        .await
        .unwrap();
    c.update_profile(&ProfileUpdate::new().resting_hr(190.0, 48.0, &[(0, 59.0)]))
        .await
        .unwrap();
    let reqs = s.received_requests().await.unwrap();
    let b = |i: usize| reqs[i].body.clone();
    assert_eq!(field(&b(0), "hrZoneType").as_deref(), Some("3"));
    assert_eq!(field(&b(0), "lthr").as_deref(), Some("165"));
    assert_eq!(
        field(&b(0), "lthrZone").as_deref(),
        Some(r#"[{"index":0,"ratio":80}]"#)
    );
    assert_eq!(field(&b(0), "hasHrCalibrated").as_deref(), Some("1"));
    assert_eq!(field(&b(1), "hrZoneType").as_deref(), Some("1"));
    assert_eq!(field(&b(1), "maxHr").as_deref(), Some("190"));
    assert_eq!(
        field(&b(1), "maxHrZone").as_deref(),
        Some(r#"[{"index":0,"ratio":50}]"#)
    );
    assert_eq!(field(&b(1), "hasHrCalibrated").as_deref(), Some("1"));
    assert_eq!(field(&b(2), "hrZoneType").as_deref(), Some("2"));
    assert_eq!(field(&b(2), "rhr").as_deref(), Some("48"));
    assert_eq!(
        field(&b(2), "rhrZone").as_deref(),
        Some(r#"[{"index":0,"ratio":59}]"#)
    );
    assert_eq!(field(&b(2), "hasHrCalibrated"), None);
}

#[tokio::test]
async fn threshold_pace_and_personal_fields() {
    let s = MockServer::start().await;
    mount(&s, "/account/update").await;
    let upd = ProfileUpdate::new()
        .threshold_pace(285.0, &[(0, 77.0), (3, 100.0)])
        .nickname("  Runner ")
        .birthday(NaiveDate::from_ymd_opt(1990, 1, 5).unwrap())
        .country_code("ID")
        .height_cm(170.0)
        .weight_kg(65.5)
        .metric(true);
    client(&s).update_profile(&upd).await.unwrap();
    let b = sent(&s, "/account/update").await;
    assert_eq!(field(&b, "ltsp").as_deref(), Some("285"));
    assert_eq!(
        field(&b, "ltspZone").as_deref(),
        Some(r#"[{"index":0,"ratio":77},{"index":3,"ratio":100}]"#)
    );
    assert_eq!(field(&b, "nickname").as_deref(), Some("Runner"));
    assert_eq!(field(&b, "birthday").as_deref(), Some("19900105"));
    assert_eq!(field(&b, "countryCode").as_deref(), Some("ID"));
    assert_eq!(field(&b, "stature").as_deref(), Some("170"));
    assert_eq!(field(&b, "weight").as_deref(), Some("65.5"));
    assert_eq!(field(&b, "unit").as_deref(), Some("0"));
}

#[tokio::test]
async fn bad_updates_make_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    let ok = [(0, 56.0)];
    let bad = [
        ProfileUpdate::new(),
        ProfileUpdate::new().ftp(0.0, &ok),
        ProfileUpdate::new().ftp(f64::NAN, &ok),
        ProfileUpdate::new().ftp(5000.0, &ok),
        ProfileUpdate::new().ftp(200.0, &[]),
        ProfileUpdate::new().ftp(200.0, &[(0, f64::INFINITY)]),
        ProfileUpdate::new().ftp(200.0, &[(0, -1.0)]),
        ProfileUpdate::new().lthr(10.0, &ok),
        ProfileUpdate::new().lthr(300.0, &ok),
        ProfileUpdate::new().max_hr(190.0, &[]),
        ProfileUpdate::new().resting_hr(190.0, 10.0, &ok),
        ProfileUpdate::new().threshold_pace(10.0, &ok),
        ProfileUpdate::new().threshold_pace(9000.0, &ok),
        ProfileUpdate::new().nickname("   "),
        ProfileUpdate::new().height_cm(10.0),
        ProfileUpdate::new().weight_kg(1000.0),
        ProfileUpdate::new().country_code("XXX"),
        ProfileUpdate::new().birthday(NaiveDate::from_ymd_opt(2999, 1, 1).unwrap()),
    ];
    for (i, u) in bad.iter().enumerate() {
        let e = c.update_profile(u).await.unwrap_err();
        assert!(matches!(e, Error::InvalidInput(_)), "case {i}: {e:?}");
    }
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn a_rejected_update_is_an_error_without_a_retry() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/update"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"1001","message":"Service exceptions"})),
        )
        .expect(1)
        .mount(&s)
        .await;
    let e = client(&s)
        .update_profile(&ProfileUpdate::new().ftp(200.0, &[(0, 56.0)]))
        .await
        .unwrap_err();
    assert!(
        matches!(e, Error::Api { ref code, .. } if code == "1001"),
        "{e:?}"
    );
}

#[tokio::test]
async fn climb_config_is_sent_as_json() {
    let s = MockServer::start().await;
    mount(&s, "/account/setclimbconfig").await;
    client(&s)
        .set_climb_config(&[
            ClimbConfig {
                sport_type: 6,
                grading_system: 1,
                grade_index: 0,
            },
            ClimbConfig {
                sport_type: 7,
                grading_system: 2,
                grade_index: 3,
            },
        ])
        .await
        .unwrap();
    let b: serde_json::Value =
        serde_json::from_slice(&sent(&s, "/account/setclimbconfig").await).unwrap();
    assert_eq!(
        b,
        json!({"climbConfig": [
            {"sportType": 6, "gradingSystem": 1, "gradeIndex": 0, "gradeSystemVersion": 1},
            {"sportType": 7, "gradingSystem": 2, "gradeIndex": 3, "gradeSystemVersion": 1}
        ]})
    );
}

#[tokio::test]
async fn empty_climb_config_makes_no_request() {
    let s = MockServer::start().await;
    assert!(matches!(
        client(&s).set_climb_config(&[]).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[test]
fn zones_give_ratios_to_send_back_unchanged() {
    let z = coros::Zones {
        power_zones: vec![coros::PowerBoundary {
            index: 0,
            watts: 101.0,
            ratio_pct: 56.0,
        }],
        lthr_zones: vec![coros::HrBoundary {
            index: 1,
            bpm: 144.0,
            ratio_pct: 90.0,
        }],
        max_hr_zones: vec![coros::HrBoundary {
            index: 2,
            bpm: 134.0,
            ratio_pct: 70.0,
        }],
        resting_hr_zones: vec![coros::HrBoundary {
            index: 3,
            bpm: 169.0,
            ratio_pct: 84.0,
        }],
        pace_zones: vec![coros::PaceBoundary {
            index: 4,
            sec_per_km: 264.0,
            ratio_pct: 108.0,
        }],
        ..Default::default()
    };
    assert_eq!(z.power_ratios(), [(0, 56.0)]);
    assert_eq!(z.lthr_ratios(), [(1, 90.0)]);
    assert_eq!(z.max_hr_ratios(), [(2, 70.0)]);
    assert_eq!(z.resting_hr_ratios(), [(3, 84.0)]);
    assert_eq!(z.pace_ratios(), [(4, 108.0)]);
}
