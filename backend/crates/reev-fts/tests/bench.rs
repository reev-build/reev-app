//! Data-layer performance bench: insert / search / snapshot at scale, with latency percentiles and a
//! memory ceiling. Host-only numbers (this machine, release build); phones will be slower. Ignored by
//! default: run `cargo test -p reev-fts --release --test bench -- --ignored --nocapture`.
//! Knobs: REEV_BENCH_ROWS (default 100000, try 1000000), REEV_BENCH_SNAP_ENTRIES (default 100000),
//! REEV_BENCH_OUT (write the Markdown report to a file).
use reev_fts::{FtsIndex, MessageRec, Rank, SearchOptions};
use std::time::Instant;

fn rows() -> usize {
    std::env::var("REEV_BENCH_ROWS").ok().and_then(|v| v.parse().ok()).unwrap_or(100_000)
}
fn snap_entries() -> usize {
    std::env::var("REEV_BENCH_SNAP_ENTRIES").ok().and_then(|v| v.parse().ok()).unwrap_or(100_000)
}

/// Peak resident memory of this process, bytes (Linux VmHWM).
fn peak_rss() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/status") else { return 0 };
    s.lines().find(|l| l.starts_with("VmHWM")).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) * 1024
}

fn text(i: usize) -> String {
    // realistic mix: Arabic with diacritics and spelling variants plus a Latin token and a rare id
    match i % 4 {
        0 => format!("السَّلامُ عليكم، راجعت الاختبار رقم {i} وكل حاجة سليمة والتشغيل تمام، commit id rarex{i}"),
        1 => format!("أحمد كتب الدالة الجديدة ورفعها على المستودع، الإصدار {i} جاهز للنشر deploy now"),
        2 => format!("فشل الاختبار بعد تحديث المكتبة، الخطأ في السطر {i}، لازم نراجع الكود rarey{i}"),
        _ => format!("ملف الإعدادات اتغير في الجلسة دي، القيمة الجديدة {i}، بالكتاب كل الشرح المطلوب"),
    }
}

fn pct(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() { 0.0 } else { v[((v.len() as f64 - 1.0) * q) as usize] }
}

fn mb(b: u64) -> String {
    format!("{:.1} MiB", b as f64 / 1048576.0)
}

struct Out(String);
impl Out {
    fn line(&mut self, s: impl AsRef<str>) {
        println!("{}", s.as_ref());
        self.0.push_str(s.as_ref());
        self.0.push('\n');
    }
    fn save(self) {
        if let Ok(p) = std::env::var("REEV_BENCH_OUT") {
            std::fs::write(p, self.0).unwrap();
        }
    }
}

/// A fixed database path for split load/measure runs (REEV_BENCH_DB); the load phase writes
/// `<db>.loaded` when done, and a measure run with the marker present skips loading.
fn bench_db(default_name: &str) -> (Option<tempfile::TempDir>, std::path::PathBuf) {
    match std::env::var("REEV_BENCH_DB") {
        Ok(v) => (None, std::path::PathBuf::from(v)),
        Err(_) => {
            let d = tempfile::tempdir().unwrap();
            let p = d.path().join(default_name);
            (Some(d), p)
        }
    }
}

