//! Saved workouts.

use crate::{Coros, Error, Result, SportType};
use serde_json::Value;

/// A workout in the list.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkoutSummary {
    /// Workout id, kept as text.
    pub id: String,
    /// Title.
    pub name: Option<String>,
    /// Sport.
    pub sport: SportType,
    /// The entry as sent.
    pub raw: Value,
}

/// One step of a workout.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// A step with recognised fields.
    Typed {
        /// Step title.
        name: Option<String>,
        /// COROS step-type code.
        kind: Option<i64>,
        /// Duration in seconds, when time-based.
        duration_s: Option<f64>,
        /// Distance in metres, when distance-based.
        distance_m: Option<f64>,
        /// The step as sent.
        raw: Value,
    },
    /// Anything else, unchanged.
    Other(Value),
}

/// A workout with its steps.
#[derive(Debug, Clone, PartialEq)]
pub struct Workout {
    /// Workout id, kept as text.
    pub id: String,
    /// Title.
    pub name: Option<String>,
    /// Sport.
    pub sport: SportType,
    /// Steps in order. Repeat groups stay flat in server order; nesting is in `raw`.
    pub steps: Vec<Step>,
    /// The whole reply, unchanged.
    pub raw: Value,
}

const PAGE_SIZE: usize = 100;

fn text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn sport_of(v: &Value) -> SportType {
    v.get("sportType")
        .and_then(super::super::health::as_num)
        .map_or(SportType::Other(0), |n| SportType::from_code(n as u32))
}

fn step_of(v: &Value) -> Step {
    const KNOWN: [&str; 5] = ["name", "exerciseType", "duration", "distance", "targetType"];
    let Some(o) = v
        .as_object()
        .filter(|o| KNOWN.iter().any(|k| o.contains_key(*k)))
    else {
        return Step::Other(v.clone());
    };
    let num = |k: &str| o.get(k).and_then(super::super::health::as_num);
    Step::Typed {
        name: text(o.get("name")),
        kind: num("exerciseType").map(|n| n as i64),
        duration_s: num("duration"),
        distance_m: num("distance"),
        raw: v.clone(),
    }
}

impl Coros {
    /// All saved workouts (`POST /training/program/query`), 100 per page.
    pub async fn workouts(&self) -> Result<Vec<WorkoutSummary>> {
        let mut all = Vec::new();
        for page in 1..=crate::MAX_PAGES {
            let body = serde_json::json!({"pageNumber": page, "size": PAGE_SIZE});
            let data: Value = self.post_json("/training/program/query", &body).await?;
            let items = super::list_of(&data, &["dataList", "programList", "list"]);
            let n = items.len();
            for it in items {
                if let Some(id) = text(it.get("id")) {
                    all.push(WorkoutSummary {
                        id,
                        name: text(it.get("name")),
                        sport: sport_of(it),
                        raw: it.clone(),
                    });
                }
            }
            if n < PAGE_SIZE {
                return Ok(all);
            }
        }
        Err(Error::PageLimit)
    }

    /// One workout with its steps (`POST /training/program/detail`).
    pub async fn workout(&self, id: &str) -> Result<Workout> {
        if id.is_empty() {
            return Err(Error::InvalidInput("id is empty".into()));
        }
        let raw: Value = self
            .post_json("/training/program/detail", &serde_json::json!({"id": id}))
            .await?;
        let mut steps: Vec<&Value> = super::list_of(&raw, &["exercises", "exerciseList"])
            .iter()
            .collect();
        steps.sort_by_key(|s| {
            s.get("sortNo")
                .and_then(super::super::health::as_num)
                .map_or(i64::MAX, |n| n as i64)
        });
        Ok(Workout {
            id: text(raw.get("id")).unwrap_or_else(|| id.to_string()),
            name: text(raw.get("name")),
            sport: sport_of(&raw),
            steps: steps.into_iter().map(step_of).collect(),
            raw,
        })
    }
}
