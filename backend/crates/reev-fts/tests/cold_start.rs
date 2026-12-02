//! Cold-start and compaction-cost measurements for the paper (host-only).
//! Ignored by default:
//!   cargo test -p reev-fts --release --test cold_start -- --ignored --nocapture
//! Knobs: REEV_COLD_DIR (durable dir so the expensive 1M build is done once;
//! default a tempdir).
use reev_data::recall::{RecallLimits, RecallStore};
use reev_fts::{FtsIndex, MessageRec, Rank, SearchOptions};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn peak_rss() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/status") else { return 0 };
    s.lines().find(|l| l.starts_with("VmHWM")).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) * 1024
}
fn mb(b: u64) -> String {
    format!("{:.1}", b as f64 / 1048576.0)
}

fn text(i: usize) -> String {
    match i % 4 {
        0 => format!("السَّلامُ عليكم، راجعت الاختبار رقم {i} وكل حاجة سليمة والتشغيل تمام، commit id rarex{i}"),
        1 => format!("أحمد كتب الدالة الجديدة ورفعها على المستودع، الإصدار {i} جاهز للنشر deploy now"),
        2 => format!("فشل الاختبار بعد تحديث المكتبة، الخطأ في السطر {i}، لازم نراجع الكود rarey{i}"),
        _ => format!("ملف الإعدادات اتغير في الجلسة دي، القيمة الجديدة {i}، بالكتاب كل الشرح المطلوب"),
    }
}

fn base() -> PathBuf {
    std::env::var("REEV_COLD_DIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join("reev-cold-bench"))
}

/// Build (once) and checkpoint the fts db with `rows` messages; return its path.
fn fts_db(rows: usize) -> PathBuf {
    let dir = base().join(format!("fts-{rows}"));
    let db = dir.join("fts.sqlite");
    if db.exists() {
        return db;
    }
    // Build under a temp name and rename, so an interrupted run is not mistaken for a built db.
    std::fs::create_dir_all(&dir).unwrap();
    let tmp = dir.join("fts.building.sqlite");
    let _ = std::fs::remove_file(&tmp);
    let mut ix = FtsIndex::open(&tmp).unwrap();
    ix.upsert_session(&reev_fts::SessionRec { session_id: "s1".into(), title: "bench".into(), project: None, updated_at: 1 }).unwrap();
    let t = Instant::now();
    let mut batch = Vec::with_capacity(2000);
    for i in 0..rows {
        batch.push(MessageRec {
            message_id: format!("m{i}"),
            session_id: "s1".into(),
            seq: i as i64,
            role: if i % 2 == 0 { "user" } else { "assistant" }.into(),
            ts: i as i64,
            text: text(i),
        });
        if batch.len() == 2000 {
            ix.upsert_messages(&batch).unwrap();
            batch.clear();
        }
    }
    if !batch.is_empty() {
        ix.upsert_messages(&batch).unwrap();
    }
    eprintln!("build fts {rows}: {:.1}s", t.elapsed().as_secs_f64());
    drop(ix); // close checkpoints the WAL
    std::fs::rename(&tmp, &db).unwrap();
    db
}

fn recall_db() -> PathBuf {
    let dir = base().join("recall");
    let db = dir.join("recall.sqlite");
    if db.exists() {
        return db;
    }
    std::fs::create_dir_all(&dir).unwrap();
    let rc = RecallStore::open(&db, RecallLimits::default()).unwrap();
    for i in 0..2000 {
        rc.put("s1", &format!("s1/{i}"), &"x".repeat(400)).unwrap();
    }
    drop(rc);
    db
}

fn search_opts() -> SearchOptions {
    SearchOptions { limit: 20, prefix_last: false, rank: Rank::Relevance, scan_cap: Some(2000), ..SearchOptions::default() }
}

fn measure_fts(rows: usize) {
    let db = fts_db(rows);
    let size = std::fs::metadata(&db).unwrap().len();

    // plain open (migration check only), then first queries
    let t = Instant::now();
    let ix = FtsIndex::open(&db).unwrap();
    let open_plain = t.elapsed();
    let t = Instant::now();
    ix.search("rarex12345", &search_opts()).unwrap();
    let first_rare = t.elapsed();
    let t = Instant::now();
    ix.search("الاختبار", &search_opts()).unwrap();
    let first_common = t.elapsed();
    drop(ix);

    // realistic start path: open_recovering runs quick_check over the whole file
    let rss0 = peak_rss();
    let t = Instant::now();
    let (ix, rec) = FtsIndex::open_recovering(&db).unwrap();
    let open_rec = t.elapsed();
    assert_eq!(rec.action, reev_fts::durability::RecoveryAction::None);
    let t = Instant::now();
    ix.search("rarex12345", &search_opts()).unwrap();
    let first_after_rec = t.elapsed();
    drop(ix);

    // compaction: time and peak-RSS delta
    let mut ix = FtsIndex::open(&db).unwrap();
    let rss_before = peak_rss();
    let t = Instant::now();
    let rep = ix.compact(None, &reev_data::compact::CompactPolicy::default()).unwrap();
    let compact_t = t.elapsed();
    let rss_after = peak_rss();
    let size_after = std::fs::metadata(&db).unwrap().len();
    drop(ix);

    eprintln!(
        "FTS rows={rows} file={}MiB->{after}MiB open={:.0}ms open_recovering={:.0}ms first_rare={:.1}ms first_common={:.1}ms first_after_recovery={:.1}ms compact={:.0}ms(vacuum {:?}) rss_base={}MiB rss_compact_peak={}MiB",
        size / 1048576, open_plain.as_secs_f64() * 1e3, open_rec.as_secs_f64() * 1e3,
        first_rare.as_secs_f64() * 1e3, first_common.as_secs_f64() * 1e3, first_after_rec.as_secs_f64() * 1e3,
        compact_t.as_secs_f64() * 1e3, rep.vacuumed, mb(rss_before), mb(rss_after),
        after = size_after / 1048576
    );
    let _ = rss0;
}

#[test]
#[ignore]
fn cold_start_100k() {
    measure_fts(100_000);
}

#[test]
#[ignore]
fn cold_start_1m() {
    measure_fts(1_000_000);
}

#[test]
#[ignore]
fn cold_start_recall_at_cap() {
    let db = recall_db();
    let t = Instant::now();
    let (rc, replaced) = RecallStore::open_recovering(&db, RecallLimits::default()).unwrap();
    let open_rec = t.elapsed();
    assert!(!replaced);
    let t = Instant::now();
    rc.get("s1", "s1/1999").unwrap();
    let first_get = t.elapsed();
    eprintln!(
        "RECALL entries=2000 open_recovering={:.1}ms first_get={:.2}ms",
        open_rec.as_secs_f64() * 1e3,
        first_get.as_secs_f64() * 1e3
    );
}

/// Compaction peak memory on the 1M fts db, isolated (run alone).
#[test]
#[ignore]
fn compact_memory_1m() {
    let db = fts_db(1_000_000);
    // Make compaction real: delete 30% of rows so VACUUM has pages to reclaim.
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        // remove from the FTS index too so whole index pages become free
        // (msg_fts.rowid is the messages rowid)
        c.execute_batch(
            "DELETE FROM msg_fts WHERE rowid >= 300001 AND rowid <= 600000;
             DELETE FROM messages WHERE seq >= 300000 AND seq < 600000;",
        )
        .unwrap();
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    }
    let rss_before = peak_rss();
    let mut ix = FtsIndex::open(&db).unwrap();
    let t = Instant::now();
    let rep = ix.compact(None, &reev_data::compact::CompactPolicy::default()).unwrap();
    eprintln!("compact report: {rep:?}");
    let dt = t.elapsed();
    let rss_after = peak_rss();
    eprintln!(
        "COMPACT 1M: {:.0}ms peak-rss {}MiB (baseline {}MiB)",
        dt.as_secs_f64() * 1e3,
        mb(rss_after),
        mb(rss_before)
    );
}

