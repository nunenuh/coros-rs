//! Create and delete plans. These calls change the user's account.

use super::text;
use crate::{Coros, Error, Result};
use serde_json::{json, Value};

/// One day of a new plan.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanDraftDay {
    /// Days from the plan start (0-based).
    pub offset_day: u32,
    /// A saved workout id.
    pub workout_id: String,
}

/// A plan to create.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanDraft {
    /// Title.
    pub name: String,
    /// Days (at least one).
    pub days: Vec<PlanDraftDay>,
}

impl Coros {
    /// Create a library plan from copies of saved workouts (`POST /training/plan/add`).
    /// Returns the new id. The plan is not put on the calendar.
    pub async fn create_plan(&self, draft: &PlanDraft) -> Result<String> {
        let bad = |m: &str| Err(Error::InvalidInput(m.into()));
        if draft.name.trim().is_empty() {
            return bad("plan name is empty");
        }
        if draft.days.is_empty() {
            return bad("a plan needs at least one day");
        }
        if draft
            .days
            .iter()
            .any(|d| super::check_id(&d.workout_id).is_err())
        {
            return bad("every day needs a workout id");
        }
        // Confirmed on a real account (US): a library plan (never activated) is built from
        // copies of saved workouts, each reset, calculated and given an `idInPlan`.
        let mut programs = Vec::new();
        let mut entities = Vec::new();
        let mut pb_version = 2;
        for (i, day) in draft.days.iter().enumerate() {
            let id_in_plan = (i + 1) as i64;
            let mut program = self.program(&day.workout_id).await?;
            if let Some(m) = program.as_object_mut() {
                for k in super::workout_write::COPY_RESET {
                    m.remove(k);
                }
            }
            let calc: Value = self
                .post_json("/training/program/calculate", &program)
                .await?;
            super::workout_write::apply_calculation(&mut program, &calc);
            pb_version = pb_version.max(
                program
                    .get("pbVersion")
                    .and_then(Value::as_i64)
                    .unwrap_or(2),
            );
            program["idInPlan"] = json!(id_in_plan);
            entities.push(json!({
                "happenDay": "",
                "idInPlan": id_in_plan,
                "dayNo": day.offset_day,
                "sortNo": id_in_plan,
                "sortNoInPlan": id_in_plan,
                "sortNoInSchedule": id_in_plan,
                "exerciseBarChart": program.get("exerciseBarChart").cloned().unwrap_or(Value::Null),
            }));
            programs.push(program);
        }
        let n = programs.len() as i64;
        let total_day = draft.days.iter().map(|d| d.offset_day).max().unwrap_or(0) as i64 + 1;
        let weeks = ((total_day + 6) / 7).max(1);
        let body = json!({
            "name": draft.name.trim(),
            "overview": "",
            "entities": entities,
            "programs": programs,
            "weekStages": [],
            "maxIdInPlan": n,
            "totalDay": total_day,
            "unit": 1,
            "sourceId": "",
            "sourceUrl": "",
            "minWeeks": weeks,
            "maxWeeks": weeks,
            "region": self.region_id(),
            "pbVersion": pb_version,
            "versionObjects": (1..=n).map(|i| json!({"id": i, "status": 1})).collect::<Vec<_>>(),
        });
        let reply: Value = self.post_json("/training/plan/add", &body).await?;
        text(Some(&reply))
            .or_else(|| text(reply.get("id")))
            .ok_or_else(|| Error::Api {
                code: "no-id".into(),
                message: "add returned no plan id".into(),
            })
    }

    /// Delete one plan (`POST /training/plan/delete`).
    pub async fn delete_plan(&self, id: &str) -> Result<()> {
        super::check_id(id)?;
        let _: Value = self
            .post_json("/training/plan/delete", &json!([id]))
            .await?;
        Ok(())
    }
}

/// What to change on a saved plan. Leave a field unset to keep it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanEdit {
    name: Option<String>,
    overview: Option<String>,
}

impl PlanEdit {
    /// An edit that changes nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the title.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.name = Some(name.to_string());
        self
    }

    /// Set the overview text.
    #[must_use]
    pub fn overview(mut self, overview: &str) -> Self {
        self.overview = Some(overview.to_string());
        self
    }
}

const MAX_PLAN_NAME_CHARS: usize = 200;

