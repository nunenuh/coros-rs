//! Sleep stages, from the phone-app API (the web API only has overnight HRV).

use super::pick_num;
use crate::{Coros, Error, Result};
use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Longest range accepted in one call, in days.
pub const MAX_SLEEP_DAYS: i64 = 366;

/// One night. All durations are minutes; missing values are `None`. COROS does not send
/// bedtime or wake time here.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SleepNight {
    /// The day COROS files the night under.
    pub date: NaiveDate,
    /// Total sleep.
    pub total_minutes: Option<f64>,
    /// Deep sleep.
    pub deep_minutes: Option<f64>,
    /// Light sleep.
    pub light_minutes: Option<f64>,
    /// REM sleep.
    pub rem_minutes: Option<f64>,
    /// Time awake.
    pub awake_minutes: Option<f64>,
    /// Naps ("short sleep").
    pub nap_minutes: Option<f64>,
    /// Average heart rate asleep, bpm.
    pub avg_hr_bpm: Option<f64>,
    /// Lowest heart rate asleep, bpm.
    pub min_hr_bpm: Option<f64>,
    /// Highest heart rate asleep, bpm.
    pub max_hr_bpm: Option<f64>,
    /// COROS's sleep score; `None` when it sent -1 or nothing.
    pub score: Option<f64>,
    /// The row as sent.
    pub raw: Value,
}

impl Coros {
    /// Sleep for `from..=to` (at most 366 days), sorted by date without duplicates.
    /// Rows without a valid date are skipped.
    ///
    /// Uses the phone-app API with its own login, so the client must have been built with
    /// the account and password. Unofficial and checked on a US account only.
    pub async fn sleep(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<SleepNight>> {
        if from > to {
            return Err(Error::InvalidInput("`from` is after `to`".into()));
        }
        if (to - from).num_days() >= MAX_SLEEP_DAYS {
            return Err(Error::InvalidInput(format!(
                "range is longer than {MAX_SLEEP_DAYS} days"
            )));
        }
        let body = json!({
            "allDeviceSleep": 1,
            "dataType": [5],
            "dataVersion": 0,
            "startTime": day_int(from),
            "endTime": day_int(to),
            "statisticType": 1,
        });
        let data = self
            .mobile_post("/coros/data/statistic/daily", &body)
            .await?;
        let mut rows: BTreeMap<NaiveDate, SleepNight> = BTreeMap::new();
        if let Some(Value::Array(list)) = data.pointer("/statisticData/dayDataList") {
            for row in list {
                if let Some(n) = parse_night(row) {
                    rows.entry(n.date).or_insert(n);
                }
            }
        }
        Ok(rows.into_values().collect())
    }
}

fn day_int(d: NaiveDate) -> i64 {
    d.year() as i64 * 10000 + d.month() as i64 * 100 + d.day() as i64
}

fn parse_night(row: &Value) -> Option<SleepNight> {
    let n = pick_num(row.as_object().map(|_| row)?, &["happenDay"])? as i64;
    let date = NaiveDate::from_ymd_opt(
        i32::try_from(n / 10000).ok()?,
        u32::try_from((n / 100) % 100).ok()?,
        u32::try_from(n % 100).ok()?,
    )?;
    let sd = row.get("sleepData").unwrap_or(&Value::Null);
    let get = |k: &str| sd.get(k).and_then(super::as_num);
    let score = row
        .get("performance")
        .and_then(super::as_num)
        .filter(|s| *s >= 0.0);
    Some(SleepNight {
        date,
        total_minutes: get("totalSleepTime"),
        deep_minutes: get("deepTime"),
        light_minutes: get("lightTime"),
        rem_minutes: get("eyeTime"),
        awake_minutes: get("wakeTime"),
        nap_minutes: get("shortSleepTime"),
        avg_hr_bpm: get("avgHeartRate"),
        min_hr_bpm: get("minHeartRate"),
        max_hr_bpm: get("maxHeartRate"),
        score,
        raw: row.clone(),
    })
}