#[test]
#[ignore = "bench: run explicitly in release mode"]
fn insert_and_search_at_scale() {
    let n = rows();
    let (_guard, p) = bench_db("bench.sqlite");
    let marker = p.with_extension("loaded");
    let mut ix = FtsIndex::open(&p).unwrap();
    let mut o = Out(String::new());
    o.line(format!("# Bench: fts insert/search, {n} rows (host-only, release build)\n"));

    if marker.exists() {
        o.line(format!("| insert {n} messages | skipped (loaded earlier: REEV_BENCH_DB) | |"));
    } else {
        let t0 = Instant::now();
        let chunk = 1000;
        for c in 0..(n / chunk) {
            let ms: Vec<MessageRec> = (0..chunk)
                .map(|j| {
                    let i = c * chunk + j;
                    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 200), seq: i as i64, role: "user".into(), ts: i as i64, text: text(i) }
                })
                .collect();
            ix.upsert_messages(&ms).unwrap();
        }
        let ins = t0.elapsed().as_secs_f64();
        o.line(format!("| insert {n} messages | {ins:.2} s | {:.0} msg/s |", n as f64 / ins));

        let t0 = Instant::now();
        ix.maintenance().unwrap();
        o.line(format!("| optimize + WAL truncate | {:.2} s | |", t0.elapsed().as_secs_f64()));
        std::fs::write(&marker, b"ok").unwrap();
    }
    let file = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
    o.line(format!("| index file size | {} | {} B/msg |", mb(file), file / n.max(1) as u64));

    // latency over a query mix; fewer iterations at larger scales to keep the bench bounded
    let iters = (200 * 100_000 / n).max(20);
    let queries: Vec<(&str, String)> = vec![
        ("common Arabic word", "الاختبار".into()),
        ("rare token", format!("rarex{}", n / 2)),
        ("multi-word", "فشل الاختبار".into()),
        ("alef variant", "أحمد".into()),
        ("latin", "deploy".into()),
        ("prefix (search-as-you-type)", "الاخت".into()),
    ];
    o.line("\n| query | p50 ms | p95 ms | hits |");
    o.line("|---|---|---|---|");
    for (label, q) in &queries {
        let mut lat = vec![];
        let mut hits = 0;
        for _ in 0..iters {
            let t = Instant::now();
            let r = ix.search(q, &SearchOptions { limit: 20, ..Default::default() }).unwrap();
            lat.push(t.elapsed().as_secs_f64() * 1000.0);
            hits = r.len();
        }
        o.line(format!("| {label} (`{q}`) | {:.2} | {:.2} | {hits} |", pct(lat.clone(), 0.5), pct(lat, 0.95)));
    }
    // adaptive search (what the hub calls) and recent-rank
    let mut lat = vec![];
    for _ in 0..iters {
        let t = Instant::now();
        ix.search_adaptive("الاختبار", &SearchOptions::default(), 20_000).unwrap();
        lat.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    o.line(format!("| adaptive common-word | {:.2} | {:.2} | |", pct(lat.clone(), 0.5), pct(lat, 0.95)));
    let mut lat = vec![];
    for _ in 0..iters {
        let t = Instant::now();
        ix.search("الاختبار", &SearchOptions { rank: Rank::Recent, limit: 20, ..Default::default() }).unwrap();
        lat.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    o.line(format!("| recent-rank common-word | {:.2} | {:.2} | |", pct(lat.clone(), 0.5), pct(lat, 0.95)));
    o.line(format!("\nPeak RSS: {}", mb(peak_rss())));
    o.save();
}

#[test]
#[ignore = "bench: run explicitly in release mode"]
fn snapshot_store_at_scale() {
    use reev_snapshots::{Config, SnapshotRequest, SnapshotStore};
    use std::path::PathBuf;
    let total = snap_entries();
    let files_per_turn = 50;
    let turns = (total / files_per_turn).max(1);
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    // workspace files on disk (reused across turns; content changes each turn)
    let paths: Vec<PathBuf> = (0..files_per_turn).map(|f| PathBuf::from(format!("src/f{f}.txt"))).collect();
    for p in &paths {
        std::fs::create_dir_all(ws.join(p.parent().unwrap())).unwrap();
        std::fs::write(ws.join(p), b"seed".repeat(100)).unwrap();
    }
    let store_dir = std::env::var("REEV_BENCH_SNAP_DIR").map(std::path::PathBuf::from).unwrap_or_else(|_| d.path().join("store"));
    let marker = store_dir.with_extension("loaded");
    let mut st = SnapshotStore::open(&store_dir, Config::default()).unwrap();
    let mut o = Out(String::new());
    o.line(format!("# Bench: snapshot store, {turns} turns x {files_per_turn} files = {} entries (host-only, release build)\n", turns * files_per_turn));

    if marker.exists() {
        o.line(format!("| snapshot {turns} turns ({files_per_turn} files each) | skipped (loaded earlier: REEV_BENCH_SNAP_DIR) | |"));
    } else {
        let t0 = Instant::now();
        for t in 0..turns {
            for p in &paths {
                std::fs::write(ws.join(p), format!("turn {t} ").repeat(200)).unwrap();
            }
            st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: &format!("t{t}"), workspace_root: &ws, paths: &paths, label: None }).unwrap();
        }
        let el = t0.elapsed().as_secs_f64();
        o.line(format!("| snapshot {turns} turns ({files_per_turn} files each) | {el:.2} s | {:.1} turns/s |", turns as f64 / el));
        std::fs::write(&marker, b"ok").unwrap();
    }
    let store_bytes: u64 = walk(&store_dir);
    o.line(format!("| store size | {} | |", mb(store_bytes)));

    let t0 = Instant::now();
    let l = st.list(&Default::default()).unwrap();
    o.line(format!("| list {} snapshots | {:.3} s | |", l.len(), t0.elapsed().as_secs_f64()));

    let t0 = Instant::now();
    st.prune().unwrap();
    o.line(format!("| prune (retention noop) | {:.3} s | |", t0.elapsed().as_secs_f64()));
    o.line(format!("\nPeak RSS: {}", mb(peak_rss())));
    o.save();
}

fn walk(dir: &std::path::Path) -> u64 {
    let mut sum = 0;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                sum += walk(&p);
            } else {
                sum += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    sum
}
