//! Delete one activity. This is permanent.

use crate::{Coros, Error, Result, SportType};

impl Coros {
    /// Delete one activity by id and sport (`GET /activity/delete`). There is no bulk delete.
    ///
    /// **Shape only partly confirmed.** On a real account (US) this form answered `0000` for an
    /// id that does not exist, while every POST form failed with 1001. Deleting a real
    /// activity has never been run, so treat it as unverified and permanent.
    pub async fn delete_activity(&self, label_id: &str, sport: SportType) -> Result<()> {
        if label_id.is_empty() || !label_id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(Error::InvalidInput(
                "label_id must be a single alphanumeric id".into(),
            ));
        }
        let _: serde_json::Value = self
            .get_json(
                "/activity/delete",
                &[
                    ("labelId", label_id.to_string()),
                    ("sportType", sport.code().to_string()),
                ],
            )
            .await?;
        Ok(())
    }
}
