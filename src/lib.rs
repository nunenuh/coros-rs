//! Unofficial Rust client for COROS Training Hub. Not affiliated with COROS.
#![warn(missing_docs)]

mod error;
mod http;
mod region;

pub use error::{Error, Result};
#[doc(hidden)]
pub use http::Http;
pub use region::Region;
