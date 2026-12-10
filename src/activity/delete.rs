//! Delete one activity. This is permanent.

use crate::{Coros, Error, Result};

impl Coros {
    /// Delete one activity by id (`POST /activity/delete`). There is no bulk delete.
    pub async fn delete_activity(&self, label_id: &str) -> Result<()> {
        if label_id.is_empty() || !label_id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(Error::InvalidInput(
                "label_id must be a single alphanumeric id".into(),
            ));
        }
        let _: serde_json::Value = self
            .post_query(
                "/activity/delete",
                &[("labelId", label_id.to_string())],
                false,
            )
            .await?;
        Ok(())
    }
}
