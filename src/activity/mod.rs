//! Activities: list, detail, download.

mod delete;
mod detail;
mod download;
mod list;
mod s3;
mod streams;
mod upload;

pub use detail::{ActivityDetail, Lap};
pub use download::FileType;
pub use list::{ActivityQuery, ActivitySummary, Page, MAX_PAGES};
pub use streams::{ActivityStreams, StreamPoint, WindowStats};
pub use upload::MAX_FIT_BYTES;
