//! One activity in full.

use super::ActivitySummary;
use crate::{Coros, Error, Result, SportType};
use serde::Deserialize;
use serde_json::{Map, Value};

/// A lap or split.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Lap {
    /// Lap number.
    #[serde(default, alias = "lapIndex", deserialize_with = "crate::lenient::int")]
    pub index: Option<i64>,
    /// Distance in metres.
    #[serde(default, alias = "distance", deserialize_with = "crate::lenient::num")]
    pub distance_m: Option<f64>,
    /// Time in seconds.
    #[serde(
        default,
        alias = "time",
        alias = "totalTime",
        deserialize_with = "crate::lenient::num"
    )]
    pub time_s: Option<f64>,
    /// Average heart rate, bpm.
    #[serde(default, alias = "avgHr", deserialize_with = "crate::lenient::num")]
    pub avg_hr_bpm: Option<f64>,
    /// Every other key, unchanged.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Full detail of one activity.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ActivityDetail {
    /// The summary block, when present and valid.
    pub summary: Option<ActivitySummary>,
    /// Laps in server order (empty for sports without laps).
    pub laps: Vec<Lap>,
    /// The whole reply, unchanged.
    pub raw: Value,
}

impl Coros {
    /// Read one activity (`POST /activity/detail/query`).
    pub async fn activity(&self, label_id: &str, sport: SportType) -> Result<ActivityDetail> {
        if label_id.is_empty() {
            return Err(Error::InvalidInput("label_id is empty".into()));
        }
        let q = [
            ("labelId", label_id.to_string()),
            ("sportType", sport.code().to_string()),
        ];
        let raw: Value = self.post_query("/activity/detail/query", &q, true).await?;
        // The real summary has no `labelId` (it is the id we asked for).
        let summary = raw.get("summary").and_then(|s| {
            let mut s = s.clone();
            if let Value::Object(m) = &mut s {
                m.entry("labelId")
                    .or_insert_with(|| Value::String(label_id.to_string()));
            }
            serde_json::from_value(s).ok()
        });
        // The real `lapList` is a list of groups whose `lapItemList` holds the laps;
        // an entry without that list is taken as a lap itself.
        let laps = match raw.get("lapList") {
            Some(Value::Array(a)) => a
                .iter()
                .flat_map(|g| match g.get("lapItemList") {
                    Some(Value::Array(items)) => items.clone(),
                    _ => vec![g.clone()],
                })
                .filter_map(|l| serde_json::from_value(l).ok())
                .collect(),
            _ => Vec::new(),
        };
        Ok(ActivityDetail { summary, laps, raw })
    }
}
