//! Add, change and delete your own strength exercises. These calls change the user's account.

use super::text;
use crate::{Coros, Error, Result};
use serde_json::{json, Value};

/// Longest exercise name accepted before a request is made.
pub const MAX_EXERCISE_NAME_CHARS: usize = 100;

/// A strength exercise of your own. `part`, `muscle` and `equipment` are COROS's category codes
/// (the `part`, `muscle` and `equipment` lists of an exercise from [`Coros::exercises`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ExerciseDraft {
    /// Name shown in the app.
    pub name: String,
    /// Description.
    pub overview: String,
    /// Body part code; `0` means none, which then needs a muscle.
    pub part: i64,
    /// Muscle code.
    pub muscle: Option<i64>,
    /// Equipment code.
    pub equipment: Option<i64>,
}

/// What to change on one of your exercises. Leave a field unset to keep it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExerciseEdit {
    name: Option<String>,
    overview: Option<String>,
}

impl ExerciseEdit {
    /// An edit that changes nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the name.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.name = Some(name.to_string());
        self
    }

    /// Set the description.
    #[must_use]
    pub fn overview(mut self, overview: &str) -> Self {
        self.overview = Some(overview.to_string());
        self
    }
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.chars().count() > MAX_EXERCISE_NAME_CHARS {
        return Err(Error::InvalidInput(format!(
            "exercise name must be 1 to {MAX_EXERCISE_NAME_CHARS} characters"
        )));
    }
    Ok(())
}

fn codes(c: Option<i64>) -> Value {
    c.map_or_else(|| json!([]), |c| json!([c]))
}

impl Coros {
    /// Add an exercise of your own (`POST /training/exercise/add`). Returns its id.
    pub async fn add_exercise(&self, draft: &ExerciseDraft) -> Result<String> {
        check_name(&draft.name)?;
        if draft.part < 0
            || draft.muscle.is_some_and(|m| m < 0)
            || draft.equipment.is_some_and(|e| e < 0)
        {
            return Err(Error::InvalidInput(
                "category codes cannot be negative".into(),
            ));
        }
        if draft.part == 0 && draft.muscle.is_none() {
            return Err(Error::InvalidInput(
                "an exercise without a body part needs a muscle".into(),
            ));
        }
        // The body the web app's "add exercise" form sends (sport 4 = strength).
        let name = draft.name.trim();
        let body = json!({
            "sportType": 4,
            "exerciseType": 2,
            "name": name,
            "overview": draft.overview,
            "part": [draft.part],
            "muscle": codes(draft.muscle),
            "muscleRelevance": [],
            "equipment": codes(draft.equipment),
            "access": 1,
            "intensityCustom": 0,
            "intensityMultiplier": 0,
            "intensityType": 1,
            "intensityValue": 0,
            "intensityValueExtend": 0,
            "restType": 1,
            "restValue": 30,
            "targetType": 3,
            "targetValue": 15,
        });
        let reply: Value = self.post_json("/training/exercise/add", &body).await?;
        if let Some(id) = text(Some(&reply)).or_else(|| text(reply.get("id"))) {
            return Ok(id);
        }
        // The reply carried no id: find the exercise just made by its name.
        let found = self.exercises().await?;
        found
            .into_iter()
            .filter(|e| e.raw.get("access").and_then(Value::as_i64) == Some(1))
            .filter(|e| e.name.as_deref() == Some(name))
            .max_by_key(|e| {
                e.raw
                    .get("createTimestamp")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
            })
            .map(|e| e.id)
            .ok_or_else(|| Error::Api {
                code: "no-id".into(),
                message: "add returned no exercise id".into(),
            })
    }

    /// Change the name or description of one of your exercises (`POST /training/exercise/update`,
    /// body the exercise as read with the change applied).
    pub async fn update_exercise(&self, id: &str, edit: &ExerciseEdit) -> Result<()> {
        super::check_id(id)?;
        if edit.name.is_none() && edit.overview.is_none() {
            return Err(Error::InvalidInput("nothing to change".into()));
        }
        if let Some(n) = &edit.name {
            check_name(n)?;
        }
        let mut body = self
            .exercises()
            .await?
            .into_iter()
            .find(|e| e.id == id)
            .map(|e| e.raw)
            .ok_or_else(|| Error::InvalidInput("no exercise with that id".into()))?;
        if body.get("access").and_then(Value::as_i64) == Some(0) {
            return Err(Error::InvalidInput(
                "only your own exercises can be changed".into(),
            ));
        }
        if let Some(n) = &edit.name {
            body["name"] = json!(n.trim());
        }
        if let Some(o) = &edit.overview {
            body["overview"] = json!(o);
        }
        let _: Value = self.post_json("/training/exercise/update", &body).await?;
        Ok(())
    }

    /// Delete one of your exercises (`POST /training/exercise/delete`, body `[id]`).
    /// Permanent. A catalogue exercise is refused before any request.
    pub async fn delete_exercise(&self, id: &str) -> Result<()> {
        super::check_id(id)?;
        let own = self
            .exercises()
            .await?
            .into_iter()
            .find(|e| e.id == id)
            .is_some_and(|e| e.raw.get("access").and_then(Value::as_i64) != Some(0));
        if !own {
            return Err(Error::InvalidInput(
                "only your own exercises can be deleted".into(),
            ));
        }
        let _: Value = self
            .post_json("/training/exercise/delete", &json!([id]))
            .await?;
        Ok(())
    }
}
