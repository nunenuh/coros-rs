//! The COROS analyse summary.

use super::pick_num;
use crate::{Coros, Result};
use serde_json::Value;

/// Fitness summary. Missing values are `None`; the full reply is in `raw`.
#[derive(Debug, Clone, PartialEq)]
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
        Ok(Analyse {
            vo2max: pick_num(&raw, &["vo2max", "vo2Max"]),
            lthr_bpm: pick_num(&raw, &["lthr"]),
            stamina_pct: pick_num(&raw, &["staminaLevel", "stamina"]),
            load_ratio: pick_num(&raw, &["trainingLoadRatio", "tlr"]),
            raw,
        })
    }
}
