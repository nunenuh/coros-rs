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
    /// Create a plan (`POST /training/plan/add`). Returns the new id.
    pub async fn create_plan(&self, draft: &PlanDraft) -> Result<String> {
        let bad = |m: &str| Err(Error::InvalidInput(m.into()));
        if draft.name.trim().is_empty() {
            return bad("plan name is empty");
        }
        if draft.days.is_empty() {
            return bad("a plan needs at least one day");
        }
        if draft.days.iter().any(|d| d.workout_id.is_empty()) {
            return bad("every day needs a workout id");
        }
        let entities: Vec<Value> = draft
            .days
            .iter()
            .map(|d| json!({"dayNo": d.offset_day, "programId": d.workout_id}))
            .collect();
        let body = json!({"name": draft.name, "entities": entities});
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
        if id.is_empty() {
            return Err(Error::InvalidInput("id is empty".into()));
        }
        let _: Value = self
            .post_json("/training/plan/delete", &json!([id]))
            .await?;
        Ok(())
    }
}
