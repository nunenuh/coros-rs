//! The queue of FIT imports: list jobs and remove one.

use crate::{Coros, Error, Result};
use serde_json::{json, Value};

/// Most jobs one list call asks for (the web app asks for 10).
pub const MAX_IMPORT_JOBS: usize = 100;

/// State of an import job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImportStatus {
    /// Finished and imported (`2`).
    Done,
    /// Failed (`-1`).
    Failed,
    /// Any other code, unchanged.
    Other(i64),
}

impl ImportStatus {
    fn from_code(code: i64) -> Self {
        match code {
            2 => Self::Done,
            -1 => Self::Failed,
            c => Self::Other(c),
        }
    }
}

/// One import job.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ImportJob {
    /// Job id, kept as text (18 digits do not fit a JSON number exactly).
    pub id: String,
    /// State.
    pub status: ImportStatus,
    /// File name given at upload.
    pub filename: Option<String>,
    /// MD5 of the upload.
    pub md5: Option<String>,
    /// Size in bytes.
    pub size: Option<i64>,
    /// Bytes processed.
    pub finish_size: Option<i64>,
    /// Creation time as sent.
    pub create_time: Option<i64>,
    /// The whole job, unchanged.
    pub raw: Value,
}

fn parse(v: &Value) -> Option<ImportJob> {
    let o = v.as_object()?;
    let id = match o.get("idString").or_else(|| o.get("id"))? {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let int = |k: &str| o.get(k).and_then(crate::health::as_num).map(|n| n as i64);
    Some(ImportJob {
        id,
        status: ImportStatus::from_code(int("status").unwrap_or(0)),
        filename: o
            .get("originalFilename")
            .and_then(Value::as_str)
            .map(str::to_string),
        md5: o.get("md5").and_then(Value::as_str).map(str::to_string),
        size: int("size"),
        finish_size: int("finishSize"),
        create_time: int("createTime"),
        raw: v.clone(),
    })
}

impl Coros {
    /// The latest import jobs, newest first as COROS sends them
    /// (`POST /activity/fit/getImportSportList`, body `{size}`).
    pub async fn import_jobs(&self, size: usize) -> Result<Vec<ImportJob>> {
        if size == 0 || size > MAX_IMPORT_JOBS {
            return Err(Error::InvalidInput(format!(
                "size must be 1 to {MAX_IMPORT_JOBS}"
            )));
        }
        let raw: Value = self
            .post_json("/activity/fit/getImportSportList", &json!({"size": size}))
            .await?;
        Ok(match &raw {
            Value::Array(a) => a.iter().filter_map(parse).collect(),
            _ => Vec::new(),
        })
    }

    /// Remove one import job from the queue (`POST /activity/fit/deleteSportImport`, body
    /// `{importId}`). The imported activity itself is not touched.
    pub async fn delete_import(&self, import_id: &str) -> Result<()> {
        crate::training::check_id(import_id)?;
        let _: Value = self
            .post_json(
                "/activity/fit/deleteSportImport",
                &json!({"importId": import_id}),
            )
            .await?;
        Ok(())
    }
}
