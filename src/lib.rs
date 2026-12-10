//! Unofficial Rust client for COROS Training Hub. Not affiliated with COROS.
#![warn(missing_docs)]

mod auth;
mod client;
mod error;
mod http;
mod region;
mod session;

pub use client::{Coros, CorosBuilder};
pub use error::{Error, Result};
#[doc(hidden)]
pub use http::Http;
pub use region::Region;
pub use session::Session;
