//! Activities: list, detail, download.

mod delete;
mod detail;
mod download;
mod edit;
mod export;
mod import;
mod list;
mod s3;
mod streams;
mod upload;

pub use detail::{ActivityDetail, Lap};
pub use download::FileType;
pub use edit::{ActivityEdit, MAX_NAME_CHARS, MAX_NOTE_CHARS};
pub use export::ExportFileType;
pub use import::{ImportJob, ImportStatus, MAX_IMPORT_JOBS};
pub use list::{ActivityQuery, ActivitySummary, Page, MAX_PAGES};
pub use streams::{ActivityStreams, StreamPoint, WindowStats};
pub use upload::MAX_FIT_BYTES;
