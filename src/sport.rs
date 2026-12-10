//! COROS sport codes.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A COROS sport. Unknown codes are kept as [`SportType::Other`].
///
/// Codes come from other clients' observations and are unconfirmed on a real account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SportType {
    /// Outdoor run.
    Run,
    /// Treadmill run.
    IndoorRun,
    /// Trail run.
    TrailRun,
    /// Track run.
    Track,
    /// Hike.
    Hike,
    /// Road bike.
    RoadBike,
    /// Indoor bike.
    IndoorBike,
    /// Pool swim.
    PoolSwim,
    /// Open-water swim.
    OpenWaterSwim,
    /// Strength training.
    Strength,
    /// Triathlon.
    Triathlon,
    /// Any code not in the table.
    Other(u32),
}

impl SportType {
    /// Known sports with their codes (from other clients' observations).
    pub const TABLE: &'static [(SportType, u32)] = &[
        (SportType::Run, 100),
        (SportType::IndoorRun, 101),
        (SportType::TrailRun, 102),
        (SportType::Track, 103),
        (SportType::Hike, 104),
        (SportType::RoadBike, 200),
        (SportType::IndoorBike, 201),
        (SportType::PoolSwim, 300),
        (SportType::OpenWaterSwim, 301),
        (SportType::Strength, 402),
        (SportType::Triathlon, 10000),
    ];

    /// Numeric code.
    pub fn code(self) -> u32 {
        if let SportType::Other(c) = self {
            return c;
        }
        Self::TABLE
            .iter()
            .find(|(s, _)| *s == self)
            .map(|(_, c)| *c)
            .expect("every named variant is in TABLE")
    }

    /// Sport for a code; unknown codes become `Other`.
    pub fn from_code(code: u32) -> Self {
        Self::TABLE
            .iter()
            .find(|(_, c)| *c == code)
            .map(|(s, _)| *s)
            .unwrap_or(SportType::Other(code))
    }

    /// Short lower-case name.
    pub fn name(self) -> String {
        match self {
            SportType::Run => "run".into(),
            SportType::IndoorRun => "indoor-run".into(),
            SportType::TrailRun => "trail-run".into(),
            SportType::Track => "track".into(),
            SportType::Hike => "hike".into(),
            SportType::RoadBike => "road-bike".into(),
            SportType::IndoorBike => "indoor-bike".into(),
            SportType::PoolSwim => "pool-swim".into(),
            SportType::OpenWaterSwim => "open-water-swim".into(),
            SportType::Strength => "strength".into(),
            SportType::Triathlon => "triathlon".into(),
            SportType::Other(c) => format!("other-{c}"),
        }
    }
}

impl Serialize for SportType {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u32(self.code())
    }
}

impl<'de> Deserialize<'de> for SportType {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(SportType::from_code(u32::deserialize(d)?))
    }
}
