//! Torn-write simulation for the snapshot store index (index.sqlite). Objects are written and fsynced before the
//! index row, so a torn index may lose the newest snapshots but must never reference a missing or wrong object.
#[path = "../../reev-data/tests/common/torn.rs"]
mod torn;
use reev_snapshots::{Config, EntryState, Filter, SnapshotRequest, SnapshotStore};
use std::path::{Path, PathBuf};
use torn::*;

const N: usize = 120;

fn content(i: usize) -> String {
    format!("محتوى الملف الأصلي رقم {i} السَّلامُ عليكم {}", "ي".repeat(100 + i % 40))
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else if !e.file_name().to_string_lossy().ends_with("-shm") {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn live(dir: &Path) -> (SnapshotStore, PathBuf) {
    let ws = dir.join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let store = dir.join("store");
    let mut st = SnapshotStore::open(&store, Config::default()).unwrap();
    for i in 0..N {
        std::fs::write(ws.join(format!("f{i}.txt")), content(i)).unwrap();
        st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: &format!("t{i}"), workspace_root: &ws, paths: &[PathBuf::from(format!("f{i}.txt"))], label: None }).unwrap();
    }
    (st, store)
}

fn check_prefix(st: &SnapshotStore, ctx: &str) -> usize {
    st.deep_check().unwrap_or_else(|e| panic!("{ctx}: {e}"));
    let list = st.list(&Filter::default()).unwrap();
    let n = list.len();
    let mut turns: Vec<String> = list.iter().map(|s| s.turn_id.clone()).collect();
    turns.sort();
    let mut want: Vec<String> = (0..n).map(|i| format!("t{i}")).collect();
    want.sort();
    assert_eq!(turns, want, "{ctx}: snapshots are not a prefix");
    for s in list {
        let i: usize = s.turn_id[1..].parse().unwrap();
        let d = st.get(s.id).unwrap();
        assert_eq!(d.entries.len(), 1, "{ctx}");
        let e = &d.entries[0];
        assert_eq!(e.state, EntryState::File, "{ctx}");
        let bytes = st.read_object(e.hash.as_deref().unwrap()).unwrap().unwrap_or_else(|| panic!("{ctx}: object of t{i} missing"));
        assert_eq!(bytes, content(i).as_bytes(), "{ctx}: object of t{i} differs");
    }
    n
}

#[test]
fn truncated_wal_opens_with_a_committed_prefix_and_intact_objects() {
    let d = tempfile::tempdir().unwrap();
    let (_live, store) = live(d.path());
    let idx = store.join("index.sqlite");
    let len = wal_len(&idx);
    let mut counts = vec![];
    for (k, cut) in cuts(len).into_iter().enumerate() {
        let c = d.path().join(format!("c{k}"));
        copy_dir(&store, &c);
        if len > 0 {
            truncate_wal(&c.join("index.sqlite"), cut);
        }
        let st = SnapshotStore::open(&c, Config::default()).unwrap_or_else(|e| panic!("cut {cut} of {len}: {e}"));
        counts.push(check_prefix(&st, &format!("cut {cut}")));
    }
    assert_eq!(*counts.last().unwrap(), N);
    assert!(counts.windows(2).all(|w| w[0] <= w[1]), "{counts:?}");
}

#[test]
fn garbage_after_wal_is_ignored() {
    let d = tempfile::tempdir().unwrap();
    let (_live, store) = live(d.path());
    for (k, n) in [1usize, 24, 4120, 9000].into_iter().enumerate() {
        let c = d.path().join(format!("g{k}"));
        copy_dir(&store, &c);
        if wal_len(&c.join("index.sqlite")) > 0 {
            append_garbage(&c.join("index.sqlite"), 5 + k as u64, n);
        }
        let st = SnapshotStore::open(&c, Config::default()).unwrap();
        assert_eq!(check_prefix(&st, &format!("garbage {n}")), N);
    }
}

#[test]
fn bit_flips_in_index_end_in_open_recovering_with_a_healthy_store() {
    let d = tempfile::tempdir().unwrap();
    let (mut live_st, store) = live(d.path());
    live_st.maintenance(true).unwrap(); // checkpoint and write an index backup
    drop(live_st);
    let (mut replaced, mut same, mut changed) = (0, 0, 0);
    for seed in 1..=30u64 {
        let c = d.path().join(format!("f{seed}"));
        copy_dir(&store, &c);
        flip_bytes(&c.join("index.sqlite"), seed * 313, 1 + (seed as usize % 4), false);
        let (st, rec) = SnapshotStore::open_recovering(&c, Config::default()).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        st.deep_check().unwrap_or_else(|e| panic!("seed {seed}: unhealthy store handed back: {e}"));
        if !matches!(rec.action, reev_snapshots::durability::StoreRecoveryAction::None) {
            replaced += 1;
            continue;
        }
        // not replaced: every entry that still says File must point at the right bytes
        let mut ok = true;
        for s in st.list(&Filter::default()).unwrap() {
            let i: usize = s.turn_id[1..].parse().unwrap();
            for e in st.get(s.id).unwrap().entries {
                if e.state == EntryState::File && st.read_object(e.hash.as_deref().unwrap()).unwrap().as_deref() != Some(content(i).as_bytes()) {
                    ok = false;
                }
            }
        }
        if ok {
            same += 1;
        } else {
            changed += 1;
        }
    }
    eprintln!("snapshot index flips: replaced/restored {replaced}, healthy {same}, wrong object reference {changed}");
    assert_eq!(changed, 0, "an entry must never point at wrong bytes without detection");
}
