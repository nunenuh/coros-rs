//! Tests for profile.
use coros::{Coros, Region, Session};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn read(data: serde_json::Value) -> coros::Result<coros::Profile> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/account/query"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":data})),
        )
        .mount(&server)
        .await;
    let c = Coros::builder()
        .region(Region::Custom(server.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap();
    c.profile().await
}

#[tokio::test]
async fn known_fields_are_typed() {
    let p = read(
        json!({"nickname":"Runner","height":180,"weight":70.5,"maxHr":190,"rhr":50,"lthr":170}),
    )
    .await
    .unwrap();
    assert_eq!(p.nickname.as_deref(), Some("Runner"));
    assert_eq!(p.height_cm, Some(180.0));
    assert_eq!(p.weight_kg, Some(70.5));
    assert_eq!(p.max_hr_bpm, Some(190.0));
    assert_eq!(p.resting_hr_bpm, Some(50.0));
    assert_eq!(p.lthr_bpm, Some(170.0));
}

#[tokio::test]
async fn unknown_keys_are_kept() {
    let p = read(json!({"nickname":"R","newThing":{"a":1}}))
        .await
        .unwrap();
    assert_eq!(p.extra["newThing"], json!({"a":1}));
    assert!(!p.extra.contains_key("nickname"));
}

#[tokio::test]
async fn missing_fields_are_none() {
    let p = read(json!({})).await.unwrap();
    assert_eq!(p.nickname, None);
    assert_eq!(p.lthr_bpm, None);
}

#[tokio::test]
async fn numeric_strings_are_accepted() {
    let p = read(json!({"height":"181","rhr":"49.5"})).await.unwrap();
    assert_eq!(p.height_cm, Some(181.0));
    assert_eq!(p.resting_hr_bpm, Some(49.5));
}

#[tokio::test]
async fn wrong_types_become_none_not_errors() {
    let p = read(json!({"height":{"x":1},"nickname":5,"lthr":null}))
        .await
        .unwrap();
    assert_eq!(p.height_cm, None);
    assert_eq!(p.nickname, None);
    assert_eq!(p.lthr_bpm, None);
}

fn zone_data() -> serde_json::Value {
    json!({"zoneData": {
        "lthr": 160, "lthrRange": [105, 217],
        "lthrZone": [{"hr": 128, "index": 0, "ratio": 80.0}, {"hr": 144, "index": 1, "ratio": 90.0}],
        "maxHr": 192,
        "maxHrZone": [{"hr": 96, "index": 0, "ratio": 50.0}],
        "rhr": 50,
        "rhrZone": [{"hr": 134, "index": 0, "ratio": 59.0}],
        "ltsp": 285, "ltspRange": [159, 769],
        "ltspZone": [{"index": 0, "pace": 370, "ratio": 77.0}, {"index": 1, "pace": 328, "ratio": 87.0}],
        "ftp": 180, "ftpRange": [60, 475],
        "cyclePowerZone": [{"index": 0, "power": 101, "ratio": 56.0}]
    }, "hrZoneType": 3})
}

#[tokio::test]
async fn zones_are_typed_in_order() {
    let p = read(zone_data()).await.unwrap();
    let z = &p.zones;
    assert_eq!(z.lthr_bpm, Some(160.0));
    assert_eq!(z.lthr_range, Some((105.0, 217.0)));
    assert_eq!(z.lthr_zones.len(), 2);
    assert_eq!(z.lthr_zones[0].index, 0);
    assert_eq!(z.lthr_zones[0].bpm, 128.0);
    assert_eq!(z.lthr_zones[0].ratio_pct, 80.0);
    assert_eq!(z.lthr_zones[1].bpm, 144.0);
    assert_eq!(z.max_hr_bpm, Some(192.0));
    assert_eq!(z.max_hr_zones[0].bpm, 96.0);
    assert_eq!(z.resting_hr_bpm, Some(50.0));
    assert_eq!(z.resting_hr_zones[0].bpm, 134.0);
    assert_eq!(z.threshold_pace_sec_per_km, Some(285.0));
    assert_eq!(z.threshold_pace_range, Some((159.0, 769.0)));
    assert_eq!(z.pace_zones.len(), 2);
    assert_eq!(z.pace_zones[1].sec_per_km, 328.0);
    assert_eq!(z.pace_zones[1].ratio_pct, 87.0);
    assert_eq!(z.ftp_watts, Some(180.0));
    assert_eq!(z.power_zones[0].watts, 101.0);
    assert_eq!(p.hr_zone_type, Some(3));
}

#[tokio::test]
async fn missing_zone_data_gives_empty_zones() {
    let p = read(json!({"nickname": "R"})).await.unwrap();
    assert_eq!(p.zones.lthr_zones.len(), 0);
    assert_eq!(p.zones.pace_zones.len(), 0);
    assert_eq!(p.zones.lthr_bpm, None);
    assert_eq!(p.zones.lthr_range, None);
    assert_eq!(p.hr_zone_type, None);
}

#[tokio::test]
async fn bad_zone_entries_are_skipped_not_errors() {
    let p = read(json!({"zoneData": {
        "lthrZone": [{"hr": "x", "index": 0, "ratio": 80}, {"hr": 128, "index": 1, "ratio": 90}, 5, null],
        "ltspZone": "nope",
        "lthrRange": [1]
    }}))
    .await
    .unwrap();
    assert_eq!(p.zones.lthr_zones.len(), 1);
    assert_eq!(p.zones.lthr_zones[0].bpm, 128.0);
    assert_eq!(p.zones.pace_zones.len(), 0);
    assert_eq!(p.zones.lthr_range, None);
}

#[tokio::test]
async fn numeric_string_zone_values_are_accepted() {
    let p = read(json!({"zoneData": {
        "lthr": "165",
        "lthrZone": [{"hr": "130", "index": "0", "ratio": "81"}]
    }}))
    .await
    .unwrap();
    assert_eq!(p.zones.lthr_bpm, Some(165.0));
    assert_eq!(p.zones.lthr_zones[0].bpm, 130.0);
    assert_eq!(p.zones.lthr_zones[0].index, 0);
}

#[tokio::test]
async fn the_older_top_level_fields_still_work_and_zone_data_leaves_extra() {
    let p = read(json!({"maxHr": 190, "lthr": 170, "zoneData": {"lthr": 160}, "other": 1}))
        .await
        .unwrap();
    assert_eq!(p.max_hr_bpm, Some(190.0));
    assert_eq!(p.lthr_bpm, Some(170.0));
    assert_eq!(p.zones.lthr_bpm, Some(160.0));
    assert!(!p.extra.contains_key("zoneData"));
    assert_eq!(p.extra["other"], json!(1));
}
