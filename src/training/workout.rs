//! Saved workouts.

use super::{list_of, sport_of, text};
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
        let items = self
            .post_pages(
                "/training/program/query",
                &["dataList", "programList", "list"],
            )
            .await?;
        Ok(items
            .into_iter()
            .filter_map(|it| {
                Some(WorkoutSummary {
                    id: text(it.get("id"))?,
                    name: text(it.get("name")),
                    sport: sport_of(&it),
                    raw: it,
                })
            })
            .collect())
    }

    /// One workout with its steps (`POST /training/program/detail`).
    pub async fn workout(&self, id: &str) -> Result<Workout> {
        if id.is_empty() {
            return Err(Error::InvalidInput("id is empty".into()));
        }
        let raw: Value = self
            .post_json("/training/program/detail", &serde_json::json!({"id": id}))
            .await?;
        let mut steps: Vec<&Value> = list_of(&raw, &["exercises", "exerciseList"])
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
