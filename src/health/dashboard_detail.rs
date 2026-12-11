//! The dashboard's detail view and the cycle personal records.

use super::as_num;
use crate::{Coros, Result, SportType};
use serde_json::Value;

fn num(o: &Value, k: &str) -> Option<f64> {
    o.get(k).and_then(as_num)
}

fn int(o: &Value, k: &str) -> Option<i64> {
    num(o, k).map(|n| n as i64)
}

fn objects(v: Option<&Value>) -> impl Iterator<Item = &Value> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|e| e.is_object())
}

fn text_id(o: &Value, k: &str) -> Option<String> {
    match o.get(k)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// One day of the dashboard detail. Values are as COROS sends them; their units are not
/// documented, so only the ones checked against an activity are given a unit in the name.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct DashboardDay {
    /// Day as `YYYYMMDD`.
    pub day: Option<i64>,
    /// Acute training index (`ati`).
    pub ati: Option<f64>,
    /// Chronic training index (`cti`).
    pub cti: Option<f64>,
    /// Training imbalance value (`tib`).
    pub tib: Option<f64>,
    /// `tiredRate`.
    pub tired_rate: Option<f64>,
    /// Training load of the day.
    pub training_load: Option<f64>,
    /// 7-day load (`t7d`).
    pub t7d: Option<f64>,
    /// 28-day load (`t28d`).
    pub t28d: Option<f64>,
    /// VO2max.
    pub vo2max: Option<f64>,
    /// Stamina level.
    pub stamina_level: Option<f64>,
    /// Distance of the day, as sent.
    pub distance_m: Option<f64>,
    /// Duration of the day, as sent.
    pub duration_s: Option<f64>,
    /// The whole entry, unchanged.
    pub raw: Value,
}

/// The summary block of the dashboard detail.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct DashboardSummary {
    /// Acute training index.
    pub ati: Option<f64>,
    /// Chronic training index.
    pub cti: Option<f64>,
    /// `tiredRate`.
    pub tired_rate: Option<f64>,
    /// `tiredRateNew`.
    pub tired_rate_new: Option<f64>,
    /// Acute to chronic load ratio.
    pub training_load_ratio: Option<f64>,
    /// State code of that ratio.
    pub training_load_ratio_state: Option<i64>,
    /// Recommended training load, in days.
    pub recommended_load_days: Option<f64>,
    /// The whole block, unchanged.
    pub raw: Value,
}

/// One recent activity listed by the dashboard detail.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct DashboardActivity {
    /// Activity id.
    pub label_id: String,
    /// Sport.
    pub sport: SportType,
    /// Distance in metres.
    pub distance_m: Option<f64>,
    /// Duration in seconds.
    pub duration_s: Option<f64>,
    /// Average heart rate, bpm.
    pub avg_hr_bpm: Option<f64>,
    /// Training load.
    pub training_load: Option<f64>,
    /// Elevation gain, metres, as sent.
    pub total_elevation_m: Option<f64>,
    /// The whole entry, unchanged.
    pub raw: Value,
}

/// The dashboard detail (`GET /dashboard/detail/query`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct DashboardDetail {
    /// One entry per day (7 on a real account), oldest first as sent.
    pub days: Vec<DashboardDay>,
    /// The summary block.
    pub summary: Option<DashboardSummary>,
    /// Recent activities (`sportDataList`).
    pub activities: Vec<DashboardActivity>,
    /// The whole reply, unchanged (weekly records, targets and more).
    pub raw: Value,
}

/// One personal record inside a cycle.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CycleRecordEntry {
    /// COROS's record code (`type`). `101` equals the activity's distance in metres on a real
    /// account; the other codes are not mapped.
    pub kind: i64,
    /// The record's value as sent.
    pub value: Option<f64>,
    /// Sport, when the entry names one.
    pub sport: Option<SportType>,
    /// Activity that set it, when given.
    pub label_id: Option<String>,
    /// Day it was set as `YYYYMMDD`, when given.
    pub day: Option<i64>,
    /// The whole entry, unchanged.
    pub raw: Value,
}

/// The records of one cycle.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CycleRecords {
    /// COROS's cycle code (`type`, 1 to 4 on a real account; not mapped).
    pub cycle: i64,
    /// Records in server order.
    pub records: Vec<CycleRecordEntry>,
}

impl Coros {
    /// Read the dashboard detail (`GET /dashboard/detail/query`).
    pub async fn dashboard_detail(&self) -> Result<DashboardDetail> {
        let raw: Value = self.get_json("/dashboard/detail/query", &[]).await?;
        let days = objects(raw.get("detailList"))
            .map(|d| DashboardDay {
                day: int(d, "happenDay"),
                ati: num(d, "ati"),
                cti: num(d, "cti"),
                tib: num(d, "tib"),
                tired_rate: num(d, "tiredRate"),
                training_load: num(d, "trainingLoad"),
                t7d: num(d, "t7d"),
                t28d: num(d, "t28d"),
                vo2max: num(d, "vo2max"),
                stamina_level: num(d, "staminaLevel"),
                distance_m: num(d, "distance"),
                duration_s: num(d, "duration"),
                raw: d.clone(),
            })
            .collect();
        let summary = raw
            .get("summaryInfo")
            .filter(|s| s.is_object())
            .map(|s| DashboardSummary {
                ati: num(s, "ati"),
                cti: num(s, "cti"),
                tired_rate: num(s, "tiredRate"),
                tired_rate_new: num(s, "tiredRateNew"),
                training_load_ratio: num(s, "trainingLoadRatio"),
                training_load_ratio_state: int(s, "trainingLoadRatioState"),
                recommended_load_days: num(s, "recomendTlInDays"),
                raw: s.clone(),
            });
        let activities = objects(raw.get("sportDataList"))
            .filter_map(|a| {
                Some(DashboardActivity {
                    label_id: text_id(a, "labelId")?,
                    sport: SportType::from_code(int(a, "sportType").unwrap_or(0) as u32),
                    distance_m: num(a, "distance"),
                    duration_s: num(a, "duration"),
                    avg_hr_bpm: num(a, "avgHeartRate"),
                    training_load: num(a, "trainingLoad"),
                    total_elevation_m: num(a, "totalElevation"),
                    raw: a.clone(),
                })
            })
            .collect();
        Ok(DashboardDetail {
            days,
            summary,
            activities,
            raw,
        })
    }

    /// Read the personal records of each cycle (`GET /dashboard/queryCycleRecord`).
    pub async fn cycle_records(&self) -> Result<Vec<CycleRecords>> {
        let raw: Value = self.get_json("/dashboard/queryCycleRecord", &[]).await?;
        Ok(objects(raw.get("allRecordList"))
            .map(|c| CycleRecords {
                cycle: int(c, "type").unwrap_or(0),
                records: objects(c.get("recordList"))
                    .filter_map(|r| {
                        Some(CycleRecordEntry {
                            kind: int(r, "type")?,
                            value: num(r, "record"),
                            sport: int(r, "sportType").map(|n| SportType::from_code(n as u32)),
                            label_id: text_id(r, "labelId"),
                            day: int(r, "happenDay"),
                            raw: r.clone(),
                        })
                    })
                    .collect(),
            })
            .collect())
    }
}
