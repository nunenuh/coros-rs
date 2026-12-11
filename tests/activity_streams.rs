//! Tests for activity streams.
use coros::{ActivityDetail, Coros, Error, Region, Session, SportType};
use serde_json::{json, Value};
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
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

fn freq() -> Value {
    json!({"level": 0, "frequencyList": [
        {"timestamp": 179590321000i64, "distance": 0, "gpsLat": -87214274, "gpsLon": 1161532188,
         "heart": 120, "heartLevel": 1, "level": 0},
        {"timestamp": 179590321100i64, "distance": 250, "gpsLat": -87214000, "gpsLon": 1161532000,
         "heart": 125, "heartLevel": 2, "level": 0},
        {"timestamp": 179590321200i64, "distance": 510, "heart": 0, "gpsLat": 0, "gpsLon": 0},
        {"timestamp": "179590321300", "distance": "700", "heart": "130"},
        {"distance": 5},
        7,
        null
    ]})
}

#[tokio::test]
async fn streams_are_typed_with_proven_units() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/detail/frequency/query"))
        .and(query_param("labelId", "42"))
        .and(query_param("sportType", "100"))
        .and(query_param("screenW", "1120"))
        .and(query_param("screenH", "1000"))
        .and(query_param("level", ""))
        .and(query_param_is_missing("startTimestamp"))
        .respond_with(ok(freq()))
        .expect(1)
        .mount(&s)
        .await;
    let st = client(&s)
        .activity_streams("42", SportType::Run, None)
        .await
        .unwrap();
    assert_eq!(st.level, Some(0));
    // The point without a timestamp and the two non-objects are skipped.
    assert_eq!(st.points.len(), 4);
    let p = &st.points[0];
    assert_eq!(p.timestamp_cs, 179_590_321_000);
    assert_eq!(p.distance_m, Some(0.0));
    assert!(
        (p.lat_deg.unwrap() - -8.7214274).abs() < 1e-9,
        "{:?}",
        p.lat_deg
    );
    assert!((p.lon_deg.unwrap() - 116.1532188).abs() < 1e-9);
    assert_eq!(p.heart_bpm, Some(120.0));
    assert_eq!(p.heart_zone, Some(1));
    assert_eq!(st.points[1].distance_m, Some(2.5), "centimetres to metres");
    // Zero heart rate and (0, 0) position mean "no value".
    assert_eq!(st.points[2].heart_bpm, None);
    assert_eq!(st.points[2].lat_deg, None);
    assert_eq!(st.points[2].lon_deg, None);
    // Numeric strings are accepted.
    assert_eq!(st.points[3].timestamp_cs, 179_590_321_300);
    assert_eq!(st.points[3].distance_m, Some(7.0));
    assert_eq!(st.points[3].heart_bpm, Some(130.0));
}

#[tokio::test]
async fn a_window_is_sent_in_centiseconds() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/detail/frequency/query"))
        .and(query_param("startTimestamp", "179590321000"))
        .and(query_param("endTimestamp", "179590325000"))
        .respond_with(ok(freq()))
        .expect(1)
        .mount(&s)
        .await;
    client(&s)
        .activity_streams(
            "42",
            SportType::Run,
            Some((179_590_321_000, 179_590_325_000)),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn missing_arrays_give_no_points() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/detail/frequency/query"))
        .respond_with(ok(json!({})))
        .mount(&s)
        .await;
    let st = client(&s)
        .activity_streams("42", SportType::Run, None)
        .await
        .unwrap();
    assert_eq!(st.points.len(), 0);
    assert_eq!(st.level, None);
}

#[tokio::test]
async fn bad_input_makes_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    assert!(matches!(
        c.activity_streams("", SportType::Run, None).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.activity_streams("42", SportType::Run, Some((5, 5))).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.activity_streams("42", SportType::Run, Some((9, 5))).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.activity_streams("../x", SportType::Run, None).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.activity_window("42", SportType::Run, 10, 10).await,
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn an_oversized_reply_is_too_large() {
    let s = MockServer::start().await;
    let big = "x".repeat(coros::MAX_API_BYTES + 10);
    Mock::given(method("POST"))
        .and(path("/activity/detail/frequency/query"))
        .respond_with(ResponseTemplate::new(200).set_body_string(big))
        .mount(&s)
        .await;
    let e = client(&s)
        .activity_streams("42", SportType::Run, None)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::TooLarge { .. }), "{e:?}");
}

#[tokio::test]
async fn token_expiry_is_reported() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/detail/frequency/query"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result":"1019","message":"x"})),
        )
        .mount(&s)
        .await;
    let e = client(&s)
        .activity_streams("42", SportType::Run, None)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::TokenInvalid), "{e:?}");
}

#[tokio::test]
async fn window_stats_are_read_from_filter_in_seconds() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/activity/detail/filter"))
        .and(query_param("labelId", "42"))
        .and(query_param("sportType", "100"))
        .and(query_param("startTimestamp", "1795903210"))
        .and(query_param("endTimestamp", "1795903250"))
        .respond_with(ok(json!({"lapInfo": {
            "elevGain": 12.5, "totalDescent": 3, "np": 250, "pitchIndex": 1,
            "routeIndex": 2, "sportStage": 0, "stageIndex": 4, "extra": true
        }})))
        .expect(1)
        .mount(&s)
        .await;
    let w = client(&s)
        .activity_window("42", SportType::Run, 1_795_903_210, 1_795_903_250)
        .await
        .unwrap();
    assert_eq!(w.elev_gain_m, Some(12.5));
    assert_eq!(w.total_descent_m, Some(3.0));
    assert_eq!(w.normalized_power_w, Some(250.0));
    assert_eq!(w.raw["extra"], true, "unknown keys stay in raw");
}

#[tokio::test]
async fn window_without_lap_info_is_empty() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/activity/detail/filter"))
        .respond_with(ok(json!({})))
        .mount(&s)
        .await;
    let w = client(&s)
        .activity_window("42", SportType::Run, 1, 2)
        .await
        .unwrap();
    assert_eq!(w.elev_gain_m, None);
}

#[tokio::test]
async fn the_detail_reply_already_holds_the_points() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/detail/query"))
        .respond_with(ok(json!({"summary": {"labelId": "42", "sportType": 100},
                                "frequencyList": freq()["frequencyList"]})))
        .mount(&s)
        .await;
    let d: ActivityDetail = client(&s).activity("42", SportType::Run).await.unwrap();
    let pts = d.points();
    assert_eq!(pts.len(), 4);
    assert_eq!(pts[1].distance_m, Some(2.5));
}
