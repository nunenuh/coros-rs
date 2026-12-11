//! Tests for region.
use coros::Region;

#[test]
fn named_regions_map_to_hosts() {
    assert_eq!(Region::Us.base_url().as_str(), "https://teamapi.coros.com/");
    assert_eq!(
        Region::Eu.base_url().as_str(),
        "https://teameuapi.coros.com/"
    );
    assert_eq!(
        Region::Cn.base_url().as_str(),
        "https://teamcnapi.coros.com/"
    );
}

#[test]
fn parse_is_case_insensitive() {
    assert_eq!("EU".parse::<Region>().unwrap(), Region::Eu);
    assert_eq!("us".parse::<Region>().unwrap(), Region::Us);
    assert_eq!("Cn".parse::<Region>().unwrap(), Region::Cn);
}

#[test]
fn parse_https_url_is_custom() {
    let r: Region = "https://example.com".parse().unwrap();
    assert!(matches!(r, Region::Custom(_)));
    assert_eq!(r.base_url().as_str(), "https://example.com/");
}

#[test]
fn parse_localhost_http_allowed_for_tests() {
    assert!("http://127.0.0.1:8080".parse::<Region>().is_ok());
    assert!("http://localhost:1".parse::<Region>().is_ok());
}

#[test]
fn parse_plain_http_remote_rejected() {
    assert!("http://example.com".parse::<Region>().is_err());
}

#[test]
fn parse_unknown_lists_accepted_values() {
    let e = "mars".parse::<Region>().unwrap_err();
    assert!(
        e.contains("us") && e.contains("eu") && e.contains("cn"),
        "{e}"
    );
}

#[test]
fn custom_routes_to_given_url() {
    let u: url::Url = "http://127.0.0.1:9/".parse().unwrap();
    assert_eq!(Region::Custom(u.clone()).base_url(), u);
}