#[allow(dead_code)]
fn _p(_: &Path) {}

/// Side-by-side: what open_recovering spends, split into its parts, on the 1M
/// corpus. Settles the per-MiB figure for the paper.
#[test]
#[ignore]
fn timing_breakdown_1m() {
    let db = fts_db(1_000_000);
    let size_mib = std::fs::metadata(&db).unwrap().len() / 1048576;
    let rows: i64 = rusqlite::Connection::open(&db).unwrap().query_row("SELECT count(*) FROM messages", [], |r| r.get(0)).unwrap();

    let t = Instant::now();
    let ix = FtsIndex::open(&db).unwrap();
    let open_ms = t.elapsed().as_secs_f64() * 1e3;

    let c = rusqlite::Connection::open(&db).unwrap();
    let t = Instant::now();
    let r: Vec<String> = c.prepare("PRAGMA quick_check").unwrap().query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
    let qc_ms = t.elapsed().as_secs_f64() * 1e3;
    assert_eq!(r, ["ok"]);
    drop(c);

    let t = Instant::now();
    ix.deep_check().unwrap(); // quick_check + FTS integrity + per-row checksums
    let deep_ms = t.elapsed().as_secs_f64() * 1e3;
    drop(ix);

    let t = Instant::now();
    let (ix, rec) = FtsIndex::open_recovering(&db).unwrap(); // first start: no stamp -> full check
    let rec_full_ms = t.elapsed().as_secs_f64() * 1e3;
    assert_eq!(rec.action, reev_fts::durability::RecoveryAction::None);
    drop(ix); // clean close
    let t = Instant::now();
    let (ix, rec) = FtsIndex::open_recovering(&db).unwrap(); // clean restart: skips the full check
    let rec_skip_ms = t.elapsed().as_secs_f64() * 1e3;
    assert_eq!(rec.action, reev_fts::durability::RecoveryAction::None);
    drop(ix);

    eprintln!(
        "BREAKDOWN 1M: rows={rows} file={size_mib}MiB open={open_ms:.0}ms quick_check={qc_ms:.0}ms deep_check={deep_ms:.0}ms open_recovering_full={rec_full_ms:.0}ms open_recovering_skip={rec_skip_ms:.0}ms | per-MiB: quick_check={:.1} deep={:.1} rec_full={:.1}",
        qc_ms / size_mib as f64, deep_ms / size_mib as f64, rec_full_ms / size_mib as f64
    );
}
