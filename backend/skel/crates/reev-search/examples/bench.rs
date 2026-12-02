use reev_search::*;
use std::time::Instant;
fn main() {
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let d = std::env::temp_dir().join("bench-search.sqlite");
    let _ = std::fs::remove_file(&d);
    let mut ix = SemanticIndex::open(&d).unwrap();
    let words = ["session", "store", "list", "color", "blend", "render", "parse", "token", "index", "query", "socket", "frame", "topic", "delta", "merge", "cache", "thread", "async", "buffer", "writer", "reader", "config", "route", "model"];
    let mut seed = 12345u64;
    let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
    let t = Instant::now();
    let per = 500;
    for s in 0..(n / per) {
        let chunks: Vec<(usize, String)> = (0..per).map(|i| {
            let txt = (0..30).map(|_| words[(rnd() % words.len() as u64) as usize].to_string() + &format!("{}", rnd() % 997)).collect::<Vec<_>>().join(" ");
            (i + 1, txt)
        }).collect();
        ix.upsert_source("code", &format!("f{s}"), &chunks).unwrap();
    }
    println!("index {} chunks: {:?}", ix.len().unwrap(), t.elapsed());
    let rss = || std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmRSS")).unwrap().to_string();
    let qs: Vec<String> = (0..20).map(|_| format!("{}{} {}{} {}{}", words[(rnd() % 24) as usize], rnd() % 997, words[(rnd() % 24) as usize], rnd() % 997, words[(rnd() % 24) as usize], rnd() % 997)).collect();
    let t = Instant::now();
    ix.search(&qs[0], None, 10, 0.0).unwrap();
    println!("first pruned search (builds sketch cache): {:?}", t.elapsed());
    let t = Instant::now();
    let mut fast = vec![];
    for q in &qs { fast.push(ix.search(q, None, 10, 0.0).unwrap()); }
    println!("pruned avg: {:?}  | {}", t.elapsed() / 20, rss());
    let t = Instant::now();
    let mut rec = 0.0;
    for (q, f) in qs.iter().zip(&fast) {
        let e = ix.search_exact(q, None, 10, 0.0).unwrap();
        rec += e.iter().filter(|h| f.iter().any(|x| x.source_id == h.source_id && x.ord == h.ord)).count() as f32 / 10.0;
    }
    println!("exact avg: {:?}  recall@10 of pruned: {:.3}", t.elapsed() / 20, rec / 20.0);
    println!("db size: {} MB", std::fs::metadata(&d).unwrap().len() / 1_000_000);
}
