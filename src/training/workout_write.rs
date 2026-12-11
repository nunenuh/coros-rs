//! Create, change and delete workouts. These calls change the user's account.

use super::text;
use crate::{Coros, Error, Result, SportType};
use serde_json::{json, Value};

/// What a step is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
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
#[non_exhaustive]
pub enum StepEnd {
    /// After this many seconds.
    Time(u32),
    /// After this many metres.
    Distance(u32),
    /// After this many repetitions (strength `Interval` steps only).
    Reps(u32),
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
    /// Strength `Interval` steps: id of the catalogue exercise (`GET /training/exercise/query`,
    /// entries with `sportType` 4 and `exerciseType` 2). Ignored for other steps.
    pub exercise_id: Option<String>,
    /// Strength `Interval` steps: number of sets, 1 to 99 (default 1).
    pub sets: Option<u32>,
    /// Strength `Interval` steps: rest after each set in seconds, up to 3600 (default: the
    /// catalogue exercise's own rest).
    pub rest_secs: Option<u32>,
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
    fn template(self, sport: SportType) -> (u8, &'static str, &'static str, &'static str, u8) {
        match sport {
            SportType::RoadBike | SportType::IndoorBike => return self.bike_template(),
            SportType::Strength => return self.strength_template(),
            _ => {}
        }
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

impl StepKind {
    /// Bike catalogue entries (`sportType` 2), read from a real US account 2026-12-11.
    fn bike_template(self) -> (u8, &'static str, &'static str, &'static str, u8) {
        match self {
            StepKind::Warmup => (1, "425895843250487297", "T1120", "sid_bike_warm_up_dist", 0),
            StepKind::Interval => (2, "425895474420170753", "T4000", "sid_bike_dist_speed", 0),
            StepKind::Cooldown => (
                3,
                "425895892642611200",
                "T1122",
                "sid_bike_cool_down_dist",
                0,
            ),
            StepKind::Rest => (4, "425895820970344449", "T1123", "sid_bike_rest_time", 0),
        }
    }

    /// Strength catalogue entries (`sportType` 4) for the steps that are not a lift. A lift
    /// (`Interval`) is copied from the catalogue by its id instead.
    fn strength_template(self) -> (u8, &'static str, &'static str, &'static str, u8) {
        match self {
            StepKind::Warmup => (1, "425898928110747648", "T1120", "sid_strength_warm_up", 0),
            StepKind::Interval => (2, "", "", "", 1),
            StepKind::Cooldown => (
                3,
                "425898949585584128",
                "T1122",
                "sid_strength_cool_down",
                0,
            ),
            StepKind::Rest => (4, "426842174601216000", "T1123", "sid_strength_rest", 0),
        }
    }
}

impl WorkoutDraft {
    /// The COROS sport code of the program and of its steps.
    fn sport_code(&self) -> u8 {
        match self.sport {
            SportType::RoadBike | SportType::IndoorBike => 2,
            SportType::Strength => 4,
            _ => 1,
        }
    }

    fn validate(&self) -> Result<()> {
        let bad = |m: &str| Err(Error::InvalidInput(m.into()));
        let strength = self.sport == SportType::Strength;
        if !matches!(
            self.sport,
            SportType::Run | SportType::RoadBike | SportType::IndoorBike | SportType::Strength
        ) {
            return bad("only run, bike and strength workouts can be built from a draft");
        }
        if self.name.trim().is_empty() {
            return bad("workout name is empty");
        }
        if self.steps.is_empty() {
            return bad("a workout needs at least one step");
        }
        for s in &self.steps {
            let lift = strength && s.kind == StepKind::Interval;
            if lift != matches!(s.end, StepEnd::Reps(_)) {
                return bad("reps end a strength Interval step, and only that");
            }
            if lift {
                match s.exercise_id.as_deref() {
                    Some(id) => super::check_id(id)?,
                    None => return bad("a strength Interval step needs an exercise_id"),
                }
                if !(1..=99).contains(&s.sets.unwrap_or(1)) {
                    return bad("sets must be 1 to 99");
                }
                if s.rest_secs.is_some_and(|r| r > 3600) {
                    return bad("rest may be at most 3600 seconds");
                }
            }
            match s.end {
                StepEnd::Reps(r) if !(1..=999).contains(&r) => return bad("reps must be 1 to 999"),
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
    fn exercises(&self, catalogue: &[Value]) -> Result<Vec<Value>> {
        let sport = self.sport_code();
        self.steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if let (StepEnd::Reps(reps), Some(id)) = (s.end, s.exercise_id.as_deref()) {
                    return lift(catalogue, id, reps, s, i);
                }
                let (kind, origin, tname, overview, intensity) = s.kind.template(self.sport);
                let (target_type, target_value) = match s.end {
                    StepEnd::Time(t) => (2, u64::from(t)),
                    StepEnd::Distance(d) => (5, u64::from(d) * 100),
                    StepEnd::Reps(r) => (3, u64::from(r)),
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
                    "sportType": sport,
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
                Ok(e)
            })
            .collect()
    }

    fn to_json(&self, catalogue: &[Value]) -> Result<Value> {
        Ok(json!({
            "name": self.name.trim(),
            "sportType": self.sport_code(),
            "exercises": self.exercises(catalogue)?,
        }))
    }

    /// The exercise catalogue, fetched only when a strength lift needs it.
    async fn catalogue(&self, c: &Coros) -> Result<Vec<Value>> {
        if !self.steps.iter().any(|s| matches!(s.end, StepEnd::Reps(_))) {
            return Ok(Vec::new());
        }
        let all: Value = c.get_json("/training/exercise/query", &[]).await?;
        Ok(all.as_array().cloned().unwrap_or_default())
    }
}

/// A strength lift: the catalogue entry with sets, reps and rest filled in (as the web app does).
fn lift(catalogue: &[Value], id: &str, reps: u32, s: &DraftStep, i: usize) -> Result<Value> {
    let mut e = catalogue
        .iter()
        .find(|e| {
            text(e.get("id")).as_deref() == Some(id)
                && e["sportType"] == 4
                && e["exerciseType"] == 2
        })
        .cloned()
        .ok_or_else(|| {
            Error::InvalidInput(format!("no strength exercise {id} in the catalogue"))
        })?;
    let o = e.as_object_mut().expect("catalogue entries are objects");
    for k in ["id", "createTimestamp", "userId"] {
        o.remove(k);
    }
    o.insert("originId".into(), json!(id));
    o.insert("targetType".into(), json!(3));
    o.insert("targetValue".into(), json!(reps));
    o.insert("sets".into(), json!(s.sets.unwrap_or(1)));
    o.insert("sortNo".into(), json!((i as u64 + 1) * 16_777_216));
    if let Some(r) = s.rest_secs {
        o.insert("restType".into(), json!(1));
        o.insert("restValue".into(), json!(r));
    }
    Ok(e)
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
        let mut program = draft.to_json(&draft.catalogue(self).await?)?;
        let calc: Value = self
            .post_json("/training/program/calculate", &program)
            .await?;
        apply_calculation(&mut program, &calc);
        Ok(program)
    }

    /// Create a workout from a draft: `calculate` then `add`. Returns the new id.
    ///
    /// Run, bike and strength drafts. Confirmed on a real US account: steps are catalogue exercises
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
    /// fields.
    pub async fn update_workout(&self, id: &str, draft: &WorkoutDraft) -> Result<()> {
        super::check_id(id)?;
        draft.validate()?;
        let mut program = self.program(id).await?;
        program["name"] = json!(draft.name.trim());
        program["exercises"] = json!(draft.exercises(&draft.catalogue(self).await?)?);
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

/// The day totals the web app shows for a workout placed on a day
/// (`POST /training/program/estimate`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct WorkoutEstimate {
    /// Distance as sent. It looks like centimetres, as in workout drafts (1 051 213 for a 58 minute
    /// workout); `distance_display_unit` is the web app's display unit code.
    pub distance: Option<f64>,
    /// Display unit code of the distance.
    pub distance_display_unit: Option<i64>,
    /// Duration in seconds.
    pub duration_s: Option<f64>,
    /// Training load.
    pub training_load: Option<f64>,
    /// Sets.
    pub sets: Option<f64>,
    /// Pitch (swim), as sent.
    pub pitch: Option<f64>,
    /// The whole reply, unchanged (it also holds the day's sum).
    pub raw: Value,
}

impl Coros {
    /// Copy a saved workout under a new name with COROS's own copy call
    /// (`POST /training/program/copy`, query `id` and `region`, body the program as read).
    /// Returns the new id.
    pub async fn copy_workout(&self, id: &str, new_name: &str) -> Result<String> {
        super::check_id(id)?;
        if new_name.trim().is_empty() {
            return Err(Error::InvalidInput("name is empty".into()));
        }
        let mut program = self.program(id).await?;
        program["name"] = json!(new_name.trim());
        let q = [
            ("id", id.to_string()),
            ("region", self.region_id().to_string()),
        ];
        let reply: Value = self
            .post_json_query("/training/program/copy", &q, &program)
            .await?;
        text(Some(&reply))
            .or_else(|| text(reply.get("id")))
            .or_else(|| text(reply.get("value").and_then(|v| v.get("id"))))
            .ok_or_else(|| Error::Api {
                code: "no-id".into(),
                message: "copy returned no workout id".into(),
            })
    }

    /// What COROS estimates for a saved workout placed on `day`
    /// (`POST /training/program/estimate`, body `{entity, program}`). Nothing is saved.
    pub async fn estimate_workout(
        &self,
        id: &str,
        day: chrono::NaiveDate,
    ) -> Result<WorkoutEstimate> {
        super::check_id(id)?;
        let mut program = self.program(id).await?;
        program["idInPlan"] = json!(1);
        let entity = json!({
            "happenDay": super::schedule_write::day_int(day).to_string(),
            "idInPlan": 1,
            "sortNo": 0,
            "dayNo": 0,
            "sortNoInPlan": 0,
            "sortNoInSchedule": 0,
        });
        let raw: Value = self
            .post_json(
                "/training/program/estimate",
                &json!({"entity": entity, "program": program}),
            )
            .await?;
        let num = |k: &str| raw.get(k).and_then(crate::health::as_num);
        Ok(WorkoutEstimate {
            distance: num("distance"),
            distance_display_unit: num("distanceDisplayUnit").map(|n| n as i64),
            duration_s: num("duration"),
            training_load: num("trainingLoad"),
            sets: num("sets"),
            pitch: num("pitch"),
            raw,
        })
    }
}
