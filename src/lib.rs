//! Unofficial Rust client for COROS Training Hub. Not affiliated with COROS.
#![warn(missing_docs)]

mod activity;
mod auth;
mod client;
mod error;
#[cfg(feature = "experimental")]
mod experimental;
mod health;
mod http;
mod lenient;
mod messages;
mod mobile;
mod profile;
mod profile_write;
mod region;
mod session;
mod sport;
pub(crate) mod training;

pub(crate) use activity::MAX_PAGES;
pub use activity::{
    ActivityDetail, ActivityEdit, ActivityQuery, ActivityStreams, ActivitySummary, ExportFileType,
    FileType, ImportJob, ImportStatus, Lap, Page, StreamPoint, WindowStats, MAX_FIT_BYTES,
    MAX_IMPORT_JOBS, MAX_NAME_CHARS, MAX_NOTE_CHARS,
};
pub use auth::LoginMethod;
pub use client::{Coros, CorosBuilder};
pub use error::{Error, Result};
pub use health::{
    Analyse, CycleRecordEntry, CycleRecords, Dashboard, DashboardActivity, DashboardDay,
    DashboardDetail, DashboardSummary, DayMetrics, Hrv, RacePrediction, SleepNight, MAX_RANGE_DAYS,
};
#[doc(hidden)]
pub use http::{Http, MAX_API_BYTES, MAX_DOWNLOAD_BYTES};
pub use messages::{Message, MessageQuery, UnreadCount, MAX_MESSAGES};
pub use profile::{HrBoundary, PaceBoundary, PowerBoundary, Profile, Zones};
pub use profile_write::{ClimbConfig, ProfileUpdate};
pub use region::Region;
pub use session::Session;
pub use sport::SportType;
pub use training::{
    DaySum, DraftStep, Exercise, ExerciseDraft, ExerciseEdit, Plan, PlanDay, PlanDraft,
    PlanDraftDay, PlanEdit, PlanSummary, PlanSyncState, ScheduleSummary, ScheduledItem, Step,
    StepEnd, StepKind, TrainSum, WeekSum, Workout, WorkoutDraft, WorkoutEstimate, WorkoutSummary,
    MAX_EXERCISE_NAME_CHARS,
};

#[cfg(feature = "experimental")]
pub use experimental::{LoginOutcome, PendingLogin};
