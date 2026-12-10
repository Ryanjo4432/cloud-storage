use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::StoreError;

/// Where an object currently lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Hot,
    Cold,
    Archive,
}

impl Tier {
    // subdir name under the data root
    pub fn dir(&self) -> &'static str {
        match self {
            Tier::Hot => "hot",
            Tier::Cold => "cold",
            Tier::Archive => "archive",
        }
    }

    pub fn all() -> [Tier; 3] {
        [Tier::Hot, Tier::Cold, Tier::Archive]
    }
}

impl fmt::Display for Tier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.dir())
    }
}

impl FromStr for Tier {
    type Err = StoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "hot" => Ok(Tier::Hot),
            "cold" => Ok(Tier::Cold),
            "archive" => Ok(Tier::Archive),
            other => Err(StoreError::BadTier(other.to_string())),
        }
    }
}

/// Catalog entry for a single object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectMeta {
    pub bucket: String,
    pub key: String,
    pub size: u64,
    pub sha256: String,
    pub tier: Tier,
    pub created: DateTime<Utc>,
    pub modified: DateTime<Utc>,
    // set when an archived object has been restored to cold temporarily
    #[serde(default)]
    pub restore_until: Option<DateTime<Utc>>,
}

impl ObjectMeta {
    // how many days since last change - lifecycle uses this
    pub fn age_days(&self, now: DateTime<Utc>) -> i64 {
        (now - self.modified).num_days()
    }
}
