//! Health and fitness numbers COROS computes.

mod analyse;
mod daily;
mod dashboard;
mod dashboard_detail;
mod sleep;

pub use analyse::Analyse;
pub use daily::{DayMetrics, MAX_RANGE_DAYS};
pub use dashboard::{Dashboard, Hrv, RacePrediction};
pub use dashboard_detail::{
    CycleRecordEntry, CycleRecords, DashboardActivity, DashboardDay, DashboardDetail,
    DashboardSummary,
};
pub use sleep::SleepNight;

/// A JSON value as a number: numbers and numeric strings.
pub(crate) fn as_num(v: &serde_json::Value) -> Option<f64> {
    match v {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// First number found under any of `keys`, at the top level or one object level down.
pub(crate) fn pick_num(v: &serde_json::Value, keys: &[&str]) -> Option<f64> {
    let obj = v.as_object()?;
    for k in keys {
        if let Some(n) = obj.get(*k).and_then(as_num) {
            return Some(n);
        }
    }
    obj.values()
        .filter(|c| c.is_object())
        .find_map(|c| pick_num(c, keys))
}
