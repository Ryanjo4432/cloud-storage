use std::fs;

use coldstore::config::{Config, LifecycleRule};
use coldstore::store::Store;
use coldstore::types::Tier;
use coldstore::{lifecycle, StoreError};

// each test gets its own throwaway data root
fn tmp_root(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("coldstore-test-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample(root: &std::path::Path, text: &str) -> std::path::PathBuf {
    let p = root.join("in.txt");
    fs::write(&p, text).unwrap();
    p
}

#[test]
fn put_then_get_roundtrips() {
    let root = tmp_root("roundtrip");
    let src = sample(&root, "some bytes");
    let mut store = Store::open(root.join("store")).unwrap();

    store.put("b", "k", &src).unwrap();
    let out = root.join("out.txt");
    store.get("b", "k", &out).unwrap();

    assert_eq!(fs::read_to_string(out).unwrap(), "some bytes");
}

#[test]
fn duplicate_put_is_rejected() {
    let root = tmp_root("dup");
    let src = sample(&root, "x");
    let mut store = Store::open(root.join("store")).unwrap();

    store.put("b", "k", &src).unwrap();
    let err = store.put("b", "k", &src).unwrap_err();
    assert!(matches!(err, StoreError::Exists(_)));
}

#[test]
fn archived_object_needs_restore() {
    let root = tmp_root("archive");
    let src = sample(&root, "cold data");
    let mut store = Store::open(root.join("store")).unwrap();

    store.put("b", "k", &src).unwrap();
    store.set_tier("b", "k", Tier::Archive).unwrap();

    let out = root.join("out.txt");
    let err = store.get("b", "k", &out).unwrap_err();
    assert!(matches!(err, StoreError::Archived(_)));

    // after restore the read goes through
    store.restore("b", "k", 1).unwrap();
    store.get("b", "k", &out).unwrap();
    assert_eq!(fs::read_to_string(out).unwrap(), "cold data");
}

#[test]
fn catalog_survives_reopen() {
    let root = tmp_root("persist");
    let src = sample(&root, "y");
    {
        let mut store = Store::open(root.join("store")).unwrap();
        store.put("b", "k", &src).unwrap();
    }
    // new handle reads the same catalog off disk
    let store = Store::open(root.join("store")).unwrap();
    assert_eq!(store.stat("b", "k").unwrap().size, 1);
}

#[test]
fn lifecycle_demotes_old_objects() {
    let root = tmp_root("lifecycle");
    let src = sample(&root, "old");
    let mut store = Store::open(root.join("store")).unwrap();
    store.put("b", "k", &src).unwrap();

    // backdate so it looks ancient
    store.catalog_mut().get_mut("b", "k").unwrap().modified =
        chrono::Utc::now() - chrono::Duration::days(400);

    let cfg = Config {
        data_root: root.join("store").to_string_lossy().into_owned(),
        lifecycle: vec![LifecycleRule {
            prefix: String::new(),
            cold_after_days: 30,
            archive_after_days: 180,
        }],
    };

    let moves = lifecycle::run(&mut store, &cfg).unwrap();
    assert_eq!(moves.len(), 1);
    assert_eq!(store.stat("b", "k").unwrap().tier, Tier::Archive);
}
