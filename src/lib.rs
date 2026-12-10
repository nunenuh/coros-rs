//! Unofficial Rust client for COROS Training Hub. Not affiliated with COROS.
#![warn(missing_docs)]

mod activity;
mod auth;
mod client;
mod error;
mod health;
mod http;
mod lenient;
mod profile;
mod region;
mod session;
mod sport;

pub use activity::{ActivityDetail, ActivityQuery, ActivitySummary, FileType, Lap, Page};
pub use client::{Coros, CorosBuilder};
pub use error::{Error, Result};
pub use health::{Analyse, Dashboard, DayMetrics, Hrv, RacePrediction, MAX_RANGE_DAYS};
#[doc(hidden)]
pub use http::Http;
pub use profile::Profile;
pub use region::Region;
pub use session::Session;
pub use sport::SportType;