fn check_plan_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.chars().count() > MAX_PLAN_NAME_CHARS {
        return Err(Error::InvalidInput(format!(
            "plan name must be 1 to {MAX_PLAN_NAME_CHARS} characters"
        )));
    }
    Ok(())
}

impl Coros {
    /// The plan as the web app's editor reads it (`supportRestExercise=1`), ready to send back.
    async fn plan_body(&self, id: &str) -> Result<Value> {
        let mut body: Value = self
            .get_json(
                "/training/plan/detail",
                &[
                    ("id", id.to_string()),
                    ("supportRestExercise", "1".to_string()),
                    ("region", self.region_id().to_string()),
                ],
            )
            .await?;
        // The web app drops this client-side field before it saves or copies a plan.
        if let Some(Value::Array(weeks)) = body.get_mut("weekStages") {
            for w in weeks {
                if let Some(m) = w.as_object_mut() {
                    m.remove("firstDayInWeek");
                }
            }
        }
        Ok(body)
    }

    /// Copy a saved plan under a new name (`POST /training/plan/copy`, query `id` and `region`,
    /// body the plan as read). Returns the new plan's id.
    pub async fn copy_plan(&self, id: &str, name: &str) -> Result<String> {
        super::check_id(id)?;
        check_plan_name(name)?;
        let mut body = self.plan_body(id).await?;
        body["name"] = json!(name.trim());
        let q = [
            ("id", id.to_string()),
            ("region", self.region_id().to_string()),
        ];
        let reply: Value = self
            .post_json_query("/training/plan/copy", &q, &body)
            .await?;
        text(Some(&reply))
            .or_else(|| text(reply.get("id")))
            .ok_or_else(|| Error::Api {
                code: "no-id".into(),
                message: "copy returned no plan id".into(),
            })
    }

    /// Change a saved plan's name or overview (`POST /training/plan/update`, body the plan as
    /// read with the change applied).
    pub async fn update_plan(&self, id: &str, edit: &PlanEdit) -> Result<()> {
        super::check_id(id)?;
        if edit.name.is_none() && edit.overview.is_none() {
            return Err(Error::InvalidInput("nothing to change".into()));
        }
        if let Some(n) = &edit.name {
            check_plan_name(n)?;
        }
        let mut body = self.plan_body(id).await?;
        if let Some(n) = &edit.name {
            body["name"] = json!(n.trim());
        }
        if let Some(o) = &edit.overview {
            body["overview"] = json!(o);
        }
        let _: Value = self.post_json("/training/plan/update", &body).await?;
        Ok(())
    }
}

/// How far a plan sync has got (`GET /training/plan/syncstatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlanSyncState {
    /// Still running (`1`).
    Running,
    /// Finished (`2`).
    Done,
    /// Any other code, unchanged.
    Other(i64),
}

/// A task id or state code from a reply: a number, a numeric string, or an object holding it
/// under `value` or `taskId`.
fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Object(m) => m.get("value").or_else(|| m.get("taskId")).and_then(scalar),
        _ => None,
    }
}

impl Coros {
    /// Re-apply a library plan to the calendar copy that is already running
    /// (`POST /training/plan/sync`, query `planId`). Returns the task id to pass to
    /// [`Coros::plan_sync_status`].
    ///
    /// The web app offers this when a plan that is already on the calendar is dragged there
    /// again ("update plan"). It does not send anything to a watch.
    pub async fn sync_plan(&self, plan_id: &str) -> Result<String> {
        super::check_id(plan_id)?;
        let q = [("planId", plan_id.to_string())];
        let v: Value = self.post_query("/training/plan/sync", &q, false).await?;
        scalar(&v).ok_or_else(|| Error::InvalidInput("COROS returned no sync task id".into()))
    }

    /// The state of a sync task (`GET /training/plan/syncstatus`, query `taskId`).
    pub async fn plan_sync_status(&self, task_id: &str) -> Result<PlanSyncState> {
        super::check_id(task_id)?;
        let v: Value = self
            .get_json(
                "/training/plan/syncstatus",
                &[("taskId", task_id.to_string())],
            )
            .await?;
        Ok(match scalar(&v).and_then(|s| s.parse::<i64>().ok()) {
            Some(1) => PlanSyncState::Running,
            Some(2) => PlanSyncState::Done,
            Some(c) => PlanSyncState::Other(c),
            None => PlanSyncState::Other(0),
        })
    }
}
