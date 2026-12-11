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

/// Most a step may last, in seconds (24 h).
const MAX_STEP_SECONDS: u32 = 86_400;
/// Longest step distance, in metres (1000 km).
const MAX_STEP_METRES: u32 = 1_000_000;

impl StepKind {
    /// The COROS catalogue exercise a step is built from, as
    /// `(exerciseType, originId, catalogue name, overview, default intensityType)`.
    /// Read from the account's own exercise catalogue for running (US, 2026-12-11).
    fn template(self) -> (u8, &'static str, &'static str, &'static str, u8) {
        match self {
            StepKind::Warmup => (1, "425895398452936705", "T1120", "sid_run_warm_up_dist", 0),
            StepKind::Interval => (2, "426109589008859136", "T3001", "sid_run_training", 0),
            StepKind::Cooldown => (
                3,
                "425895456971866112",
                "T1122",
                "sid_run_cool_down_dist",
                0,
            ),
            StepKind::Rest => (4, "425895332954685440", "T1123", "sid_run_rest_time", 1),
        }
    }
}

impl WorkoutDraft {
    fn validate(&self) -> Result<()> {
        let bad = |m: &str| Err(Error::InvalidInput(m.into()));
        if self.sport != SportType::Run {
            return bad("only Run workouts can be built from a draft");
        }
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
                StepEnd::Time(t) if t > MAX_STEP_SECONDS => {
                    return bad("a step may last at most 24 hours")
                }
                StepEnd::Distance(d) if d > MAX_STEP_METRES => {
                    return bad("a step may be at most 1000 km")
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

    /// The program COROS takes. Each step is a catalogue exercise (confirmed on a real
    /// US account): time targets are seconds (type 2), distance targets are centimetres
    /// (type 5), a heart-rate range is bpm x 1000 with intensity type 2.
    fn exercises(&self) -> Vec<Value> {
        self.steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let (kind, origin, tname, overview, intensity) = s.kind.template();
                let (target_type, target_value) = match s.end {
                    StepEnd::Time(t) => (2, u64::from(t)),
                    StepEnd::Distance(d) => (5, u64::from(d) * 100),
                };
                let mut e = json!({
                    "access": 0,
                    "defaultOrder": 0,
                    "equipment": [1],
                    "exerciseType": kind,
                    "intensityCustom": 0,
                    "intensityType": intensity,
                    "isGroup": false,
                    "isIntensityPercent": false,
                    "name": if s.name.trim().is_empty() { tname } else { s.name.trim() },
                    "originId": origin,
                    "overview": overview,
                    "part": [0],
                    "restType": 3,
                    "restValue": 0,
                    "sets": 1,
                    "sortNo": (i as u64 + 1) * 16_777_216,
                    "sourceUrl": "",
                    "sportType": 1,
                    "status": 1,
                    "targetType": target_type,
                    "targetValue": target_value,
                    "videoInfos": [],
                });
                if let Some((lo, hi)) = s.hr_target {
                    e["intensityType"] = json!(2);
                    e["intensityMultiplier"] = json!(1000);
                    e["intensityValue"] = json!(u32::from(lo) * 1000);
                    e["intensityValueExtend"] = json!(u32::from(hi) * 1000);
                }
                e
            })
            .collect()
    }

    fn to_json(&self) -> Value {
        json!({"name": self.name.trim(), "sportType": 1, "exercises": self.exercises()})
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
    /// Running workouts only. Confirmed on a real US account: steps are catalogue exercises
    /// (warm-up, interval, cool-down, rest) with a time or distance end and an optional
    /// heart-rate range; COROS computes the totals.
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

    /// Replace a saved workout's name and steps from a draft, keeping its other saved
    /// fields. Running workouts only.
    pub async fn update_workout(&self, id: &str, draft: &WorkoutDraft) -> Result<()> {
        super::check_id(id)?;
        draft.validate()?;
        let mut program = self.program(id).await?;
        program["name"] = json!(draft.name.trim());
        program["exercises"] = json!(draft.exercises());
        let calc: Value = self
            .post_json("/training/program/calculate", &program)
            .await?;
        apply_calculation(&mut program, &calc);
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
