//! Account profile.

use crate::{Coros, Result};
use serde::Deserialize;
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
