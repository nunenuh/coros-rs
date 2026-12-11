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
