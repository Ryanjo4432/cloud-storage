use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::error::Result;
use crate::types::Tier;

/// Filesystem layout:
///   <root>/<tier>/<bucket>/<key>
/// keys can contain slashes so we just treat them as nested paths.
pub struct Backend {
    root: PathBuf,
}

impl Backend {
    pub fn new<P: Into<PathBuf>>(root: P) -> Self {
        Backend { root: root.into() }
    }

    fn obj_path(&self, tier: Tier, bucket: &str, key: &str) -> PathBuf {
        self.root.join(tier.dir()).join(bucket).join(key)
    }

    // copy a file in and return (size, sha256)
    pub fn write(&self, tier: Tier, bucket: &str, key: &str, src: &Path) -> Result<(u64, String)> {
        let dst = self.obj_path(tier, bucket, key);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut input = fs::File::open(src)?;
        let mut output = fs::File::create(&dst)?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut total = 0u64;

        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            output.write_all(&buf[..n])?;
            total += n as u64;
        }

        let digest = format!("{:x}", hasher.finalize());
        Ok((total, digest))
    }

    pub fn read_to(&self, tier: Tier, bucket: &str, key: &str, dst: &Path) -> Result<()> {
        let src = self.obj_path(tier, bucket, key);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&src, dst)?;
        Ok(())
    }

    // move bytes between tiers (used by tiering + restore)
    pub fn relocate(&self, from: Tier, to: Tier, bucket: &str, key: &str) -> Result<()> {
        let src = self.obj_path(from, bucket, key);
        let dst = self.obj_path(to, bucket, key);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        // rename is cheap on the same fs, fall back to copy+delete otherwise
        if fs::rename(&src, &dst).is_err() {
            fs::copy(&src, &dst)?;
            fs::remove_file(&src)?;
        }
        Ok(())
    }

    // copy bytes to another tier without touching the source (used by restore)
    pub fn copy(&self, from: Tier, to: Tier, bucket: &str, key: &str) -> Result<()> {
        let src = self.obj_path(from, bucket, key);
        let dst = self.obj_path(to, bucket, key);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&src, &dst)?;
        Ok(())
    }

    pub fn remove(&self, tier: Tier, bucket: &str, key: &str) -> Result<()> {
        let p = self.obj_path(tier, bucket, key);
        if p.exists() {
            fs::remove_file(p)?;
        }
        Ok(())
    }

    pub fn exists(&self, tier: Tier, bucket: &str, key: &str) -> bool {
        self.obj_path(tier, bucket, key).exists()
    }
}
