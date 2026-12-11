//! Put workouts on the calendar or take them off. These calls change the user's account.

use super::ScheduledItem;
use crate::{Coros, Error, Result};
use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};

pub(super) fn day_int(d: NaiveDate) -> i64 {
    d.year() as i64 * 10000 + d.month() as i64 * 100 + d.day() as i64
}

impl Coros {
    /// Put a saved workout on a calendar day.
    ///
    /// Confirmed flow on a real account: read the day's `maxIdInPlan`, read the
    /// workout, then `POST /training/schedule/update` with the next `idInPlan`.
    pub async fn schedule_workout(&self, workout_id: &str, day: NaiveDate) -> Result<()> {
        super::check_id(workout_id)?;
        let day_text = day_int(day).to_string();
        let cal: Value = self
            .get_json(
                "/training/schedule/query",
                &[
                    ("startDate", day_text.clone()),
                    ("endDate", day_text.clone()),
                    ("supportRestExercise", "1".to_string()),
                ],
            )
            .await?;
        let max = super::text(cal.get("maxIdInPlan"))
            .and_then(|t| t.parse::<i64>().ok())
            .unwrap_or(0);
        let id_in_plan = (max + 1).to_string();
        let mut program: Value = self
            .get_json(
                "/training/program/detail",
                &[
                    ("id", workout_id.to_string()),
                    ("supportRestExercise", "1".to_string()),
                ],
            )
            .await?;
        program["idInPlan"] = json!(id_in_plan);
        let mut entity = json!({
            "happenDay": day_text,
            "idInPlan": id_in_plan,
            "sortNoInSchedule": 1,
        });
        if let Some(chart) = program.get("exerciseBarChart").filter(|c| c.is_array()) {
            entity["exerciseBarChart"] = chart.clone();
        }
        let pb_version = program
            .get("pbVersion")
            .and_then(Value::as_i64)
            .unwrap_or(2);
        let body = json!({
            "entities": [entity],
            "programs": [program],
            "versionObjects": [{"id": id_in_plan, "status": 1}],
            "pbVersion": pb_version,
        });
        let _: Value = self.post_json("/training/schedule/update", &body).await?;
        Ok(())
    }

    /// Remove an entry (version object status 3). The entry must come from [`Coros::schedule`].
    pub async fn unschedule(&self, item: &ScheduledItem) -> Result<()> {
        let (Some(id_in_plan), Some(plan_id)) = (&item.id_in_plan, &item.plan_id) else {
            return Err(Error::InvalidInput(
                "entry has no idInPlan/planId; read it with schedule() first".into(),
            ));
        };
        let plan_program_id =
            super::text(item.raw.get("planProgramId")).unwrap_or_else(|| id_in_plan.clone());
        let body = json!({
            "versionObjects": [{
                "id": id_in_plan,
                "planProgramId": plan_program_id,
                "planId": plan_id,
                "status": 3,
            }],
            "pbVersion": 2,
        });
        let _: Value = self.post_json("/training/schedule/update", &body).await?;
        Ok(())
    }
}

impl Coros {
    /// Copy every entry of one calendar week onto another
    /// (`POST /training/schedule/copyWeek`, query `sourceFirstDayOfWeek` and
    /// `targetFirstDayOfWeek`). Both days are the first day of their week.
    pub async fn copy_week(
        &self,
        source_first_day: NaiveDate,
        target_first_day: NaiveDate,
    ) -> Result<()> {
        if source_first_day == target_first_day {
            return Err(Error::InvalidInput(
                "source and target week are the same".into(),
            ));
        }
        let q = [
            (
                "sourceFirstDayOfWeek",
                day_int(source_first_day).to_string(),
            ),
            (
                "targetFirstDayOfWeek",
                day_int(target_first_day).to_string(),
            ),
        ];
        let _: Value = self
            .post_query("/training/schedule/copyWeek", &q, false)
            .await?;
        Ok(())
    }

    /// Remove every entry of one calendar week
    /// (`POST /training/schedule/deleteWeek`, query `targetFirstDayOfWeek`). Permanent.
    pub async fn delete_week(&self, first_day: NaiveDate) -> Result<()> {
        let q = [("targetFirstDayOfWeek", day_int(first_day).to_string())];
        let _: Value = self
            .post_query("/training/schedule/deleteWeek", &q, false)
            .await?;
        Ok(())
    }

    /// Put a saved plan on the calendar from `start_day`
    /// (`POST /training/schedule/executeSubPlan`, query `subPlanId` and `startDay`).
    pub async fn start_plan(&self, plan_id: &str, start_day: NaiveDate) -> Result<()> {
        super::check_id(plan_id)?;
        let q = [
            ("subPlanId", plan_id.to_string()),
            ("startDay", day_int(start_day).to_string()),
        ];
        let _: Value = self
            .post_query("/training/schedule/executeSubPlan", &q, false)
            .await?;
        Ok(())
    }

    /// Take a running plan off the calendar
    /// (`POST /training/schedule/quitSubPlan`, query `subPlanId`). The id is the running
    /// plan's own id, from [`Coros::running_plans`].
    pub async fn quit_plan(&self, sub_plan_id: &str) -> Result<()> {
        super::check_id(sub_plan_id)?;
        let q = [("subPlanId", sub_plan_id.to_string())];
        let _: Value = self
            .post_query("/training/schedule/quitSubPlan", &q, false)
            .await?;
        Ok(())
    }
}
