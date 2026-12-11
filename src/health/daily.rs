//! Daily metrics over a date range.

use super::pick_num;
use crate::{Coros, Error, Result};
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::Value;
use std::collections::BTreeMap;

/// Longest range asked of COROS in one request, in days.
pub const MAX_RANGE_DAYS: i64 = 168;

/// One day's numbers. Missing values are `None`; the row is kept in `raw`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct DayMetrics {
    /// The day.
    pub date: NaiveDate,
    /// COROS training load.
    pub training_load: Option<f64>,
    /// Overnight HRV, ms.
    pub hrv_ms: Option<f64>,
    /// Resting heart rate, bpm.
    pub resting_hr_bpm: Option<f64>,
    /// The row as sent.
    pub raw: Value,
}

impl Coros {
    /// Daily metrics for `from..=to`, split into requests of at most 168 days,
    /// sorted by date without duplicates. Rows without a valid date are skipped.
    pub async fn daily_metrics(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<DayMetrics>> {
        if from > to {
            return Err(Error::InvalidInput("`from` is after `to`".into()));
        }
        let mut rows: BTreeMap<NaiveDate, DayMetrics> = BTreeMap::new();
        let mut start = from;
        while start <= to {
            let end = start
                .checked_add_signed(Duration::days(MAX_RANGE_DAYS - 1))
                .map_or(to, |e| e.min(to));
            let q = [
                ("startDay", day_int(start).to_string()),
                ("endDay", day_int(end).to_string()),
            ];
            let data: Value = self.get_json("/analyse/dayDetail/query", &q).await?;
            if let Some(Value::Array(list)) = data.get("dayList") {
                for row in list {
                    if let Some(m) = parse_row(row) {
                        rows.entry(m.date).or_insert(m);
                    }
                }
            }
            match end.checked_add_signed(Duration::days(1)) {
                Some(next) => start = next,
                None => break,
            }
        }
        Ok(rows.into_values().collect())
    }
}

fn day_int(d: NaiveDate) -> i64 {
    d.year() as i64 * 10000 + d.month() as i64 * 100 + d.day() as i64
}

fn parse_row(row: &Value) -> Option<DayMetrics> {
    let n = pick_num(row, &["happenDay", "date"])? as i64;
    let date = NaiveDate::from_ymd_opt(
        (n / 10000) as i32,
        ((n / 100) % 100) as u32,
        (n % 100) as u32,
    )?;
    Some(DayMetrics {
        date,
        training_load: pick_num(row, &["trainingLoad"]),
        hrv_ms: pick_num(row, &["avgSleepHrv", "hrv"]),
        resting_hr_bpm: pick_num(row, &["rhr", "restingHr"]),
        raw: row.clone(),
    })
}
