//! Cold-start / migration timing on a 50k-message index. Run: cargo run --release -p reev-fts --example coldstart
use reev_data::rust_migrations::Migrator;
use reev_fts::*;
use std::time::Instant;

fn main() {
    let dir = std::env::temp_dir().join(format!("reev-cold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("fts.sqlite");
    let n: i64 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(50_000);
    {
        let mut ix = FtsIndex::open(&p).unwrap();
        let t = Instant::now();
        for chunk in 0..(n / 1000) {
            let batch: Vec<MessageRec> = (0..1000)
                .map(|j| {
                    let i = chunk * 1000 + j;
                    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 500), seq: i, role: "user".into(), ts: i,
                        text: format!("رسالة رقم {i} عن المشروع والاختبار number{} fn main() {{ println!(\"hello {i}\"); }} فريق العمل يراجع الإعدادات ثم نختبر", i % 97) }
                })
                .collect();
            ix.upsert_messages(&batch).unwrap();
        }
        println!("load {n} msgs: {:?}", t.elapsed());
    }
    let size = |p: &std::path::Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0) as f64 / 1e6;
    println!("db size {:.1} MB", size(&p));
    let t = Instant::now();
    let ix = FtsIndex::open(&p).unwrap();
    println!("cold open, up to date (migration check + norm check): {:?} rebuilt={}", t.elapsed(), ix.rebuilt_on_open());
    drop(ix);
    // simulate v1 file -> v2 upgrade with pre-migration backup
    {
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch("drop table sync_state; delete from _reev_migrations where version=2;").unwrap();
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").ok();
    }
    let t = Instant::now();
    let ix = FtsIndex::open(&p).unwrap();
    println!("open + v1->v2 upgrade incl. VACUUM INTO backup: {:?}", t.elapsed());
    drop(ix);
    let c = rusqlite::Connection::open(&p).unwrap();
    println!("version now {}", Migrator::current(&c).unwrap());
    c.execute("UPDATE meta SET value='0' WHERE key='norm_version'", []).unwrap();
    drop(c);
    let t = Instant::now();
    let ix = FtsIndex::open(&p).unwrap();
    println!("open + full FTS rebuild after NORM_VERSION change: {:?} rebuilt={}", t.elapsed(), ix.rebuilt_on_open());
    let t = Instant::now();
    ix.integrity_check().unwrap();
    println!("integrity_check: {:?}", t.elapsed());
    let t = Instant::now();
    let h = ix.search("المشروع number5", &SearchOptions::default()).unwrap();
    println!("first query after open: {:?} ({} hits)", t.elapsed(), h.len());
    let _ = std::fs::remove_dir_all(&dir);
}
