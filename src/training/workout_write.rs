//! Create, change and delete workouts. These calls change the user's account.

use super::text;
use crate::{Coros, Error, Result, SportType};
use serde_json::{json, Value};

/// What a step is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    /// Warm-up.
    Warmup,
    /// Hard part.
    Interval,
    /// Cool-down.
    Cooldown,
    /// Recovery.
    Rest,
}

/// How a step ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StepEnd {
    /// After this many seconds.
    Time(u32),
    /// After this many metres.
    Distance(u32),
}

/// One step of a new workout.
#[derive(Debug, Clone, PartialEq)]
pub struct DraftStep {
    /// Step title.
    pub name: String,
    /// What it is.
    pub kind: StepKind,
    /// How it ends.
    pub end: StepEnd,
    /// Optional heart-rate target `(low, high)` in bpm, each 30..=250.
    pub hr_target: Option<(u16, u16)>,
}

/// A workout to create or replace.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkoutDraft {
    /// Title.
    pub name: String,
    /// Sport.
    pub sport: SportType,
    /// Steps in order (at least one).
    pub steps: Vec<DraftStep>,
}

impl StepKind {
    /// COROS step-type code (from other clients; unconfirmed).
    fn code(self) -> u8 {
        match self {
            StepKind::Warmup => 1,
            StepKind::Interval => 2,
            StepKind::Cooldown => 3,
            StepKind::Rest => 4,
        }
    }
}

impl WorkoutDraft {
    fn validate(&self) -> Result<()> {
        let bad = |m: &str| Err(Error::InvalidInput(m.into()));
        if self.name.trim().is_empty() {
            return bad("workout name is empty");
        }
        if self.steps.is_empty() {
            return bad("a workout needs at least one step");
        }
        for s in &self.steps {
            match s.end {
                StepEnd::Time(0) | StepEnd::Distance(0) => {
                    return bad("a step needs a duration or distance above zero")
                }
                _ => {}
            }
            if let Some((lo, hi)) = s.hr_target {
                if !(30..=250).contains(&lo) || !(30..=250).contains(&hi) || lo > hi {
                    return bad("heart-rate target must be 30..=250 bpm with low <= high");
                }
            }
        }
        Ok(())
    }

    fn to_json(&self) -> Value {
        let exercises: Vec<Value> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mut e = json!({"sortNo": i + 1, "name": s.name, "exerciseType": s.kind.code()});
                match s.end {
                    StepEnd::Time(t) => e["duration"] = json!(t),
                    StepEnd::Distance(d) => e["distance"] = json!(d),
                }
                if let Some((lo, hi)) = s.hr_target {
                    e["targetType"] = json!(1);
                    e["targetValue"] = json!(lo);
                    e["targetValueExtend"] = json!(hi);
                }
                e
            })
            .collect();
        json!({"name": self.name, "sportType": self.sport.code(), "exercises": exercises})
    }
}

/// Copy COROS's `plan*` totals from a calculate reply onto a program.
///
/// Confirmed on a real account: the reply carries `plan*` totals that the program
/// stores under plain names.
pub(super) fn apply_calculation(program: &mut Value, calc: &Value) {
    if let Some(base) = program.as_object_mut() {
        for (to, from) in [
            ("distance", "planDistance"),
            ("duration", "planDuration"),
            ("trainingLoad", "planTrainingLoad"),
            ("elevGain", "planElevGain"),
            ("pitch", "planPitch"),
            ("totalSets", "planSets"),
            ("hybridTotalSets", "planHybridTotalSets"),
            ("exerciseBarChart", "exerciseBarChart"),
            ("distanceDisplayUnit", "distanceDisplayUnit"),
        ] {
            if let Some(v) = calc.get(from).filter(|v| !v.is_null()) {
                base.insert(to.to_string(), v.clone());
            }
        }
    }
}

