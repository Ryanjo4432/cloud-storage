use chrono::Utc;

use crate::config::Config;
use crate::error::Result;
use crate::store::Store;
use crate::types::Tier;

/// One tiering decision - what moved and why.
pub struct Move {
    pub bucket: String,
    pub key: String,
    pub from: Tier,
    pub to: Tier,
}

/// Walk every object and demote the ones past their age thresholds.
/// Returns the moves it made so the caller can print them.
pub fn run(store: &mut Store, cfg: &Config) -> Result<Vec<Move>> {
    let now = Utc::now();

    // collect first - we can't move while holding a borrow on the catalog
    let mut planned: Vec<Move> = Vec::new();
    for meta in store.catalog().iter() {
        let rule = match cfg.rule_for(&meta.key) {
            Some(r) => r,
            None => continue,
        };

        let age = meta.age_days(now);
        let want = if age >= rule.archive_after_days {
            Tier::Archive
        } else if age >= rule.cold_after_days {
            Tier::Cold
        } else {
            Tier::Hot
        };

        // only ever move downward, never promote on age
        if tier_rank(want) > tier_rank(meta.tier) {
            planned.push(Move {
                bucket: meta.bucket.clone(),
                key: meta.key.clone(),
                from: meta.tier,
                to: want,
            });
        }
    }

    for m in &planned {
        store.set_tier(&m.bucket, &m.key, m.to)?;
    }
    Ok(planned)
}

// hot < cold < archive
fn tier_rank(t: Tier) -> u8 {
    match t {
        Tier::Hot => 0,
        Tier::Cold => 1,
        Tier::Archive => 2,
    }
}
