//! Schema upgrade matrix and downgrade refusal for the snapshot index.
use reev_snapshots::{Config, Filter, SnapshotStore, SCHEMA_VERSION};
use rusqlite::Connection;
use std::path::Path;

fn uv(dir: &Path) -> i64 {
    Connection::open(dir.join("index.sqlite")).unwrap().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap()
}

/// Layouts shipped by earlier builds: A = snapshots/objects/entries only, B = A + turns (current layout, unstamped).
const LAYOUT_A: &str = "
CREATE TABLE snapshots(id INTEGER PRIMARY KEY, session_id TEXT NOT NULL, turn_id TEXT NOT NULL, workspace_root TEXT NOT NULL, ts_ms INTEGER NOT NULL, label TEXT, UNIQUE(session_id, turn_id));
CREATE TABLE objects(hash TEXT PRIMARY KEY, size INTEGER NOT NULL);
CREATE TABLE entries(snapshot_id INTEGER NOT NULL REFERENCES snapshots(id) ON DELETE CASCADE, path TEXT NOT NULL, state TEXT NOT NULL, hash TEXT, size INTEGER NOT NULL DEFAULT 0, mode INTEGER, reason TEXT, after_recorded INTEGER NOT NULL DEFAULT 0, after_hash TEXT, PRIMARY KEY(snapshot_id, path));
INSERT INTO snapshots(session_id,turn_id,workspace_root,ts_ms) VALUES('s','t','/w',1);
INSERT INTO entries(snapshot_id,path,state) VALUES(1,'a.txt','absent');
";

fn make(dir: &Path, sql: &str, version: i64) {
    std::fs::create_dir_all(dir).unwrap();
    let c = Connection::open(dir.join("index.sqlite")).unwrap();
    c.execute_batch(sql).unwrap();
    c.pragma_update(None, "user_version", version).unwrap();
}

#[test]
fn fresh_store_is_stamped() {
    let d = tempfile::tempdir().unwrap();
    SnapshotStore::open(d.path(), Config::default()).unwrap();
    assert_eq!(uv(d.path()), SCHEMA_VERSION);
}

#[test]
fn old_layouts_upgrade_in_place_and_keep_data() {
    {
        let (label, sql) = ("A (no turns table)", LAYOUT_A);
        let d = tempfile::tempdir().unwrap();
        make(d.path(), sql, 0);
        let st = SnapshotStore::open(d.path(), Config::default()).unwrap_or_else(|e| panic!("{label}: {e}"));
        assert_eq!(st.list(&Filter::default()).unwrap().len(), 1, "{label}");
        assert!(!st.turn_recorded("s", "t").unwrap(), "{label}: turns table exists and is empty");
        drop(st);
        assert_eq!(uv(d.path()), SCHEMA_VERSION);
        // opening again is a no-op
        SnapshotStore::open(d.path(), Config::default()).unwrap();
        assert_eq!(uv(d.path()), SCHEMA_VERSION);
    }
}

#[test]
fn newer_store_is_refused_and_left_untouched() {
    let d = tempfile::tempdir().unwrap();
    make(d.path(), LAYOUT_A, SCHEMA_VERSION + 1);
    let before = std::fs::read(d.path().join("index.sqlite")).unwrap();
    let err = SnapshotStore::open(d.path(), Config::default()).err().expect("must refuse");
    assert!(err.to_string().contains("newer"), "{err}");
    // open_recovering must not treat "newer" as damage
    let err2 = SnapshotStore::open_recovering(d.path(), Config::default()).err().expect("must refuse");
    assert!(err2.to_string().contains("newer"));
    assert_eq!(std::fs::read(d.path().join("index.sqlite")).unwrap(), before, "file modified");
    assert!(std::fs::read_dir(d.path()).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("corrupt")));
    assert_eq!(uv(d.path()), SCHEMA_VERSION + 1);
}
