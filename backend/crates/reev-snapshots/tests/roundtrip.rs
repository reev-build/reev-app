//! Property-style round trips for snapshots: seeded random file contents (Arabic text, binary, multi-megabyte)
//! are recorded, overwritten and restored; the bytes must come back exactly. Failures replay from the seed.
#[path = "../../reev-data/tests/common/torn.rs"]
mod torn;
use reev_snapshots::{Config, RestoreOpts, SnapshotRequest, SnapshotStore};
use std::path::PathBuf;
use torn::*;

fn gen(r: &mut Rng, i: usize, big: bool) -> Vec<u8> {
    match r.below(3) {
        0 if big && i == 0 => random_text(r, 1_200_000, 1_200_000).into_bytes(),
        0 => random_text(r, 0, 3000).into_bytes(),
        1 => {
            let n = if big && i == 1 { 3_000_000 } else { r.below(5000) as usize };
            random_bytes(r, n)
        }
        _ => Vec::new(),
    }
}

#[test]
fn record_overwrite_restore_gives_original_bytes() {
    for seed in 1..=15u64 {
        let d = tempfile::tempdir().unwrap();
        let mut r = Rng(seed * 6007);
        let ws = d.path().join("ws");
        std::fs::create_dir_all(ws.join("sub")).unwrap();
        let n = 2 + r.below(8) as usize;
        let mut originals: Vec<(PathBuf, Option<Vec<u8>>)> = vec![];
        for i in 0..n {
            let p = PathBuf::from(if i % 3 == 0 { format!("sub/ملف-{i}.txt") } else { format!("f{i}.bin") });
            if r.below(5) == 0 {
                originals.push((p, None)); // did not exist before the edit
            } else {
                let b = gen(&mut r, i, seed == 1);
                std::fs::write(ws.join(&p), &b).unwrap();
                originals.push((p, Some(b)));
            }
        }
        let mut st = SnapshotStore::open(&d.path().join("store"), Config { max_file_bytes: 8 << 20, ..Config::default() }).unwrap();
        let paths: Vec<PathBuf> = originals.iter().map(|(p, _)| p.clone()).collect();
        let out = st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t", workspace_root: &ws, paths: &paths, label: None }).unwrap();
        assert!(out.skipped.is_empty(), "seed {seed}: {:?}", out.skipped);
        // the "edit": overwrite or create every path
        for (p, _) in &originals {
            std::fs::write(ws.join(p), random_text(&mut r, 1, 200)).unwrap();
        }
        let rep = st.restore(out.id, &RestoreOpts { force: true, ..Default::default() }).unwrap();
        assert!(rep.complete(), "seed {seed}: {rep:?}");
        for (p, orig) in &originals {
            match orig {
                Some(b) => assert_eq!(&std::fs::read(ws.join(p)).unwrap(), b, "seed {seed}: {}", p.display()),
                None => assert!(!ws.join(p).exists(), "seed {seed}: {} should have been deleted", p.display()),
            }
        }
    }
}

#[test]
fn restore_works_from_a_reopened_store_and_from_the_index_backup() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rng(31337);
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let orig = random_text(&mut r, 5000, 5000);
    std::fs::write(ws.join("a.txt"), &orig).unwrap();
    let store = d.path().join("store");
    let id = {
        let mut st = SnapshotStore::open(&store, Config::default()).unwrap();
        let o = st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t", workspace_root: &ws, paths: &[PathBuf::from("a.txt")], label: Some("عنوان") }).unwrap();
        st.maintenance(true).unwrap();
        o.id
    };
    std::fs::write(ws.join("a.txt"), "edited").unwrap();
    // reopen: same result
    let st = SnapshotStore::open(&store, Config::default()).unwrap();
    assert!(st.restore(id, &RestoreOpts { force: true, ..Default::default() }).unwrap().complete());
    assert_eq!(std::fs::read_to_string(ws.join("a.txt")).unwrap(), orig);
    drop(st);
    // lose the index, restore the newest backup: the snapshot is back and restores the same bytes
    std::fs::write(ws.join("a.txt"), "edited again").unwrap();
    std::fs::write(store.join("index.sqlite"), b"garbage garbage garbage").unwrap();
    let (st, rec) = SnapshotStore::open_recovering(&store, Config::default()).unwrap();
    assert!(matches!(rec.action, reev_snapshots::durability::StoreRecoveryAction::RestoredBackup(_)), "{rec:?}");
    assert!(st.restore(id, &RestoreOpts { force: true, ..Default::default() }).unwrap().complete());
    assert_eq!(std::fs::read_to_string(ws.join("a.txt")).unwrap(), orig);
}
