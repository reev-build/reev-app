//! Torn-write simulation for the recall store: damage a copy of a live database the way a crash would and check
//! that reopening either yields a consistent committed prefix or fails cleanly, never silent corruption.
mod common {
    pub mod torn;
}
use common::torn::*;
use reev_data::recall::{RecallLimits, RecallStore};

const N: usize = 300;

fn key(i: usize) -> String {
    format!("s/c{i}")
}
fn body(i: usize) -> String {
    format!("نتيجة الأداة رقم {i} السَّلامُ عليكم {}", "ب".repeat(200 + i % 50))
}

/// Writes N entries, one transaction each, and returns the live store (still open, WAL not checkpointed away).
fn live(dir: &std::path::Path) -> (RecallStore, std::path::PathBuf) {
    let p = dir.join("live.sqlite");
    let s = RecallStore::open(&p, RecallLimits { max_entries: 10_000, max_bytes: 1 << 30 }).unwrap();
    for i in 0..N {
        s.put("s", &key(i), &body(i)).unwrap();
    }
    (s, p)
}

/// The present keys must be exactly k0..k(m-1) with intact bodies (every put is its own committed transaction).
fn assert_prefix(s: &RecallStore, ctx: &str) -> usize {
    let (n, _) = s.usage().unwrap();
    for i in 0..N {
        let got = s.get("s", &key(i)).unwrap();
        if i < n {
            assert_eq!(got.as_deref(), Some(body(i).as_str()), "{ctx}: entry {i} of prefix {n}");
        } else {
            assert!(got.is_none(), "{ctx}: entry {i} present after a gap (prefix {n})");
        }
    }
    n
}

#[test]
fn truncated_wal_opens_with_a_committed_prefix() {
    let d = tempfile::tempdir().unwrap();
    let (_live, p) = live(d.path());
    let len = wal_len(&p);
    let mut seen = vec![];
    for (k, cut) in cuts(len).into_iter().enumerate() {
        let c = d.path().join(format!("c{k}.sqlite"));
        copy_db(&p, &c);
        if len > 0 {
            truncate_wal(&c, cut);
        }
        let s = RecallStore::open(&c, RecallLimits { max_entries: 10_000, max_bytes: 1 << 30 }).unwrap_or_else(|e| panic!("cut {cut} of {len}: {e}"));
        s.quick_check().unwrap_or_else(|e| panic!("cut {cut}: {e}"));
        seen.push((cut, assert_prefix(&s, &format!("cut {cut}"))));
    }
    // the full WAL keeps (at least) everything that was committed; shorter cuts never keep more
    let full = seen.last().unwrap().1;
    assert_eq!(full, N);
    assert!(seen.windows(2).all(|w| w[0].1 <= w[1].1), "longer WAL must not hold less: {seen:?}");
}

#[test]
fn garbage_after_wal_is_ignored() {
    let d = tempfile::tempdir().unwrap();
    let (_live, p) = live(d.path());
    for (k, n) in [1usize, 24, 100, 4120, 9000].into_iter().enumerate() {
        let c = d.path().join(format!("g{k}.sqlite"));
        copy_db(&p, &c);
        if wal_len(&c) > 0 {
            append_garbage(&c, 7 + k as u64, n);
        }
        let s = RecallStore::open(&c, RecallLimits { max_entries: 10_000, max_bytes: 1 << 30 }).unwrap();
        assert_eq!(assert_prefix(&s, &format!("garbage {n}")), N);
    }
}

#[test]
fn bit_flips_in_main_file_are_detected_or_harmless() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("m.sqlite");
    {
        let s = RecallStore::open(&p, RecallLimits { max_entries: 10_000, max_bytes: 1 << 30 }).unwrap();
        for i in 0..N {
            s.put("s", &key(i), &body(i)).unwrap();
        }
        // fold the WAL into the main file so the flips hit real data pages
        drop(s);
    }
    let (mut detected, mut harmless, mut recovered) = (0, 0, 0);
    for seed in 1..=40u64 {
        let c = d.path().join(format!("f{seed}.sqlite"));
        copy_db(&p, &c);
        flip_bytes(&c, seed * 977, 1 + (seed as usize % 5), false);
        let (s, was_replaced) = RecallStore::open_recovering(&c, RecallLimits { max_entries: 10_000, max_bytes: 1 << 30 }).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        if was_replaced {
            s.quick_check().unwrap();
            recovered += 1;
            assert_eq!(s.usage().unwrap().0, 0, "replacement store must be empty");
            let moved: Vec<_> = std::fs::read_dir(d.path()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&format!("f{seed}.sqlite.corrupt"))).collect();
            assert!(!moved.is_empty(), "damaged file must be kept aside");
            detected += 1;
        } else {
            // Either the flip hit free space, or a body: a damaged body must read as absent, never as altered text.
            let mut dropped = 0;
            for i in 0..N {
                match s.get("s", &key(i)) {
                    Ok(Some(t)) => assert_eq!(t, body(i), "seed {seed}: entry {i} silently changed"),
                    Ok(None) => dropped += 1,
                    // a page SQLite itself rejects: a clean error the engine's lookup() turns into "unknown"
                    Err(reev_data::DataError::Sqlite(_)) => dropped += 1,
                    Err(e) => panic!("seed {seed}: unexpected error {e}"),
                }
            }
            if dropped == 0 {
                harmless += 1;
            } else {
                detected += 1;
            }
        }
    }
    eprintln!("bit flips: detected+recovered {detected}, harmless {harmless}, recovered {recovered}");
}

#[test]
fn garbage_file_is_replaced_and_kept_aside() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("g.sqlite");
    std::fs::write(&p, vec![0xABu8; 5000]).unwrap();
    let (s, replaced) = RecallStore::open_recovering(&p, RecallLimits::default()).unwrap();
    assert!(replaced);
    s.put("s", "x", "y").unwrap();
    assert_eq!(s.get("s", "x").unwrap().as_deref(), Some("y"));
    assert!(std::fs::read_dir(d.path()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("corrupt")));
}

#[test]
fn healthy_file_is_not_touched_by_open_recovering() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("h.sqlite");
    RecallStore::open(&p, RecallLimits::default()).unwrap().put("s", "x", "y").unwrap();
    let (s, replaced) = RecallStore::open_recovering(&p, RecallLimits::default()).unwrap();
    assert!(!replaced);
    assert_eq!(s.get("s", "x").unwrap().as_deref(), Some("y"));
}
