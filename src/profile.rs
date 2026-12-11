//! Account profile.

use crate::{Coros, Result};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// The signed-in athlete's profile. Unknown keys are kept in `extra`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Profile {
    /// Display name.
    #[serde(default, deserialize_with = "crate::lenient::string")]
    pub nickname: Option<String>,
    /// Height in cm.
    #[serde(default, rename = "height", deserialize_with = "crate::lenient::num")]
    pub height_cm: Option<f64>,
    /// Weight in kg.
    #[serde(default, rename = "weight", deserialize_with = "crate::lenient::num")]
    pub weight_kg: Option<f64>,
    /// Maximum heart rate, bpm.
    #[serde(default, rename = "maxHr", deserialize_with = "crate::lenient::num")]
    pub max_hr_bpm: Option<f64>,
    /// Resting heart rate, bpm.
    #[serde(default, rename = "rhr", deserialize_with = "crate::lenient::num")]
    pub resting_hr_bpm: Option<f64>,
    /// Lactate-threshold heart rate, bpm.
    #[serde(default, rename = "lthr", deserialize_with = "crate::lenient::num")]
    pub lthr_bpm: Option<f64>,
    /// Heart-rate, pace and power zones and thresholds (`zoneData`).
    #[serde(default, rename = "zoneData", deserialize_with = "zones")]
    pub zones: Zones,
    /// COROS's heart-rate zone basis code (`hrZoneType`; 3 on the account it was read from;
    /// the meaning of each code is not confirmed).
    #[serde(
        default,
        rename = "hrZoneType",
        deserialize_with = "crate::lenient::int"
    )]
    pub hr_zone_type: Option<i64>,
    /// Every other key, unchanged.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Coros {
    /// Read the account profile (`GET /account/query`).
    pub async fn profile(&self) -> Result<Profile> {
        self.get_json("/account/query", &[]).await
    }
}

/// One heart-rate boundary as COROS sends it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrBoundary {
    /// Position in COROS's list, from 0.
    pub index: u32,
    /// Heart rate, bpm.
    pub bpm: f64,
    /// The boundary as a percentage of the zone basis (LTHR, max HR or resting-HR reserve).
    pub ratio_pct: f64,
}

/// One pace boundary as COROS sends it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaceBoundary {
    /// Position in COROS's list, from 0.
    pub index: u32,
    /// Pace, seconds per km.
    pub sec_per_km: f64,
    /// The boundary as a percentage of threshold pace.
    pub ratio_pct: f64,
}

/// One power boundary as COROS sends it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerBoundary {
    /// Position in COROS's list, from 0.
    pub index: u32,
    /// Power, watts.
    pub watts: f64,
    /// The boundary as a percentage of FTP.
    pub ratio_pct: f64,
}

/// Zones and thresholds from `zoneData`. Lists keep COROS's order and values; each entry is a
/// boundary exactly as sent (LTHR and max-HR lists have 6 entries, pace and power 7), and
/// whether an entry is a zone's lower or upper edge is not confirmed here. Missing or
/// malformed entries are skipped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Zones {
    /// Lactate-threshold heart rate, bpm.
    pub lthr_bpm: Option<f64>,
    /// Allowed LTHR range `(low, high)` in bpm.
    pub lthr_range: Option<(f64, f64)>,
    /// Zones from LTHR.
    pub lthr_zones: Vec<HrBoundary>,
    /// Maximum heart rate, bpm.
    pub max_hr_bpm: Option<f64>,
    /// Zones from maximum heart rate.
    pub max_hr_zones: Vec<HrBoundary>,
    /// Resting heart rate, bpm.
    pub resting_hr_bpm: Option<f64>,
    /// Zones from resting-heart-rate reserve.
    pub resting_hr_zones: Vec<HrBoundary>,
    /// Threshold (lactate) pace, seconds per km.
    pub threshold_pace_sec_per_km: Option<f64>,
    /// Allowed threshold-pace range `(low, high)` in seconds per km.
    pub threshold_pace_range: Option<(f64, f64)>,
    /// Pace zones.
    pub pace_zones: Vec<PaceBoundary>,
    /// Cycling functional threshold power, watts.
    pub ftp_watts: Option<f64>,
    /// Allowed FTP range `(low, high)` in watts.
    pub ftp_range: Option<(f64, f64)>,
    /// Cycling power zones.
    pub power_zones: Vec<PowerBoundary>,
}

