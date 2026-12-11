//! COROS notifications: unread counts, the list, mark as read, delete.

use crate::{Coros, Error, Result};
use serde_json::{json, Value};

/// Most messages one list call asks for (the web app asks for 20).
pub const MAX_MESSAGES: usize = 100;

/// Unread notification counts (`GET /genericmessage/countAll`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct UnreadCount {
    /// All unread messages (`count`).
    pub total: i64,
    /// Unread messages that are not team messages (`messageCount`).
    pub messages: i64,
    /// Unread survey messages (`npsMessageCount`).
    pub nps: i64,
    /// Unread team messages (`teamMessageCount`).
    pub team: i64,
}

/// Which messages to list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageQuery {
    /// Offset of the first message (`startNo`).
    pub start: usize,
    /// How many to return, 1 to [`MAX_MESSAGES`].
    pub size: usize,
    /// `Some(false)` only unread, `Some(true)` only read, `None` both.
    pub read: Option<bool>,
    /// Message type codes to keep. The web app uses `[1,2,5]` for comments and `[3,4]` for team
    /// news; empty means all five (`1..=5`).
    pub types: Vec<i64>,
}

impl Default for MessageQuery {
    fn default() -> Self {
        Self {
            start: 0,
            size: 20,
            read: None,
            types: Vec::new(),
        }
    }
}

/// One notification. Its field names come from the web app's bundle; the account used to check
/// this crate had no messages, so the fields below are unconfirmed against real data.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Message {
    /// Group id, kept as text. This is what [`Coros::mark_read`] and [`Coros::delete_messages`] take.
    pub group_id: String,
    /// Type code (1, 2 and 5 are comments, 3 and 4 team news).
    pub kind: Option<i64>,
    /// Whether it was read.
    pub read: bool,
    /// Text, when COROS sends one.
    pub text: Option<String>,
    /// The whole message, unchanged.
    pub raw: Value,
}

fn text_id(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn parse(v: &Value) -> Option<Message> {
    let o = v.as_object()?;
    Some(Message {
        group_id: text_id(o.get("groupId")?)?,
        kind: o.get("type").and_then(Value::as_i64),
        read: o.get("readStatus").and_then(Value::as_i64) == Some(1),
        text: o
            .get("contentText")
            .and_then(Value::as_str)
            .map(str::to_string),
        raw: v.clone(),
    })
}

fn check_groups(ids: &[String]) -> Result<()> {
    if ids.is_empty() {
        return Err(Error::InvalidInput("no message ids given".into()));
    }
    ids.iter().try_for_each(|i| crate::training::check_id(i))
}

impl Coros {
    /// Unread counts (`GET /genericmessage/countAll`).
    pub async fn unread_count(&self) -> Result<UnreadCount> {
        let raw: Value = self.get_json("/genericmessage/countAll", &[]).await?;
        let n = |k: &str| raw.get(k).and_then(Value::as_i64).unwrap_or(0);
        Ok(UnreadCount {
            total: n("count"),
            messages: n("messageCount"),
            nps: n("npsMessageCount"),
            team: n("teamMessageCount"),
        })
    }

    /// List notifications (`POST /genericmessage/querybygroup`, body
    /// `{readStatus, startNo, size, typeList}`). Items without a group id are skipped.
    pub async fn messages(&self, q: &MessageQuery) -> Result<Vec<Message>> {
        if q.size == 0 || q.size > MAX_MESSAGES {
            return Err(Error::InvalidInput(format!(
                "size must be 1 to {MAX_MESSAGES}"
            )));
        }
        let types = if q.types.is_empty() {
            vec![1, 2, 3, 4, 5]
        } else {
            q.types.clone()
        };
        let read = match q.read {
            None => json!(""),
            Some(r) => json!(i32::from(r)),
        };
        let raw: Value = self
            .post_json(
                "/genericmessage/querybygroup",
                &json!({"readStatus": read, "startNo": q.start, "size": q.size, "typeList": types}),
            )
            .await?;
        Ok(match &raw {
            Value::Array(a) => a.iter().filter_map(parse).collect(),
            _ => Vec::new(),
        })
    }

    /// Mark messages read by group id (`POST /genericmessage/setread`, body `{groupIds}`).
    pub async fn mark_read(&self, group_ids: &[String]) -> Result<()> {
        check_groups(group_ids)?;
        let _: Value = self
            .post_json("/genericmessage/setread", &json!({"groupIds": group_ids}))
            .await?;
        Ok(())
    }

    /// Mark every message read (`setread` with `{forAll: 1}`).
    pub async fn mark_all_read(&self) -> Result<()> {
        let _: Value = self
            .post_json("/genericmessage/setread", &json!({"forAll": 1}))
            .await?;
        Ok(())
    }

    /// Delete messages by group id (`POST /genericmessage/delete`, body `{forAll:0, groupIds}`).
    pub async fn delete_messages(&self, group_ids: &[String]) -> Result<()> {
        check_groups(group_ids)?;
        let _: Value = self
            .post_json(
                "/genericmessage/delete",
                &json!({"forAll": 0, "groupIds": group_ids}),
            )
            .await?;
        Ok(())
    }

    /// Delete every message (`delete` with `{forAll: 1}`). Cannot be undone.
    pub async fn delete_all_messages(&self) -> Result<()> {
        let _: Value = self
            .post_json("/genericmessage/delete", &json!({"forAll": 1}))
            .await?;
        Ok(())
    }
}
