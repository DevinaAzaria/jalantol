//! Disposable CI-only native version / synthetic encrypted catalog probe.
//! Never point the fixture variable at an existing operational database.
#![cfg(feature = "drive")]
use rusqlite::Connection;
use std::{env, fs, path::Path};

fn open_fixture(path: &Path, key: &str) -> Connection {
    let db = Connection::open(path).expect("open synthetic database");
    // Only the fixed synthetic strings defined within this test are accepted.
    assert!(matches!(key, "synthetic-lab-key" | "synthetic-wrong-key"));
    db.execute_batch(&format!("PRAGMA key='{key}'; PRAGMA temp_store=MEMORY;"))
        .expect("set test cipher key");
    db
}
fn create_fixture(path: &Path) {
    assert!(!path.exists(), "refusing to overwrite a fixture");
    let db = open_fixture(path, "synthetic-lab-key");
    db.execute_batch("CREATE TABLE sample (v TEXT NOT NULL); INSERT INTO sample VALUES ('synthetic marker');")
        .expect("write synthetic fixture");
    drop(db);
    let data = fs::read(path).expect("read fixture header");
    assert!(data.len() > 16 && &data[..16] != b"SQLite format 3\0");
}
fn verify_fixture(path: &Path) {
    assert!(path.is_file(), "synthetic fixture missing");
    let db = open_fixture(path, "synthetic-lab-key");
    let v: String = db.query_row("SELECT v FROM sample", [], |r| r.get(0)).unwrap();
    assert_eq!(v, "synthetic marker");
    let cipher: String = db.query_row("PRAGMA cipher_version", [], |r| r.get(0)).unwrap();
    assert!(!cipher.is_empty());
    let sqlite: String = db.query_row("SELECT sqlite_version()", [], |r| r.get(0)).unwrap();
    println!("native versions: SQLite {sqlite}; SQLCipher {cipher}");
    drop(db);
    let wrong = open_fixture(path, "synthetic-wrong-key");
    let result = wrong.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0));
    assert!(result.is_err(), "wrong key unexpectedly opened encrypted fixture");
}
fn numeric_sqlite_version(version: &str) -> (u32,u32,u32) {
    let mut parts = version.split('.');
    let mut next = || parts.next().expect("version component").parse::<u32>().expect("numeric version");
    (next(), next(), next())
}
#[test]
fn synthetic_catalog_native_compatibility() {
    // The workflow is the only intended invocation. Do not accept a real DB path.
    let phase = env::var("DEP_LAB_PHASE").expect("set lab phase");
    let runner = std::path::PathBuf::from(env::var("RUNNER_TEMP").expect("CI runner only"));
    let catalog = std::path::PathBuf::from(env::var("DEP_LAB_CATALOG").expect("synthetic fixture path"));
    assert_eq!(catalog, runner.join("synthetic-catalog.db"));
    match phase.as_str() {
        "baseline" => {
            create_fixture(&catalog);
            verify_fixture(&catalog);
        }
        "candidate" => {
            verify_fixture(&catalog);
            let db = open_fixture(&catalog, "synthetic-lab-key");
            let sqlite: String = db.query_row("SELECT sqlite_version()", [], |r| r.get(0)).unwrap();
            assert!(numeric_sqlite_version(&sqlite) >= (3,54,0), "native SQLite version below lab gate");
            drop(db);
            let temp = tempfile::tempdir_in(&runner).unwrap();
            let fresh = temp.path().join("new-candidate.db");
            create_fixture(&fresh);
            verify_fixture(&fresh);
        }
        _ => panic!("invalid phase"),
    }
}

#[test]
fn unsigned_catalog_value_bounds_fail_closed() {
    let db = Connection::open_in_memory().expect("in-memory test");
    let max = i64::MAX as u64;
    let out: u64 = db.query_row("SELECT ?1", [max], |r| r.get(0)).unwrap();
    assert_eq!(out, max);
    assert!(db.query_row("SELECT -1", [], |r| r.get::<_, u64>(0)).is_err(),
            "negative SQL integer unexpectedly accepted as unsigned");
    assert!(db.query_row("SELECT ?1", [u64::MAX], |r| r.get::<_, i64>(0)).is_err(),
            "out-of-range unsigned input unexpectedly accepted");
}
