//! Tests for sport.
use coros::SportType;
use std::collections::HashSet;

#[test]
fn table_round_trips_both_ways() {
    assert!(SportType::TABLE.len() >= 11);
    for &(s, code) in SportType::TABLE {
        assert_eq!(s.code(), code, "{s:?}");
        assert_eq!(SportType::from_code(code), s, "{code}");
    }
}

#[test]
fn known_codes() {
    assert_eq!(SportType::from_code(100), SportType::Run);
    assert_eq!(SportType::from_code(102), SportType::TrailRun);
    assert_eq!(SportType::from_code(402), SportType::Strength);
    assert_eq!(SportType::TrailRun.code(), 102);
}

#[test]
fn unknown_code_is_kept() {
    let s = SportType::from_code(9999);
    assert_eq!(s, SportType::Other(9999));
    assert_eq!(s.code(), 9999);
}

#[test]
fn serde_uses_the_number() {
    assert_eq!(serde_json::to_string(&SportType::TrailRun).unwrap(), "102");
    assert_eq!(
        serde_json::from_str::<SportType>("102").unwrap(),
        SportType::TrailRun
    );
    assert_eq!(
        serde_json::from_str::<SportType>("77").unwrap(),
        SportType::Other(77)
    );
    assert!(serde_json::from_str::<SportType>("\"x\"").is_err());
}

#[test]
fn no_duplicate_codes_or_names() {
    let codes: HashSet<u32> = SportType::TABLE.iter().map(|(_, c)| *c).collect();
    assert_eq!(codes.len(), SportType::TABLE.len());
    let names: HashSet<String> = SportType::TABLE.iter().map(|(s, _)| s.name()).collect();
    assert_eq!(names.len(), SportType::TABLE.len());
    assert!(names.iter().all(|n| !n.is_empty()));
}

#[test]
fn other_has_a_name() {
    assert_eq!(SportType::Other(5).name(), "other-5");
    assert_eq!(SportType::Run.name(), "run");
}
