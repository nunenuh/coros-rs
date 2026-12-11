//! Activity list with paging.

use crate::{Coros, Error, Result, SportType};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Map, Value};

/// Hard cap on pages per call, to stop a misbehaving server from looping us.
pub const MAX_PAGES: u32 = 1000;

/// Filters for the activity list.
#[derive(Debug, Clone)]
pub struct ActivityQuery {
    /// First day (inclusive), athlete-local.
    pub from: Option<NaiveDate>,
    /// Last day (inclusive), athlete-local.
    pub to: Option<NaiveDate>,
    /// Only these sports (empty = all).
    pub sports: Vec<SportType>,
    /// Items per page, 1..=200.
    pub page_size: u16,
}

impl Default for ActivityQuery {
    fn default() -> Self {
        Self {
            from: None,
            to: None,
            sports: Vec::new(),
            page_size: 100,
        }
    }
}

/// One page of results.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Page<T> {
    /// Items on this page.
    pub items: Vec<T>,
    /// Total items the server reports (may be absent).
    pub count: Option<u64>,
    /// Total pages the server reports (may be absent).
    pub total_pages: Option<u32>,
}

/// An activity in the list. Calories are in cal (not kcal).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct ActivitySummary {
    /// Activity id, kept as text (ids are large).
    #[serde(rename = "labelId", deserialize_with = "crate::lenient::id_string")]
    pub label_id: String,
    /// Title.
    #[serde(default, deserialize_with = "crate::lenient::string")]
    pub name: Option<String>,
    /// Sport.
    #[serde(
        rename = "sportType",
        default = "no_sport",
        deserialize_with = "sport_lenient"
    )]
    pub sport: SportType,
    /// Local day as YYYYMMDD.
    #[serde(default, deserialize_with = "crate::lenient::int")]
    pub date: Option<i64>,
    /// Start, unix seconds.
    #[serde(
        rename = "startTime",
        default,
        deserialize_with = "crate::lenient::int"
    )]
    pub start_time_s: Option<i64>,
    /// End, unix seconds.
    #[serde(rename = "endTime", default, deserialize_with = "crate::lenient::int")]
    pub end_time_s: Option<i64>,
    /// Duration in seconds.
    #[serde(
        rename = "totalTime",
        default,
        deserialize_with = "crate::lenient::num"
    )]
    pub duration_s: Option<f64>,
    /// Distance in metres.
    #[serde(default, rename = "distance", deserialize_with = "crate::lenient::num")]
    pub distance_m: Option<f64>,
    /// Average heart rate, bpm.
    #[serde(rename = "avgHr", default, deserialize_with = "crate::lenient::num")]
    pub avg_hr_bpm: Option<f64>,
    /// Energy in cal (1000 cal = 1 kcal).
    #[serde(rename = "calorie", default, deserialize_with = "crate::lenient::num")]
    pub calories_cal: Option<f64>,
    /// COROS training load.
    #[serde(
        rename = "trainingLoad",
        default,
        deserialize_with = "crate::lenient::num"
    )]
    pub training_load: Option<f64>,
    /// Ascent in metres.
    #[serde(rename = "ascent", default, deserialize_with = "crate::lenient::num")]
    pub ascent_m: Option<f64>,
    /// Descent in metres.
    #[serde(rename = "descent", default, deserialize_with = "crate::lenient::num")]
    pub descent_m: Option<f64>,
    /// Every other key, unchanged.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn no_sport() -> SportType {
    SportType::Other(0)
}

fn sport_lenient<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<SportType, D::Error> {
    Ok(crate::lenient::int(d)?
        .map(|c| SportType::from_code(c as u32))
        .unwrap_or_else(no_sport))
}

impl ActivitySummary {
    /// Energy in kcal.
    pub fn calories_kcal(&self) -> Option<f64> {
        self.calories_cal.map(|c| c / 1000.0)
    }
}

/// `YYYYMMDD` as an integer.
pub(crate) fn day_int(d: NaiveDate) -> u32 {
    use chrono::Datelike;
    d.year() as u32 * 10000 + d.month() * 100 + d.day()
}

#[derive(Deserialize)]
struct ListData {
    #[serde(rename = "dataList", default)]
    data_list: Vec<ActivitySummary>,
    #[serde(default, deserialize_with = "crate::lenient::int")]
    count: Option<i64>,
    #[serde(
        rename = "totalPage",
        default,
        deserialize_with = "crate::lenient::int"
    )]
    total_page: Option<i64>,
}

impl ActivityQuery {
    fn validate(&self) -> Result<()> {
        if self.page_size == 0 || self.page_size > 200 {
            return Err(Error::InvalidInput("page_size must be 1..=200".into()));
        }
        if let (Some(f), Some(t)) = (self.from, self.to) {
            if f > t {
                return Err(Error::InvalidInput("`from` is after `to`".into()));
            }
        }
        Ok(())
    }

    fn params(&self, page: u32) -> Vec<(&'static str, String)> {
        let mut p = vec![
            ("pageNumber", page.to_string()),
            ("size", self.page_size.to_string()),
        ];
        if !self.sports.is_empty() {
            let codes: Vec<String> = self.sports.iter().map(|s| s.code().to_string()).collect();
            p.push(("modeList", codes.join(",")));
        }
        if let Some(f) = self.from {
            p.push(("startDay", day_int(f).to_string()));
        }
        if let Some(t) = self.to {
            p.push(("endDay", day_int(t).to_string()));
        }
        p
    }
}

impl Coros {
    /// All activities matching the query, following pages until a stop rule holds.
    ///
    /// Stops when a page is short or empty, or the reported last page is reached.
    /// Returns [`Error::PageLimit`] after the page cap (`MAX_PAGES`).
    pub async fn activities(&self, q: &ActivityQuery) -> Result<Vec<ActivitySummary>> {
        q.validate()?;
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let p = self.activities_page(q, page).await?;
            let n = p.items.len();
            all.extend(p.items);
            let last = p.total_pages.is_some_and(|t| t > 0 && page >= t);
            if n == 0 || n < q.page_size as usize || last {
                return Ok(all);
            }
        }
        Err(Error::PageLimit)
    }

    /// One page (1-based).
    pub async fn activities_page(
        &self,
        q: &ActivityQuery,
        page: u32,
    ) -> Result<Page<ActivitySummary>> {
        q.validate()?;
        let d: ListData = self.get_json("/activity/query", &q.params(page)).await?;
        Ok(Page {
            items: d.data_list,
            count: d.count.and_then(|c| u64::try_from(c).ok()),
            total_pages: d.total_page.and_then(|c| u32::try_from(c).ok()),
        })
    }
}
