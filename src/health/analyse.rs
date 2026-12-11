//! The COROS analyse summary.

use super::pick_num;
use crate::{Coros, Result};
use serde_json::Value;

/// Fitness summary. Missing values are `None`; the full reply is in `raw`.
///
/// On a real US account only `load_ratio` was present; the reply has no top-level VO2max,
/// LTHR or stamina, so those are `None` there. Look in `raw`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Analyse {
    /// VO2max estimate, ml/kg/min.
    pub vo2max: Option<f64>,
    /// Lactate-threshold heart rate, bpm.
    pub lthr_bpm: Option<f64>,
    /// Stamina level, percent.
    pub stamina_pct: Option<f64>,
    /// Acute-to-chronic training load ratio.
    pub load_ratio: Option<f64>,
    /// The whole reply, unchanged.
    pub raw: Value,
}

impl Coros {
    /// Read the analyse summary (`GET /analyse/query`).
    pub async fn analyse(&self) -> Result<Analyse> {
        let raw: Value = self.get_json("/analyse/query", &[]).await?;
        // The real reply keeps the daily numbers in `t7dayList`; the newest entry is last.
        let latest = raw
            .get("t7dayList")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().rev().find(|e| e.is_object()))
            .cloned()
            .unwrap_or(Value::Null);
        let find = |keys: &[&str]| pick_num(&latest, keys).or_else(|| pick_num(&raw, keys));
        Ok(Analyse {
            vo2max: find(&["vo2max", "vo2Max"]),
            lthr_bpm: find(&["lthr"]),
            stamina_pct: find(&["staminaLevel", "stamina"]),
            load_ratio: find(&["trainingLoadRatio", "tlr"]),
            raw,
        })
    }
}
