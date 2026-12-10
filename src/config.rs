use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Result, StoreError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub data_root: String,

    #[serde(default)]
    pub lifecycle: Vec<LifecycleRule>,
}

/// Age thresholds (days) after which an object drops a tier.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifecycleRule {
    // applies to objects whose key starts with this (empty = all)
    #[serde(default)]
    pub prefix: String,

    pub cold_after_days: i64,
    pub archive_after_days: i64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            data_root: "./data".to_string(),
            lifecycle: vec![LifecycleRule {
                prefix: String::new(),
                cold_after_days: 30,
                archive_after_days: 180,
            }],
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Config> {
        if !path.exists() {
            return Ok(Config::default());
        }
        let raw = fs::read_to_string(path)?;
        let cfg = toml::from_str(&raw).map_err(|e| StoreError::Config(e.to_string()))?;
        Ok(cfg)
    }

    // first rule whose prefix matches the key
    pub fn rule_for<'a>(&'a self, key: &str) -> Option<&'a LifecycleRule> {
        self.lifecycle
            .iter()
            .find(|r| key.starts_with(&r.prefix))
    }
}
