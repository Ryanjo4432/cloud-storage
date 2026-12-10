use std::path::{Path, PathBuf};

use chrono::{Duration, Utc};

use crate::backend::Backend;
use crate::catalog::{self, Catalog};
use crate::error::{Result, StoreError};
use crate::types::{ObjectMeta, Tier};

/// High level API. Everything new lands in hot; tiering moves it down later.
pub struct Store {
    backend: Backend,
    catalog: Catalog,
}

impl Store {
    pub fn open<P: Into<PathBuf>>(root: P) -> Result<Self> {
        let root = root.into();
        let catalog = Catalog::load(catalog::default_path(&root))?;
        Ok(Store {
            backend: Backend::new(root),
            catalog,
        })
    }

    pub fn put(&mut self, bucket: &str, key: &str, src: &Path) -> Result<ObjectMeta> {
        if self.catalog.get(bucket, key).is_some() {
            return Err(StoreError::Exists(format!("{bucket}/{key}")));
        }

        let (size, sha) = self.backend.write(Tier::Hot, bucket, key, src)?;
        let now = Utc::now();
        let meta = ObjectMeta {
            bucket: bucket.to_string(),
            key: key.to_string(),
            size,
            sha256: sha,
            tier: Tier::Hot,
            created: now,
            modified: now,
            restore_until: None,
        };
        self.catalog.put(meta.clone());
        self.catalog.flush()?;
        Ok(meta)
    }

    pub fn get(&self, bucket: &str, key: &str, dst: &Path) -> Result<()> {
        let meta = self
            .catalog
            .get(bucket, key)
            .ok_or_else(|| StoreError::NoObject(format!("{bucket}/{key}")))?;

        // archived objects need a restore pass first, unless a restore is live
        if meta.tier == Tier::Archive && !self.restore_active(meta) {
            return Err(StoreError::Archived(format!("{bucket}/{key}")));
        }

        let read_tier = if meta.tier == Tier::Archive {
            Tier::Cold // restored copy sits in cold
        } else {
            meta.tier
        };
        self.backend.read_to(read_tier, bucket, key, dst)
    }

    pub fn stat(&self, bucket: &str, key: &str) -> Result<&ObjectMeta> {
        self.catalog
            .get(bucket, key)
            .ok_or_else(|| StoreError::NoObject(format!("{bucket}/{key}")))
    }

    pub fn delete(&mut self, bucket: &str, key: &str) -> Result<()> {
        let meta = self.catalog.remove(bucket, key)?;
        self.backend.remove(meta.tier, bucket, key)?;
        // a restored copy might still be in cold, clean that up too
        if meta.tier == Tier::Archive {
            self.backend.remove(Tier::Cold, bucket, key)?;
        }
        self.catalog.flush()
    }

    /// Move an object to a different tier.
    pub fn set_tier(&mut self, bucket: &str, key: &str, to: Tier) -> Result<()> {
        let from = {
            let m = self
                .catalog
                .get(bucket, key)
                .ok_or_else(|| StoreError::NoObject(format!("{bucket}/{key}")))?;
            m.tier
        };
        if from == to {
            return Ok(());
        }

        self.backend.relocate(from, to, bucket, key)?;
        let now = Utc::now();
        if let Some(m) = self.catalog.get_mut(bucket, key) {
            m.tier = to;
            m.modified = now;
            m.restore_until = None;
        }
        self.catalog.flush()
    }

    /// Pull an archived object back up to cold for `days`.
    pub fn restore(&mut self, bucket: &str, key: &str, days: i64) -> Result<()> {
        let tier = self
            .catalog
            .get(bucket, key)
            .map(|m| m.tier)
            .ok_or_else(|| StoreError::NoObject(format!("{bucket}/{key}")))?;

        if tier != Tier::Archive {
            // nothing to do, it's already readable
            return Ok(());
        }

        // copy archive -> cold but keep the catalog tier as archive
        self.backend.copy(Tier::Archive, Tier::Cold, bucket, key)?;

        let until = Utc::now() + Duration::days(days);
        if let Some(m) = self.catalog.get_mut(bucket, key) {
            m.restore_until = Some(until);
        }
        self.catalog.flush()
    }

    pub fn list(&self, bucket: &str) -> Vec<&ObjectMeta> {
        self.catalog.list(bucket)
    }

    pub fn buckets(&self) -> Vec<String> {
        self.catalog.buckets()
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub fn catalog_mut(&mut self) -> &mut Catalog {
        &mut self.catalog
    }

    fn restore_active(&self, meta: &ObjectMeta) -> bool {
        match meta.restore_until {
            Some(until) => until > Utc::now(),
            None => false,
        }
    }
}
