//! COROS regions and their hosts.

use std::str::FromStr;
use url::Url;

/// A COROS server region. An account lives in exactly one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Region {
    /// United States.
    Us,
    /// Europe.
    Eu,
    /// China / Asia.
    Cn,
    /// Any other base URL (tests, new regions).
    Custom(Url),
}

impl Region {
    /// Base URL for this region.
    pub fn base_url(&self) -> Url {
        match self {
            Region::Us => Url::parse("https://teamapi.coros.com"),
            Region::Eu => Url::parse("https://teameuapi.coros.com"),
            Region::Cn => Url::parse("https://teamcnapi.coros.com"),
            Region::Custom(u) => return u.clone(),
        }
        .expect("static url")
    }
}

impl FromStr for Region {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "us" => return Ok(Region::Us),
            "eu" => return Ok(Region::Eu),
            "cn" => return Ok(Region::Cn),
            _ => {}
        }
        if let Ok(u) = Url::parse(s) {
            if url_allowed(&u) {
                return Ok(Region::Custom(u));
            }
        }
        Err(format!(
            "unknown region {s:?}; use us, eu, cn or an https URL"
        ))
    }
}

/// https always; plain http only for localhost (tests).
pub(crate) fn url_allowed(u: &Url) -> bool {
    let local = matches!(u.host_str(), Some("localhost" | "127.0.0.1"));
    u.scheme() == "https" || (u.scheme() == "http" && local)
}
