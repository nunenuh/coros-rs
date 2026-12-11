//! The COROS dashboard.

use super::pick_num;
use crate::{Coros, Result};
use serde_json::Value;

/// Heart-rate variability from last night.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Hrv {
    /// Last night's average, ms.
    pub avg_ms: Option<f64>,
    /// Personal baseline, ms.
    pub baseline_ms: Option<f64>,
}

/// A predicted race time.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RacePrediction {
    /// COROS's code for the distance.
    pub kind: Option<i64>,
    /// Distance in metres, when given.
    pub distance_m: Option<f64>,
    /// Predicted time in seconds.
    pub time_s: Option<f64>,
}

/// Dashboard values. Missing values are `None`; the full reply is in `raw`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Dashboard {
    /// HRV block.
    pub hrv: Option<Hrv>,
    /// Resting heart rate, bpm.
    pub resting_hr_bpm: Option<f64>,
    /// Lactate-threshold heart rate, bpm.
    pub lthr_bpm: Option<f64>,
    /// Predicted race times. The real dashboard reply has no such block (checked on a US
    /// account), so this is empty today; `runScoreList` in the profile is weekly totals, not predictions.
    pub race_predictions: Vec<RacePrediction>,
    /// The whole reply, unchanged.
    pub raw: Value,
}

impl Coros {
    /// Read the dashboard (`GET /dashboard/query`).
    pub async fn dashboard(&self) -> Result<Dashboard> {
        let raw: Value = self.get_json("/dashboard/query", &[]).await?;
        // The real reply nests the HRV block under `summaryInfo`.
        let hrv = raw
            .get("summaryInfo")
            .and_then(|s| s.get("sleepHrvData"))
            .or_else(|| raw.get("sleepHrvData"))
            .filter(|v| v.is_object())
            .map(|h| Hrv {
                avg_ms: pick_num(h, &["avgSleepHrv", "avg"]),
                baseline_ms: pick_num(h, &["sleepHrvBase", "baseline"]),
            });
        let race_predictions = match raw.get("runScoreList") {
            Some(Value::Array(a)) => a
                .iter()
                .filter(|e| e.is_object())
                .map(|e| RacePrediction {
                    kind: pick_num(e, &["type"]).map(|n| n as i64),
                    distance_m: pick_num(e, &["distance"]),
                    time_s: pick_num(e, &["duration"]),
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(Dashboard {
            hrv,
            resting_hr_bpm: pick_num(&without(&raw, &["sleepHrvData", "runScoreList"]), &["rhr"]),
            lthr_bpm: pick_num(&without(&raw, &["sleepHrvData", "runScoreList"]), &["lthr"]),
            race_predictions,
            raw,
        })
    }
}

/// A copy of the object without some keys, so a search does not wander into them.
fn without(v: &Value, keys: &[&str]) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| !keys.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ),
        other => other.clone(),
    }
}
