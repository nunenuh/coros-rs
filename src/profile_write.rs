//! Change profile settings: zones and thresholds, personal details, climbing grades.
//! These calls change the user's account.

use crate::{Coros, Error, Result};
use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};

/// A set of profile changes. Only the fields you set are sent. Zones are sent as ratios
/// `(index, percent)`, the way the web app sends them; COROS works out the values.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileUpdate {
    fields: Vec<(&'static str, String)>,
    problems: Vec<&'static str>,
}

/// One climbing-grade preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClimbConfig {
    /// COROS sport code (6 and 7 on the web app).
    pub sport_type: u32,
    /// Grading system code.
    pub grading_system: u32,
    /// Index into that system's grades.
    pub grade_index: u32,
}

/// A plain number as the web app sends it: `200`, not `200.0`.
fn num_text(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn num_value(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

impl ProfileUpdate {
    /// An empty update. Sending it is an error.
    pub fn new() -> Self {
        Self::default()
    }

    fn put(mut self, key: &'static str, value: String) -> Self {
        self.fields.retain(|(k, _)| *k != key);
        self.fields.push((key, value));
        self
    }

    fn bad(mut self, why: &'static str) -> Self {
        self.problems.push(why);
        self
    }

    fn in_range(
        self,
        v: f64,
        lo: f64,
        hi: f64,
        why: &'static str,
    ) -> std::result::Result<Self, Self> {
        if v.is_finite() && v >= lo && v <= hi {
            Ok(self)
        } else {
            Err(self.bad(why))
        }
    }

    fn zone_list(self, key: &'static str, ratios: &[(u32, f64)]) -> Self {
        if ratios.is_empty() || ratios.iter().any(|(_, r)| !r.is_finite() || *r <= 0.0) {
            return self.bad("zone ratios must be a non-empty list of positive numbers");
        }
        let list: Vec<Value> = ratios
            .iter()
            .map(|(i, r)| json!({"index": i, "ratio": num_value(*r)}))
            .collect();
        self.put(key, Value::Array(list).to_string())
    }

    /// Cycling threshold power (30..=2000 W) with its power-zone ratios.
    pub fn ftp(self, watts: f64, power_zones: &[(u32, f64)]) -> Self {
        match self.in_range(watts, 30.0, 2000.0, "FTP must be 30..=2000 W") {
            Ok(s) => s
                .put("ftp", num_text(watts))
                .zone_list("cyclePowerZone", power_zones),
            Err(s) => s,
        }
    }

    /// Use lactate-threshold heart rate (30..=250 bpm) as the zone basis, with its zone ratios.
    pub fn lthr(self, bpm: f64, zones: &[(u32, f64)]) -> Self {
        match self.in_range(bpm, 30.0, 250.0, "LTHR must be 30..=250 bpm") {
            Ok(s) => s
                .put("hrZoneType", "3".into())
                .put("lthr", num_text(bpm))
                .put("hasHrCalibrated", "1".into())
                .zone_list("lthrZone", zones),
            Err(s) => s,
        }
    }

    /// Use maximum heart rate (30..=250 bpm) as the zone basis, with its zone ratios.
    pub fn max_hr(self, bpm: f64, zones: &[(u32, f64)]) -> Self {
        match self.in_range(bpm, 30.0, 250.0, "max HR must be 30..=250 bpm") {
            Ok(s) => s
                .put("hrZoneType", "1".into())
                .put("maxHr", num_text(bpm))
                .put("hasHrCalibrated", "1".into())
                .zone_list("maxHrZone", zones),
            Err(s) => s,
        }
    }

    /// Use heart-rate reserve (max HR and resting HR, each 30..=250 bpm) as the zone basis.
    pub fn resting_hr(self, max_bpm: f64, resting_bpm: f64, zones: &[(u32, f64)]) -> Self {
        let s = match self.in_range(max_bpm, 30.0, 250.0, "max HR must be 30..=250 bpm") {
            Ok(s) => s,
            Err(s) => return s,
        };
        match s.in_range(resting_bpm, 30.0, 250.0, "resting HR must be 30..=250 bpm") {
            Ok(s) => s
                .put("hrZoneType", "2".into())
                .put("maxHr", num_text(max_bpm))
                .put("rhr", num_text(resting_bpm))
                .zone_list("rhrZone", zones),
            Err(s) => s,
        }
    }

    /// Threshold pace (60..=3600 s/km) with its pace-zone ratios.
    pub fn threshold_pace(self, sec_per_km: f64, pace_zones: &[(u32, f64)]) -> Self {
        match self.in_range(
            sec_per_km,
            60.0,
            3600.0,
            "threshold pace must be 60..=3600 s/km",
        ) {
            Ok(s) => s
                .put("ltsp", num_text(sec_per_km))
                .zone_list("ltspZone", pace_zones),
            Err(s) => s,
        }
    }

    /// Display name.
    pub fn nickname(self, name: &str) -> Self {
        match name.trim() {
            "" => self.bad("nickname is empty"),
            n => self.put("nickname", n.to_string()),
        }
    }

    /// Birthday (not in the future, not before 1900).
    pub fn birthday(self, date: NaiveDate) -> Self {
        if date > chrono::Utc::now().date_naive() || date.year() < 1900 {
            return self.bad("birthday must be between 1900 and today");
        }
        self.put("birthday", date.format("%Y%m%d").to_string())
    }

    /// Two-letter country code.
    pub fn country_code(self, code: &str) -> Self {
        let c = code.trim();
        if c.len() == 2 && c.bytes().all(|b| b.is_ascii_alphabetic()) {
            self.put("countryCode", c.to_ascii_uppercase())
        } else {
            self.bad("country code must be two letters")
        }
    }

    /// Height in cm (50..=260).
    pub fn height_cm(self, cm: f64) -> Self {
        match self.in_range(cm, 50.0, 260.0, "height must be 50..=260 cm") {
            Ok(s) => s.put("stature", num_text(cm)),
            Err(s) => s,
        }
    }

    /// Weight in kg (20..=400).
    pub fn weight_kg(self, kg: f64) -> Self {
        match self.in_range(kg, 20.0, 400.0, "weight must be 20..=400 kg") {
            Ok(s) => s.put("weight", num_text(kg)),
            Err(s) => s,
        }
    }

    /// Metric (`true`) or imperial (`false`) units, as the web app sets them.
    pub fn metric(self, metric: bool) -> Self {
        self.put("unit", if metric { "0" } else { "1" }.into())
    }

    fn check(&self) -> Result<()> {
        if let Some(why) = self.problems.first() {
            return Err(Error::InvalidInput((*why).into()));
        }
        if self.fields.is_empty() {
            return Err(Error::InvalidInput("the update has no fields".into()));
        }
        Ok(())
    }
}

impl Coros {
    /// Send profile changes (`POST /account/update`, a multipart form like the web app's).
    /// Only the fields set on `update` are sent. This changes the account.
    pub async fn update_profile(&self, update: &ProfileUpdate) -> Result<()> {
        update.check()?;
        let fields: Vec<(String, String)> = update
            .fields
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.clone()))
            .collect();
        let _: Value = self.post_form_fields("/account/update", fields).await?;
        Ok(())
    }

    /// Set climbing-grade preferences (`POST /account/setclimbconfig`). This changes the account.
    pub async fn set_climb_config(&self, config: &[ClimbConfig]) -> Result<()> {
        if config.is_empty() {
            return Err(Error::InvalidInput("climb config is empty".into()));
        }
        let list: Vec<Value> = config
            .iter()
            .map(|c| {
                json!({"sportType": c.sport_type, "gradingSystem": c.grading_system,
                       "gradeIndex": c.grade_index, "gradeSystemVersion": 1})
            })
            .collect();
        let _: Value = self
            .post_json("/account/setclimbconfig", &json!({"climbConfig": list}))
            .await?;
        Ok(())
    }
}
