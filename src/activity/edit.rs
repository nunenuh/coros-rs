//! Edit an activity: its name, how it felt and a training note.

use crate::{Coros, Error, Result};
use serde_json::{json, Value};

/// Longest name accepted before a request is made.
pub const MAX_NAME_CHARS: usize = 200;
/// Longest note accepted before a request is made.
pub const MAX_NOTE_CHARS: usize = 10_000;

/// What to change on an activity. Leave a field unset to keep it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActivityEdit {
    name: Option<String>,
    feel: Option<i64>,
    note: Option<String>,
}

impl ActivityEdit {
    /// An edit that changes nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the title.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.name = Some(name.to_string());
        self
    }

    /// Set how the session felt (`feelType`, as the web app's feeling icons send it).
    #[must_use]
    pub fn feel(mut self, feel: i64) -> Self {
        self.feel = Some(feel);
        self
    }

    /// Set the training note.
    #[must_use]
    pub fn note(mut self, note: &str) -> Self {
        self.note = Some(note.to_string());
        self
    }
}

fn check_label(label_id: &str) -> Result<()> {
    if label_id.is_empty() {
        return Err(Error::InvalidInput("label_id is empty".into()));
    }
    crate::training::check_id(label_id)
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(Error::InvalidInput(format!(
            "name must be 1 to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(())
}

impl Coros {
    /// Rename one activity (`POST /activity/update`, body `{type: 1, labelId, name}`).
    pub async fn rename_activity(&self, label_id: &str, name: &str) -> Result<()> {
        check_label(label_id)?;
        check_name(name)?;
        let body = json!({"type": 1, "labelId": label_id, "name": name});
        let _: Value = self.post_json("/activity/update", &body).await?;
        Ok(())
    }

    /// Change an activity's name, feeling or note.
    ///
    /// The web app sends the name on its own and the feeling and note together, so a name and
    /// a note go out as two requests.
    pub async fn update_activity(&self, label_id: &str, edit: &ActivityEdit) -> Result<()> {
        check_label(label_id)?;
        if edit.name.is_none() && edit.feel.is_none() && edit.note.is_none() {
            return Err(Error::InvalidInput("nothing to change".into()));
        }
        if let Some(n) = &edit.name {
            check_name(n)?;
        }
        if let Some(n) = &edit.note {
            if n.chars().count() > MAX_NOTE_CHARS {
                return Err(Error::InvalidInput(format!(
                    "note must be at most {MAX_NOTE_CHARS} characters"
                )));
            }
        }
        if let Some(n) = &edit.name {
            self.rename_activity(label_id, n).await?;
        }
        if edit.feel.is_some() || edit.note.is_some() {
            let mut body = json!({"labelId": label_id});
            if let Some(f) = edit.feel {
                body["feelType"] = json!(f);
            }
            if let Some(n) = &edit.note {
                body["sportNote"] = json!(n);
            }
            let _: Value = self.post_json("/activity/update", &body).await?;
        }
        Ok(())
    }
}
