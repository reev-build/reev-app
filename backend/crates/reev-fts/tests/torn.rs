//! Torn-write simulation for the FTS index. See reev-data/tests/torn.rs; same method, same helpers.
#[path = "../../reev-data/tests/common/torn.rs"]
mod torn;
use reev_fts::{FtsIndex, MessageRec, SearchOptions};
use torn::*;

const N: usize = 250;

fn rec(i: usize) -> MessageRec {
    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 10), seq: i as i64, role: "user".into(), ts: i as i64, text: format!("رسالة رقم {i} السَّلامُ عليكم الإِسْكَنْدَرِيَّة hello {i}") }
}

fn live(dir: &std::path::Path) -> (FtsIndex, std::path::PathBuf) {
    let p = dir.join("live.sqlite");
    let mut ix = FtsIndex::open(&p).unwrap();
    for i in 0..N {
        ix.upsert_message(&rec(i)).unwrap();
    }
    (ix, p)
}

fn texts(path: &std::path::Path) -> Vec<(String, String)> {
    let c = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    // read as bytes: a damaged text value may be invalid UTF-8
    let Ok(mut st) = c.prepare("SELECT CAST(message_id AS BLOB), CAST(text AS BLOB) FROM messages ORDER BY id") else { return vec![] };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))) else { return vec![] };
    rows.filter_map(|r| r.ok()).map(|(a, b)| (String::from_utf8_lossy(&a).into_owned(), String::from_utf8_lossy(&b).into_owned())).collect()
}

#[test]
fn truncated_wal_opens_with_a_committed_prefix_and_consistent_index() {
    let d = tempfile::tempdir().unwrap();
    let (_live, p) = live(d.path());
    let len = wal_len(&p);
    let mut counts = vec![];
    for (k, cut) in cuts(len).into_iter().enumerate() {
        let c = d.path().join(format!("c{k}.sqlite"));
        copy_db(&p, &c);
        if len > 0 {
            truncate_wal(&c, cut);
        }
        let ix = FtsIndex::open(&c).unwrap_or_else(|e| panic!("cut {cut} of {len}: {e}"));
        ix.integrity_check().unwrap_or_else(|e| panic!("cut {cut}: {e}"));
        ix.deep_check().unwrap_or_else(|e| panic!("cut {cut}: {e}"));
        let n = ix.message_count().unwrap() as usize;
        assert!(n <= N);
        // prefix: exactly m0..m(n-1), text intact, and the index finds the newest one
        let got = texts(&c);
        for (i, (id, t)) in got.iter().enumerate() {
            assert_eq!((id.as_str(), t.as_str()), (format!("m{i}").as_str(), rec(i).text.as_str()), "cut {cut}");
        }
        if n > 0 {
            let hits = ix.search(&format!("{}", n - 1), &SearchOptions { limit: 50, ..Default::default() }).unwrap();
            assert!(hits.iter().any(|h| h.message_id == format!("m{}", n - 1)), "cut {cut}: newest message not searchable");
        }
        counts.push(n);
    }
    assert_eq!(*counts.last().unwrap(), N);
    assert!(counts.windows(2).all(|w| w[0] <= w[1]), "{counts:?}");
}

#[test]
fn garbage_after_wal_is_ignored() {
    let d = tempfile::tempdir().unwrap();
    let (_live, p) = live(d.path());
    for (k, n) in [1usize, 24, 4120, 9000].into_iter().enumerate() {
        let c = d.path().join(format!("g{k}.sqlite"));
        copy_db(&p, &c);
        if wal_len(&c) > 0 {
            append_garbage(&c, 11 + k as u64, n);
        }
        let ix = FtsIndex::open(&c).unwrap();
        ix.deep_check().unwrap();
        assert_eq!(ix.message_count().unwrap() as usize, N);
    }
}

#[test]
fn bit_flips_end_in_open_recovering_with_a_healthy_index() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("m.sqlite");
    {
        let mut ix = FtsIndex::open(&p).unwrap();
        for i in 0..N {
            ix.upsert_message(&rec(i)).unwrap();
        }
        ix.maintenance().unwrap(); // fold the WAL into the main file
    }
    let (mut replaced, mut healthy_same, mut healthy_changed) = (0, 0, 0);
    for seed in 1..=40u64 {
        let dir = d.path().join(format!("f{seed}"));
        std::fs::create_dir_all(&dir).unwrap();
        let c = dir.join("m.sqlite");
        copy_db(&p, &c);
        flip_bytes(&c, seed * 131, 1 + (seed as usize % 4), false);
        let (ix, rec_) = match FtsIndex::open_recovering(&c) {
            Ok(x) => x,
            Err(e) => panic!("seed {seed}: open_recovering failed: {e}"),
        };
        ix.deep_check().unwrap_or_else(|e| panic!("seed {seed}: store handed back unhealthy: {e}"));
        if rec_.needs_resync() {
            replaced += 1;
            continue;
        }
        let same = texts(&c).iter().enumerate().all(|(i, (_, t))| *t == rec(i).text) && ix.message_count().unwrap() as usize == N;
        if same {
            healthy_same += 1;
        } else {
            healthy_changed += 1; // v3: a flip inside stored text fails the checksum in deep_check, so this stays 0
        }
    }
    eprintln!("fts bit flips: replaced/restored {replaced}, healthy and identical {healthy_same}, healthy but text changed {healthy_changed}");
    assert_eq!(healthy_changed, 0, "v3 checksums: every text flip must be caught by deep_check at open");
}