/// Keys that belong to the source workout and must not be sent when creating a copy.
pub(super) const COPY_RESET: [&str; 12] = [
    "id",
    "userId",
    "createTimestamp",
    "planId",
    "planIdIndex",
    "planProgramId",
    "idInPlan",
    "originId",
    "sourceId",
    "authorId",
    "nickname",
    "headPic",
];

impl Coros {
    /// Ask COROS to fill in computed fields, merged over the draft.
    async fn calculate(&self, draft: &WorkoutDraft) -> Result<Value> {
        draft.validate()?;
        let mut program = draft.to_json();
        let calc: Value = self
            .post_json("/training/program/calculate", &program)
            .await?;
        apply_calculation(&mut program, &calc);
        Ok(program)
    }

    /// Create a workout from a draft: `calculate` then `add`. Returns the new id.
    ///
    /// **Unconfirmed:** on a real account (US, 2026-12-11) a program built from a draft
    /// was rejected with error 1001 (nothing was created). Real programs are richer
    /// (catalogue exercises, grouped steps, sport code 1 for running). Prefer
    /// [`Coros::duplicate_workout`].
    pub async fn create_workout(&self, draft: &WorkoutDraft) -> Result<String> {
        let program = self.calculate(draft).await?;
        let reply: Value = self.post_json("/training/program/add", &program).await?;
        text(Some(&reply))
            .or_else(|| text(reply.get("id")))
            .ok_or_else(|| Error::Api {
                code: "no-id".into(),
                message: "add returned no workout id".into(),
            })
    }

    /// Replace a workout's content from a draft. **Unconfirmed** like [`Coros::create_workout`];
    /// [`Coros::rename_workout`] is the confirmed way to change a saved workout.
    pub async fn update_workout(&self, id: &str, draft: &WorkoutDraft) -> Result<()> {
        super::check_id(id)?;
        let mut program = self.calculate(draft).await?;
        program["id"] = json!(id);
        let _: Value = self.post_json("/training/program/update", &program).await?;
        Ok(())
    }

    /// Delete one workout.
    pub async fn delete_workout(&self, id: &str) -> Result<()> {
        super::check_id(id)?;
        let _: Value = self
            .post_json("/training/program/delete", &json!([id]))
            .await?;
        Ok(())
    }

    /// Read a saved workout's whole program (`GET /training/program/detail`).
    pub(super) async fn program(&self, id: &str) -> Result<Value> {
        self.get_json(
            "/training/program/detail",
            &[
                ("id", id.to_string()),
                ("supportRestExercise", "1".to_string()),
            ],
        )
        .await
    }

    /// Copy a saved workout under a new name; returns the new id.
    ///
    /// Confirmed on a real account (US): the source's own detail reply is a valid
    /// program once its identity fields are reset, then `calculate` and `add`.
    pub async fn duplicate_workout(&self, source_id: &str, new_name: &str) -> Result<String> {
        super::check_id(source_id)?;
        if new_name.trim().is_empty() {
            return Err(Error::InvalidInput("name is empty".into()));
        }
        let mut program = self.program(source_id).await?;
        if let Some(m) = program.as_object_mut() {
            for k in COPY_RESET {
                m.remove(k);
            }
            m.insert("name".into(), json!(new_name.trim()));
        }
        let calc: Value = self
            .post_json("/training/program/calculate", &program)
            .await?;
        apply_calculation(&mut program, &calc);
        let reply: Value = self.post_json("/training/program/add", &program).await?;
        text(Some(&reply))
            .or_else(|| text(reply.get("id")))
            .ok_or_else(|| Error::Api {
                code: "no-id".into(),
                message: "add returned no workout id".into(),
            })
    }

    /// Rename a saved workout, keeping everything else.
    pub async fn rename_workout(&self, id: &str, new_name: &str) -> Result<()> {
        super::check_id(id)?;
        if new_name.trim().is_empty() {
            return Err(Error::InvalidInput("name is empty".into()));
        }
        let mut program = self.program(id).await?;
        program["name"] = json!(new_name.trim());
        let _: Value = self.post_json("/training/program/update", &program).await?;
        Ok(())
    }
}
