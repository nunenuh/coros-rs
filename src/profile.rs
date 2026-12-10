//! Account profile.

use crate::{Coros, Result};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// The signed-in athlete's profile. Unknown keys are kept in `extra`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Profile {
    /// Display name.
    #[serde(default, deserialize_with = "lenient_string")]
    pub nickname: Option<String>,
    /// Height in cm.
    #[serde(default, rename = "height", deserialize_with = "lenient_num")]
    pub height_cm: Option<f64>,
    /// Weight in kg.
    #[serde(default, rename = "weight", deserialize_with = "lenient_num")]
    pub weight_kg: Option<f64>,
    /// Maximum heart rate, bpm.
    #[serde(default, rename = "maxHr", deserialize_with = "lenient_num")]
    pub max_hr_bpm: Option<f64>,
    /// Resting heart rate, bpm.
    #[serde(default, rename = "rhr", deserialize_with = "lenient_num")]
    pub resting_hr_bpm: Option<f64>,
    /// Lactate-threshold heart rate, bpm.
    #[serde(default, rename = "lthr", deserialize_with = "lenient_num")]
    pub lthr_bpm: Option<f64>,
    /// Every other key, unchanged.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn lenient_num<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<f64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

fn lenient_string<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => Some(s),
        _ => None,
    })
}

impl Coros {
    /// Read the account profile (`GET /account/query`).
    pub async fn profile(&self) -> Result<Profile> {
        self.get_json("/account/query", &[]).await
    }
}
