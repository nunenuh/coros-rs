//! Training: workouts, plans, calendar.

mod workout;

pub use workout::{Step, Workout, WorkoutSummary};

use serde_json::Value;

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
