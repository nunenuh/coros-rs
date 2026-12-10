//! Put workouts on the calendar or take them off. These calls change the user's account.

use super::ScheduledItem;
use crate::{Coros, Error, Result};
use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};

fn day_int(d: NaiveDate) -> i64 {
    d.year() as i64 * 10000 + d.month() as i64 * 100 + d.day() as i64
}

impl Coros {
    /// Put a saved workout on a calendar day (`POST /training/schedule/update`).
    pub async fn schedule_workout(&self, workout_id: &str, day: NaiveDate) -> Result<()> {
        if workout_id.is_empty() {
            return Err(Error::InvalidInput("workout_id is empty".into()));
        }
        let body = json!({
            "entities": [{"happenDay": day_int(day), "programId": workout_id}],
            "programs": [{"id": workout_id}],
        });
        let _: Value = self.post_json("/training/schedule/update", &body).await?;
        Ok(())
    }

    /// Remove an entry (status 3). The entry must come from [`Coros::schedule`].
    pub async fn unschedule(&self, item: &ScheduledItem) -> Result<()> {
        let (Some(id_in_plan), Some(plan_id)) = (&item.id_in_plan, &item.plan_id) else {
            return Err(Error::InvalidInput(
                "entry has no idInPlan/planId; read it with schedule() first".into(),
            ));
        };
        let body = json!({
            "entities": [{"happenDay": day_int(item.date), "idInPlan": id_in_plan, "planId": plan_id, "status": 3}],
            "programs": [],
        });
        let _: Value = self.post_json("/training/schedule/update", &body).await?;
        Ok(())
    }
}
