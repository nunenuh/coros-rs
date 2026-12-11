//! Per-second data of one activity, and the windowed lap statistics.

use super::ActivityDetail;
use crate::health::as_num;
use crate::{Coros, Error, Result, SportType};
use serde_json::Value;

/// One second of an activity. Units are converted from the wire.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StreamPoint {
    /// Time in centiseconds, as sent by COROS.
    pub timestamp_cs: i64,
    /// Distance since the start, metres (the wire holds centimetres).
    pub distance_m: Option<f64>,
    /// Latitude in degrees; `None` without a fix.
    pub lat_deg: Option<f64>,
    /// Longitude in degrees; `None` without a fix.
    pub lon_deg: Option<f64>,
    /// Heart rate, bpm; `None` when zero.
    pub heart_bpm: Option<f64>,
    /// Heart-rate zone as sent (0..3 seen).
    pub heart_zone: Option<i64>,
    /// COROS `level` of the point.
    pub level: Option<i64>,
}

/// The points of one activity (or of a window of it).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ActivityStreams {
    /// Points in server order.
    pub points: Vec<StreamPoint>,
    /// The reply's `level`, when present.
    pub level: Option<i64>,
}

/// Statistics of a time window (`GET /activity/detail/filter`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct WindowStats {
    /// Elevation gain, metres.
    pub elev_gain_m: Option<f64>,
    /// Total descent, metres.
    pub total_descent_m: Option<f64>,
    /// Normalised power, watts.
    pub normalized_power_w: Option<f64>,
    /// The `lapInfo` object, unchanged (empty object when absent).
    pub raw: Value,
}

fn num(o: &Value, k: &str) -> Option<f64> {
    o.get(k).and_then(as_num)
}

fn int(o: &Value, k: &str) -> Option<i64> {
    num(o, k).map(|n| n as i64)
}

/// Parse a `frequencyList` value; entries without a timestamp are skipped.
pub(crate) fn parse_points(list: Option<&Value>) -> Vec<StreamPoint> {
    let Some(Value::Array(items)) = list else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|p| p.is_object())
        .filter_map(|p| {
            let ts = int(p, "timestamp")?;
            let lat = num(p, "gpsLat").unwrap_or(0.0);
            let lon = num(p, "gpsLon").unwrap_or(0.0);
            let fix = lat != 0.0 || lon != 0.0;
            Some(StreamPoint {
                timestamp_cs: ts,
                distance_m: num(p, "distance").map(|d| d / 100.0),
                lat_deg: fix.then(|| lat / 1e7),
                lon_deg: fix.then(|| lon / 1e7),
                heart_bpm: num(p, "heart").filter(|h| *h != 0.0),
                heart_zone: int(p, "heartLevel"),
                level: int(p, "level"),
            })
        })
        .collect()
}

impl ActivityDetail {
    /// The per-second points the detail reply already carries (`frequencyList`).
    #[must_use]
    pub fn points(&self) -> Vec<StreamPoint> {
        parse_points(self.raw.get("frequencyList"))
    }
}

fn check_label(label_id: &str) -> Result<()> {
    if label_id.is_empty() {
        return Err(Error::InvalidInput("label_id is empty".into()));
    }
    crate::training::check_id(label_id)
}

impl Coros {
    /// Per-second points of an activity (`POST /activity/detail/frequency/query`).
    ///
    /// `window` is `(start, end)` in centiseconds, the unit of `StreamPoint::timestamp_cs`.
    pub async fn activity_streams(
        &self,
        label_id: &str,
        sport: SportType,
        window: Option<(i64, i64)>,
    ) -> Result<ActivityStreams> {
        check_label(label_id)?;
        let mut q = vec![
            ("labelId", label_id.to_string()),
            ("sportType", sport.code().to_string()),
            ("screenW", "1120".to_string()),
            ("screenH", "1000".to_string()),
            ("level", String::new()),
        ];
        if let Some((from, to)) = window {
            if from >= to {
                return Err(Error::InvalidInput(
                    "window start must be before end".into(),
                ));
            }
            q.push(("startTimestamp", from.to_string()));
            q.push(("endTimestamp", to.to_string()));
        }
        let raw: Value = self
            .post_query("/activity/detail/frequency/query", &q, false)
            .await?;
        Ok(ActivityStreams {
            points: parse_points(raw.get("frequencyList")),
            level: int(&raw, "level"),
        })
    }

    /// Statistics of a window of an activity (`GET /activity/detail/filter`).
    ///
    /// `from_s` and `to_s` are in seconds.
    pub async fn activity_window(
        &self,
        label_id: &str,
        sport: SportType,
        from_s: i64,
        to_s: i64,
    ) -> Result<WindowStats> {
        check_label(label_id)?;
        if from_s >= to_s {
            return Err(Error::InvalidInput(
                "window start must be before end".into(),
            ));
        }
        let q = [
            ("labelId", label_id.to_string()),
            ("sportType", sport.code().to_string()),
            ("startTimestamp", from_s.to_string()),
            ("endTimestamp", to_s.to_string()),
        ];
        let raw: Value = self.get_json("/activity/detail/filter", &q).await?;
        let info = raw
            .get("lapInfo")
            .cloned()
            .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
        Ok(WindowStats {
            elev_gain_m: num(&info, "elevGain"),
            total_descent_m: num(&info, "totalDescent"),
            normalized_power_w: num(&info, "np"),
            raw: info,
        })
    }
}
