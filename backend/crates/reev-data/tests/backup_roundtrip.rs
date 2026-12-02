//! Property-style round trips for table backup/restore: seeded random tables with Arabic text, binary blobs,
//! integers at the edge of f64 precision and rows of several megabytes. Failures replay from the seed.
mod common {
    pub mod torn;
}
use common::torn::*;
use reev_data::backup;
use rusqlite::{params, Connection};

type Row = (i64, Option<String>, Option<Vec<u8>>, Option<f64>, Option<i64>);

fn fill(c: &Connection, r: &mut Rng, rows: usize, big: bool) {
    c.execute_batch("CREATE TABLE IF NOT EXISTS t(id INTEGER PRIMARY KEY, txt TEXT, blob BLOB, real REAL, big INTEGER)").unwrap();
    for i in 0..rows {
        let txt = match r.below(6) {
            0 => None,
            _ => Some(random_text(r, 0, if big && i == 0 { 1_500_000 } else { 200 })),
        };
        let blob = match r.below(5) {
            0 => None,
            _ => {
                let n = if big && i == 1 { 3_000_000 } else { r.below(300) as usize };
                Some(random_bytes(r, n))
            }
        };
        let real = match r.below(4) {
            0 => None,
            1 => Some(0.1 + r.below(1000) as f64),
            2 => Some(-1e-300),
            _ => Some(1.7976931348623157e308),
        };
        let bigint = match r.below(4) {
            0 => None,
            1 => Some(i64::MAX - r.below(10) as i64),
            2 => Some(i64::MIN + r.below(10) as i64),
            _ => Some((1i64 << 53) + 1 + r.below(5) as i64),
        };
        c.execute("INSERT INTO t(id,txt,blob,real,big) VALUES(?,?,?,?,?)", params![i as i64, txt, blob, real, bigint]).unwrap();
    }
}

fn dump(c: &Connection) -> Vec<Row> {
    let mut st = c.prepare("SELECT id, CAST(txt AS BLOB), blob, real, big FROM t ORDER BY id").unwrap();
    let rows = st
        .query_map([], |r| {
            let t: Option<Vec<u8>> = r.get(1)?;
            Ok((r.get(0)?, t.map(|b| String::from_utf8(b).unwrap()), r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap();
    rows.map(|x| x.unwrap()).collect()
}

#[test]
fn random_tables_survive_backup_mutate_restore() {
    for seed in 1..=25u64 {
        let d = tempfile::tempdir().unwrap();
        let mut r = Rng(seed * 7919);
        let mut c = Connection::open_in_memory().unwrap();
        let rows = 1 + r.below(60) as usize;
        fill(&c, &mut r, rows, false);
        let before = dump(&c);
        let o = backup::create(&c, &["t"], "db", None, &["m1"], &[d.path().to_path_buf()], "rt", 1000 + seed as i64).unwrap();
        let dir = o.path.expect("backup written");
        // damage the live table in several ways, then restore
        c.execute("DELETE FROM t WHERE id % 2 = 0", []).unwrap();
        c.execute("UPDATE t SET txt = 'changed'", []).unwrap();
        c.execute("INSERT INTO t(id,txt) VALUES(99999,'extra')", []).unwrap();
        backup::restore(&mut c, &dir).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        assert_eq!(dump(&c), before, "seed {seed}");
    }
}

#[test]
fn multi_megabyte_rows_round_trip() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rng(42);
    let mut c = Connection::open_in_memory().unwrap();
    fill(&c, &mut r, 6, true);
    let before = dump(&c);
    assert!(before[0].1.as_ref().map(|t| t.len() > 1_000_000).unwrap_or(true));
    let o = backup::create(&c, &["t"], "db", None, &["m1"], &[d.path().to_path_buf()], "big", 5).unwrap();
    c.execute("DELETE FROM t", []).unwrap();
    backup::restore(&mut c, &o.path.unwrap()).unwrap();
    assert_eq!(dump(&c), before);
}

#[test]
fn a_flipped_byte_in_the_backup_is_rejected_not_restored() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Rng(9);
    let c = Connection::open_in_memory().unwrap();
    fill(&c, &mut r, 30, false);
    let before = dump(&c);
    let o = backup::create(&c, &["t"], "db", None, &["m1"], &[d.path().to_path_buf()], "bad", 7).unwrap();
    let dir = o.path.unwrap();
    let (mut rejected, mut identical) = (0, 0);
    for seed in 1..=30u64 {
        let copy = d.path().join(format!("copy{seed}"));
        std::fs::create_dir_all(&copy).unwrap();
        for f in ["tables.sqlite", "backup.json"] {
            std::fs::copy(dir.join(f), copy.join(f)).unwrap();
        }
        flip_bytes(&copy.join("tables.sqlite"), seed * 53, 1, false);
        let mut live = Connection::open_in_memory().unwrap();
        fill(&live, &mut Rng(9), 30, false); // same content as the original
        live.execute("UPDATE t SET txt='live'", []).unwrap();
        match backup::restore(&mut live, &copy) {
            Err(_) => {
                rejected += 1;
                // a rejected restore must leave the live data exactly as it was
                assert!(dump(&live).iter().all(|row| row.1.as_deref() == Some("live") || row.1.is_none()), "seed {seed}: live data touched by failed restore");
            }
            Ok(()) => {
                // accepted: the restored data must be exactly the original (the flip hit unused space)
                assert_eq!(dump(&live), before, "seed {seed}: corrupt backup accepted with different data");
                identical += 1;
            }
        }
    }
    eprintln!("backup flips: rejected {rejected}, accepted-and-identical {identical}");
}
