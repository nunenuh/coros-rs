//! Ask COROS to e-mail a bulk export of all activities.

use crate::{Coros, Error, Result};
use serde_json::{json, Value};

/// File format of a bulk export (the web app offers these two).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportFileType {
    /// `.fit`
    Fit,
    /// `.tcx`
    Tcx,
}

impl ExportFileType {
    fn code(self) -> i64 {
        match self {
            Self::Fit => 4,
            Self::Tcx => 3,
        }
    }
}

/// COROS' "task created, a mail is on its way" code for this call.
const SENT: &str = "30013";

fn check_email(email: &str) -> Result<()> {
    let ok = email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && email.split_once('@').is_some_and(|(local, host)| {
            !local.is_empty() && !host.contains('@') && host.contains('.') && !host.ends_with('.')
        });
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidInput("email is not a valid address".into()))
    }
}

impl Coros {
    /// Start a bulk export of every activity (`POST /activity/createExportTask`).
    ///
    /// COROS builds the archive on its side and **e-mails a download link to `email`**; there
    /// is no call to fetch the result. Success is the code `30013`. Any other code comes back
    /// as [`Error::Api`] with the code unchanged.
    pub async fn create_export_task(&self, file_type: ExportFileType, email: &str) -> Result<()> {
        check_email(email)?;
        let body = json!({"fileType": file_type.code(), "email": email});
        match self
            .post_json::<Value>("/activity/createExportTask", &body)
            .await
        {
            Ok(_) => Ok(()),
            Err(Error::Api { code, .. }) if code == SENT => Ok(()),
            Err(e) => Err(e),
        }
    }
}
