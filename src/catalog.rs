use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Result, StoreError};
use crate::types::ObjectMeta;

// key used inside the index map
fn ck(bucket: &str, key: &str) -> String {
    format!("{bucket}/{key}")
}

/// In-memory index backed by a single json file. Small scale on purpose -
/// if this ever grows up it should move to sqlite.
pub struct Catalog {
    path: PathBuf,
    objects: BTreeMap<String, ObjectMeta>,
    dirty: bool,
}

impl Catalog {
    pub fn load<P: Into<PathBuf>>(path: P) -> Result<Self> {
        let path = path.into();
        let objects = if path.exists() {
            let raw = fs::read_to_string(&path)?;
            serde_json::from_str(&raw)?
        } else {
            BTreeMap::new()
        };
        Ok(Catalog {
            path,
            objects,
            dirty: false,
        })
    }

    pub fn flush(&mut self) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        // write to temp then rename so a crash can't leave a half file
        let tmp = self.path.with_extension("json.tmp");
        let data = serde_json::to_string_pretty(&self.objects)?;
        fs::write(&tmp, data)?;
        fs::rename(&tmp, &self.path)?;
        self.dirty = false;
        Ok(())
    }

    pub fn get(&self, bucket: &str, key: &str) -> Option<&ObjectMeta> {
        self.objects.get(&ck(bucket, key))
    }

    pub fn get_mut(&mut self, bucket: &str, key: &str) -> Option<&mut ObjectMeta> {
        self.dirty = true;
        self.objects.get_mut(&ck(bucket, key))
    }

    pub fn put(&mut self, meta: ObjectMeta) {
        self.dirty = true;
        self.objects.insert(ck(&meta.bucket, &meta.key), meta);
    }

    pub fn remove(&mut self, bucket: &str, key: &str) -> Result<ObjectMeta> {
        self.dirty = true;
        self.objects
            .remove(&ck(bucket, key))
            .ok_or_else(|| StoreError::NoObject(ck(bucket, key)))
    }

    // all objects in a bucket, sorted by key (BTreeMap gives us that)
    pub fn list(&self, bucket: &str) -> Vec<&ObjectMeta> {
        self.objects
            .values()
            .filter(|m| m.bucket == bucket)
            .collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ObjectMeta> {
        self.objects.values()
    }

    pub fn buckets(&self) -> Vec<String> {
        let mut seen: Vec<String> = self
            .objects
            .values()
            .map(|m| m.bucket.clone())
            .collect();
        seen.sort();
        seen.dedup();
        seen
    }
}

// convenience so callers don't have to remember the filename convention
pub fn default_path(root: &Path) -> PathBuf {
    root.join("catalog.json")
}
