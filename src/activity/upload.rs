//! Upload a FIT file. This call changes the user's account.

use crate::{Coros, Error, Result};
use serde_json::Value;
use std::path::Path;

/// Largest file accepted, in bytes.
pub const MAX_FIT_BYTES: usize = 25 * 1024 * 1024;

/// A FIT file starts with a header (12 or 14 bytes) that has ".FIT" at bytes 8..12.
fn is_fit(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && (bytes[0] == 12 || bytes[0] == 14) && &bytes[8..12] == b".FIT"
}

impl Coros {
    /// Upload FIT bytes (`POST /activity/fit/import`). Returns the server's reply data.
    ///
    /// The bytes must start with a FIT header and be at most [`MAX_FIT_BYTES`].
    pub async fn upload_fit(&self, file_name: &str, bytes: Vec<u8>) -> Result<Value> {
        if !is_fit(&bytes) {
            return Err(Error::InvalidInput(
                "not a FIT file (missing .FIT header)".into(),
            ));
        }
        if bytes.len() > MAX_FIT_BYTES {
            return Err(Error::InvalidInput(format!(
                "file is larger than {MAX_FIT_BYTES} bytes"
            )));
        }
        self.post_file("/activity/fit/import", file_name, &bytes)
            .await
    }

    /// Upload a FIT file from disk.
    pub async fn upload_fit_file(&self, path: impl AsRef<Path>) -> Result<Value> {
        let path = path.as_ref();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::InvalidInput("path has no usable file name".into()))?;
        if std::fs::metadata(path)?.len() > MAX_FIT_BYTES as u64 {
            return Err(Error::InvalidInput(format!(
                "file is larger than {MAX_FIT_BYTES} bytes"
            )));
        }
        let bytes = std::fs::read(path)?;
        self.upload_fit(name, bytes).await
    }
}
