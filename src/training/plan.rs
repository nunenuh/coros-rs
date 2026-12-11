//! Training plans.

use super::{list_of, text};
use crate::health::as_num;
use crate::{Coros, Result};
use serde_json::Value;

/// A plan in the list.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PlanSummary {
    /// Plan id, kept as text.
    pub id: String,
    /// Title.
    pub name: Option<String>,
    /// The entry as sent.
    pub raw: Value,
}

/// One scheduled day inside a plan.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PlanDay {
    /// Days from the plan start (0-based as sent).
    pub offset_day: i64,
    /// The workout on that day, when given.
    pub workout_id: Option<String>,
    /// The entry as sent.
    pub raw: Value,
}

/// A plan with its day entries sorted by day.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Plan {
    /// Plan id, kept as text.
    pub id: String,
    /// Title.
    pub name: Option<String>,
    /// Day entries, sorted by `offset_day`.
    pub days: Vec<PlanDay>,
    /// The whole reply, unchanged.
    pub raw: Value,
}

impl Coros {
    /// All plans (`POST /training/plan/query`).
    pub async fn plans(&self) -> Result<Vec<PlanSummary>> {
        let items = self
            .post_pages("/training/plan/query", &["dataList", "planList", "list"])
            .await?;
        Ok(items
            .into_iter()
            .filter_map(|it| {
                Some(PlanSummary {
                    id: text(it.get("id"))?,
                    name: text(it.get("name")),
                    raw: it,
                })
            })
            .collect())
    }

    /// One plan (`GET /training/plan/detail`).
    pub async fn plan(&self, id: &str) -> Result<Plan> {
        super::check_id(id)?;
        let raw: Value = self
            .get_json("/training/plan/detail", &[("id", id.to_string())])
            .await?;
        let mut days: Vec<PlanDay> = list_of(&raw, &["entities", "dayList", "days"])
            .iter()
            .filter_map(|d| {
                let offset_day = d
                    .get("dayNo")
                    .or_else(|| d.get("offsetDay"))
                    .and_then(as_num)? as i64;
                let workout_id = text(d.get("programId").or_else(|| d.get("workoutId")));
                Some(PlanDay {
                    offset_day,
                    workout_id,
                    raw: d.clone(),
                })
            })
            .collect();
        days.sort_by_key(|d| d.offset_day);
        Ok(Plan {
            id: text(raw.get("id")).unwrap_or_else(|| id.to_string()),
            name: text(raw.get("name")),
            days,
            raw,
        })
    }
}

impl Coros {
    /// Plans that are running on the calendar (`POST /training/plan/query`, body
    /// `{statusList: [1]}`). A running plan's id is what [`Coros::quit_plan`] takes.
    pub async fn running_plans(&self) -> Result<Vec<PlanSummary>> {
        let data: Value = self
            .post_json(
                "/training/plan/query",
                &serde_json::json!({"statusList": [1]}),
            )
            .await?;
        Ok(list_of(&data, &["dataList", "planList", "list"])
            .iter()
            .filter_map(|it| {
                Some(PlanSummary {
                    id: text(it.get("id"))?,
                    name: text(it.get("name")),
                    raw: it.clone(),
                })
            })
            .collect())
    }
}
