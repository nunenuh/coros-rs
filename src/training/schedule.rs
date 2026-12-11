//! The calendar and the exercise catalogue.

use super::{list_of, text};
use crate::health::as_num;
use crate::{Coros, Error, Result};
use chrono::{Datelike, NaiveDate};
use serde_json::Value;

/// One entry on the calendar.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledItem {
    /// The day.
    pub date: NaiveDate,
    /// Id of the entry inside its plan (needed to move or remove it).
    pub id_in_plan: Option<String>,
    /// Plan id (needed to move or remove it).
    pub plan_id: Option<String>,
    /// The workout scheduled, when given.
    pub workout_id: Option<String>,
    /// COROS status code.
    pub status: Option<i64>,
    /// The entry as sent.
    pub raw: Value,
}

/// A strength exercise from the catalogue.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Exercise {
    /// Exercise id, kept as text.
    pub id: String,
    /// Name.
    pub name: Option<String>,
    /// The entry as sent.
    pub raw: Value,
}

fn day_int(d: NaiveDate) -> i64 {
    d.year() as i64 * 10000 + d.month() as i64 * 100 + d.day() as i64
}

impl Coros {
    /// What is scheduled for `from..=to`, sorted by date (`GET /training/schedule/query`).
    pub async fn schedule(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<ScheduledItem>> {
        if from > to {
            return Err(Error::InvalidInput("`from` is after `to`".into()));
        }
        let q = [
            ("startDate", day_int(from).to_string()),
            ("endDate", day_int(to).to_string()),
            ("supportRestExercise", "1".to_string()),
        ];
        let data: Value = self.get_json("/training/schedule/query", &q).await?;
        let mut items: Vec<ScheduledItem> = list_of(&data, &["entities", "dataList", "list"])
            .iter()
            .filter_map(|e| {
                let n = e.get("happenDay").and_then(as_num)? as i64;
                let date = NaiveDate::from_ymd_opt(
                    (n / 10000) as i32,
                    ((n / 100) % 100) as u32,
                    (n % 100) as u32,
                )?;
                Some(ScheduledItem {
                    date,
                    id_in_plan: text(e.get("idInPlan")),
                    plan_id: text(e.get("planId")),
                    workout_id: text(e.get("programId")),
                    status: e.get("status").and_then(as_num).map(|n| n as i64),
                    raw: e.clone(),
                })
            })
            .collect();
        items.sort_by_key(|i| i.date);
        Ok(items)
    }

    /// The exercise catalogue, every sport (`GET /training/exercise/query`).
    ///
    /// Confirmed on a real account: this is a plain GET and a `sportType` filter
    /// with COROS's sport codes returned nothing, so filter on `Exercise::raw` instead.
    pub async fn exercises(&self) -> Result<Vec<Exercise>> {
        let data: Value = self.get_json("/training/exercise/query", &[]).await?;
        Ok(list_of(&data, &["dataList", "list", "exercises"])
            .iter()
            .filter_map(|e| {
                Some(Exercise {
                    id: text(e.get("id"))?,
                    name: text(e.get("name")),
                    raw: e.clone(),
                })
            })
            .collect())
    }
}

/// Planned and actual totals for a day or a week. The distance arrives as text; it is parsed
/// here. Units are as COROS sends them (durations in seconds); the whole block is in `raw`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct TrainSum {
    /// Activities done.
    pub actual_count: Option<f64>,
    /// Distance done.
    pub actual_distance: Option<f64>,
    /// Time done, seconds.
    pub actual_duration_s: Option<f64>,
    /// Training load done.
    pub actual_training_load: Option<f64>,
    /// Acute training index (days only).
    pub actual_ati: Option<f64>,
    /// Chronic training index (days only).
    pub actual_cti: Option<f64>,
    /// Workouts planned.
    pub plan_count: Option<f64>,
    /// Distance planned.
    pub plan_distance: Option<f64>,
    /// Time planned, seconds.
    pub plan_duration_s: Option<f64>,
    /// Training load planned.
    pub plan_training_load: Option<f64>,
    /// The whole block, unchanged.
    pub raw: Value,
}

/// One day of the calendar totals.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct DaySum {
    /// The day.
    pub date: NaiveDate,
    /// Its totals.
    pub sum: TrainSum,
}

/// One week of the calendar totals.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct WeekSum {
    /// First day of the week as COROS sends it.
    pub first_day: NaiveDate,
    /// Its totals.
    pub sum: TrainSum,
}

/// Calendar totals (`GET /training/schedule/querysum`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ScheduleSummary {
    /// One entry per day.
    pub days: Vec<DaySum>,
    /// Today's totals.
    pub today: Option<TrainSum>,
    /// One entry per week.
    pub weeks: Vec<WeekSum>,
    /// The whole reply, unchanged.
    pub raw: Value,
}

fn train_sum(v: &Value) -> TrainSum {
    let n = |k: &str| v.get(k).and_then(as_num);
    TrainSum {
        actual_count: n("actualCount"),
        actual_distance: n("actualDistance"),
        actual_duration_s: n("actualDuration"),
        actual_training_load: n("actualTrainingLoad"),
        actual_ati: n("actualAti"),
        actual_cti: n("actualCti"),
        plan_count: n("planCount"),
        plan_distance: n("planDistance"),
        plan_duration_s: n("planDuration"),
        plan_training_load: n("planTrainingLoad"),
        raw: v.clone(),
    }
}

fn day_from(v: Option<&Value>) -> Option<NaiveDate> {
    let n = v.and_then(as_num)? as i64;
    NaiveDate::from_ymd_opt(
        (n / 10000) as i32,
        ((n / 100) % 100) as u32,
        (n % 100) as u32,
    )
}

impl Coros {
    /// Planned and actual totals per day and week for `from..=to`
    /// (`GET /training/schedule/querysum`).
    pub async fn schedule_summary(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<ScheduleSummary> {
        if from > to {
            return Err(Error::InvalidInput("`from` is after `to`".into()));
        }
        let q = [
            ("startDate", day_int(from).to_string()),
            ("endDate", day_int(to).to_string()),
        ];
        let raw: Value = self.get_json("/training/schedule/querysum", &q).await?;
        let list = |k: &str| {
            raw.get(k)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|e| e.is_object())
        };
        let days = list("dayTrainSums")
            .filter_map(|d| {
                Some(DaySum {
                    date: day_from(d.get("happenDay"))?,
                    sum: train_sum(d.get("dayTrainSum")?),
                })
            })
            .collect();
        let weeks = list("weekTrains")
            .filter_map(|w| {
                Some(WeekSum {
                    first_day: day_from(w.get("firstDayInWeek"))?,
                    sum: train_sum(w.get("weekTrainSum")?),
                })
            })
            .collect();
        let today = raw
            .get("todayTrainingSum")
            .filter(|t| t.is_object())
            .map(train_sum);
        Ok(ScheduleSummary {
            days,
            today,
            weeks,
            raw,
        })
    }
}
