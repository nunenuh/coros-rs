//! Training: workouts, plans, calendar.

mod exercise_write;
mod plan;
mod plan_write;
mod schedule;
mod schedule_write;
mod workout;
mod workout_write;

pub use exercise_write::{ExerciseDraft, ExerciseEdit, MAX_EXERCISE_NAME_CHARS};
pub use plan::{Plan, PlanDay, PlanSummary};
pub use plan_write::{PlanDraft, PlanDraftDay, PlanEdit, PlanSyncState};
pub use schedule::{DaySum, Exercise, ScheduleSummary, ScheduledItem, TrainSum, WeekSum};
pub use workout::{Step, Workout, WorkoutSummary};
pub use workout_write::{DraftStep, StepEnd, StepKind, WorkoutDraft, WorkoutEstimate};

use crate::{Coros, Error, Result, SportType};
use serde_json::Value;
use std::collections::HashSet;

/// The array in a reply that is either a bare array or an object holding it under one of `keys`.
pub(crate) fn list_of<'a>(data: &'a Value, keys: &[&str]) -> &'a [Value] {
    match data {
        Value::Array(a) => a,
        Value::Object(o) => keys
            .iter()
            .find_map(|k| o.get(*k).and_then(Value::as_array))
            .map_or(&[], |v| v.as_slice()),
        _ => &[],
    }
}

/// A string or number as text.
pub(crate) fn text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The `sportType` code of an entry.
pub(crate) fn sport_of(v: &Value) -> SportType {
    v.get("sportType")
        .and_then(crate::health::as_num)
        .map_or(SportType::Other(0), |n| SportType::from_code(n as u32))
}

const PAGE_SIZE: usize = 100;

impl Coros {
    /// Every item from a paged `POST` list, 100 per request.
    ///
    /// `startNo` is the offset of the first item and `limitSize` the page size (checked on a
    /// real account; COROS ignores `pageNumber` and `size` here). Stops on a short page, or
    /// on a page that brings no new id, so a server that ignores the offset cannot loop it.
    pub(crate) async fn post_pages(&self, path: &str, keys: &[&str]) -> Result<Vec<Value>> {
        let mut all = Vec::new();
        let mut seen = HashSet::new();
        let mut offset = 0;
        for _ in 0..crate::MAX_PAGES {
            let body = serde_json::json!({"startNo": offset, "limitSize": PAGE_SIZE});
            let data: Value = self.post_json(path, &body).await?;
            let items = list_of(&data, keys);
            let before = all.len();
            all.extend(
                items
                    .iter()
                    .filter(|it| text(it.get("id")).is_none_or(|id| seen.insert(id)))
                    .cloned(),
            );
            if items.len() < PAGE_SIZE || all.len() == before {
                return Ok(all);
            }
            offset += items.len();
        }
        Err(Error::PageLimit)
    }
}

/// An id sent to COROS must be a plain token: letters, digits, `-` or `_`.
pub(crate) fn check_id(id: &str) -> crate::Result<()> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(crate::Error::InvalidInput(
            "id must be letters, digits, '-' or '_'".into(),
        ));
    }
    Ok(())
}