impl Zones {
    /// `(index, ratio)` pairs of the LTHR zones, to send back with [`crate::ProfileUpdate::lthr`].
    pub fn lthr_ratios(&self) -> Vec<(u32, f64)> {
        self.lthr_zones
            .iter()
            .map(|z| (z.index, z.ratio_pct))
            .collect()
    }
    /// `(index, ratio)` pairs of the max-HR zones.
    pub fn max_hr_ratios(&self) -> Vec<(u32, f64)> {
        self.max_hr_zones
            .iter()
            .map(|z| (z.index, z.ratio_pct))
            .collect()
    }
    /// `(index, ratio)` pairs of the resting-HR (reserve) zones.
    pub fn resting_hr_ratios(&self) -> Vec<(u32, f64)> {
        self.resting_hr_zones
            .iter()
            .map(|z| (z.index, z.ratio_pct))
            .collect()
    }
    /// `(index, ratio)` pairs of the pace zones.
    pub fn pace_ratios(&self) -> Vec<(u32, f64)> {
        self.pace_zones
            .iter()
            .map(|z| (z.index, z.ratio_pct))
            .collect()
    }
    /// `(index, ratio)` pairs of the power zones.
    pub fn power_ratios(&self) -> Vec<(u32, f64)> {
        self.power_zones
            .iter()
            .map(|z| (z.index, z.ratio_pct))
            .collect()
    }
}

fn zones<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Zones, D::Error> {
    let v = Value::deserialize(d)?;
    let num = |k: &str| v.get(k).and_then(crate::health::as_num);
    let range = |k: &str| match v.get(k) {
        Some(Value::Array(a)) if a.len() == 2 => {
            Some((crate::health::as_num(&a[0])?, crate::health::as_num(&a[1])?))
        }
        _ => None,
    };
    let list = |k: &str| -> Vec<&Value> {
        match v.get(k) {
            Some(Value::Array(a)) => a.iter().collect(),
            _ => Vec::new(),
        }
    };
    let field = |e: &Value, k: &str| e.get(k).and_then(crate::health::as_num);
    let hr = |k: &str| -> Vec<HrBoundary> {
        list(k)
            .into_iter()
            .filter_map(|e| {
                Some(HrBoundary {
                    index: field(e, "index")? as u32,
                    bpm: field(e, "hr")?,
                    ratio_pct: field(e, "ratio")?,
                })
            })
            .collect()
    };
    Ok(Zones {
        lthr_bpm: num("lthr"),
        lthr_range: range("lthrRange"),
        lthr_zones: hr("lthrZone"),
        max_hr_bpm: num("maxHr"),
        max_hr_zones: hr("maxHrZone"),
        resting_hr_bpm: num("rhr"),
        resting_hr_zones: hr("rhrZone"),
        threshold_pace_sec_per_km: num("ltsp"),
        threshold_pace_range: range("ltspRange"),
        pace_zones: list("ltspZone")
            .into_iter()
            .filter_map(|e| {
                Some(PaceBoundary {
                    index: field(e, "index")? as u32,
                    sec_per_km: field(e, "pace")?,
                    ratio_pct: field(e, "ratio")?,
                })
            })
            .collect(),
        ftp_watts: num("ftp"),
        ftp_range: range("ftpRange"),
        power_zones: list("cyclePowerZone")
            .into_iter()
            .filter_map(|e| {
                Some(PowerBoundary {
                    index: field(e, "index")? as u32,
                    watts: field(e, "power")?,
                    ratio_pct: field(e, "ratio")?,
                })
            })
            .collect(),
    })
}
