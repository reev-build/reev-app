//! FTS scale bench with synthetic Arabic text (Zipf-like word frequencies, tashkeel on part of the words).
//!   cargo run --release -p reev-fts --example bench_1m -- load  <db> <total_rows>   (resumable: continues from the row count)
//!   cargo run --release -p reev-fts --example bench_1m -- query <db>
use reev_fts::{FtsIndex, MessageRec, Rank, SearchOptions};
use std::path::Path;
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}
const LETTERS: [char; 28] = ['ا', 'ب', 'ت', 'ث', 'ج', 'ح', 'خ', 'د', 'ذ', 'ر', 'ز', 'س', 'ش', 'ص', 'ض', 'ط', 'ظ', 'ع', 'غ', 'ف', 'ق', 'ك', 'ل', 'م', 'ن', 'ه', 'و', 'ي'];
const MARKS: [char; 4] = ['\u{064E}', '\u{064F}', '\u{0650}', '\u{0651}'];

fn vocab(n: usize) -> Vec<String> {
    let mut r = Rng(0x9E3779B97F4A7C15);
    (0..n)
        .map(|i| {
            let len = 2 + (r.next() % 6) as usize;
            let mut w = String::new();
            for k in 0..len {
                w.push(LETTERS[(r.next() % 28) as usize]);
                if i % 3 == 0 && k % 2 == 0 {
                    w.push(MARKS[(r.next() % 4) as usize]);
                }
            }
            w
        })
        .collect()
}
fn zipf(r: &mut Rng, n: usize) -> usize {
    // index ~ n^u - 1 gives a heavy head
    let u = (r.next() % 1_000_000) as f64 / 1_000_000.0;
    ((n as f64).powf(u) as usize).saturating_sub(1).min(n - 1)
}
fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f64 * p) as usize]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let words = vocab(20_000);
    match a[1].as_str() {
        "load" => {
            let total: usize = a[3].parse().unwrap();
            let mut ix = FtsIndex::open(Path::new(&a[2])).unwrap();
            let start = ix.message_count().unwrap() as usize;
            let mut r = Rng(0x1234_5678_9ABC_DEF1 ^ start as u64);
            let t = Instant::now();
            let mut i = start;
            while i < total {
                let end = (i + 5000).min(total);
                let batch: Vec<MessageRec> = (i..end)
                    .map(|k| {
                        let nw = 6 + (r.next() % 10) as usize;
                        let text: Vec<&str> = (0..nw).map(|_| words[zipf(&mut r, words.len())].as_str()).collect();
                        MessageRec { message_id: format!("m{k}"), session_id: format!("s{}", k / 40), seq: (k % 40) as i64, role: if k % 2 == 0 { "user" } else { "assistant" }.into(), ts: k as i64, text: text.join(" ") }
                    })
                    .collect();
                ix.upsert_messages(&batch).unwrap();
                i = end;
                if t.elapsed().as_secs() > 95 {
                    break;
                }
            }
            println!("loaded rows {start} -> {i} in {:.1}s ({:.0} rows/s)", t.elapsed().as_secs_f64(), (i - start) as f64 / t.elapsed().as_secs_f64());
            if i >= total {
                let t = Instant::now();
                ix.optimize().unwrap();
                println!("optimize {:.1}s", t.elapsed().as_secs_f64());
                let t = Instant::now();
                ix.maintenance().unwrap();
                println!("maintenance (optimize+checkpoint) {:.1}s", t.elapsed().as_secs_f64());
            }
            println!("db size {:.0} MB", std::fs::metadata(&a[2]).unwrap().len() as f64 / 1e6);
        }
        _ => {
            let t = Instant::now();
            let ix = FtsIndex::open(Path::new(&a[2])).unwrap();
            println!("open {:.1} ms, rows {}", t.elapsed().as_secs_f64() * 1e3, ix.message_count().unwrap());
            let w = |i: usize| words[i].clone();
            let strip = |s: &str| s.chars().filter(|c| !MARKS.contains(c)).collect::<String>();
            let marked = words.iter().position(|x| x.chars().any(|c| MARKS.contains(&c))).unwrap();
            let cases: Vec<(String, String, SearchOptions)> = vec![
                ("most common word".into(), w(0), SearchOptions::default()),
                ("common word (rank 50)".into(), w(50), SearchOptions::default()),
                ("mid word (rank 2000)".into(), w(2000), SearchOptions::default()),
                ("rare word (rank 19000)".into(), w(19_000), SearchOptions::default()),
                ("two common words (AND)".into(), format!("{} {}", w(1), w(2)), SearchOptions::default()),
                ("three words (AND)".into(), format!("{} {} {}", w(3), w(40), w(300)), SearchOptions::default()),
                ("2-letter prefix".into(), strip(&w(5)).chars().take(2).collect(), SearchOptions::default()),
                ("3-letter prefix".into(), strip(&w(5)).chars().take(3).collect(), SearchOptions::default()),
                ("query without tashkeel (marked word)".into(), strip(&w(marked)), SearchOptions::default()),
                ("query with tashkeel (marked word)".into(), w(marked), SearchOptions::default()),
                ("common word, one session".into(), w(0), SearchOptions { session_id: Some("s500".into()), ..Default::default() }),
                ("common word, role filter".into(), w(0), SearchOptions { role: Some("user".into()), ..Default::default() }),
                ("common word, ts range".into(), w(0), SearchOptions { since: Some(400_000), until: Some(450_000), ..Default::default() }),
                ("common word, best per session".into(), w(0), SearchOptions { best_per_session: true, ..Default::default() }),
                ("common word, page 50 (offset 1000)".into(), w(0), SearchOptions { offset: 1000, ..Default::default() }),
                ("RECENT: most common word".into(), w(0), SearchOptions { rank: Rank::Recent, ..Default::default() }),
                ("RECENT: two common words".into(), format!("{} {}", w(1), w(2)), SearchOptions { rank: Rank::Recent, ..Default::default() }),
                ("RECENT: 2-letter prefix".into(), strip(&w(5)).chars().take(2).collect(), SearchOptions { rank: Rank::Recent, ..Default::default() }),
                ("RECENT: common word, role filter".into(), w(0), SearchOptions { rank: Rank::Recent, role: Some("user".into()), ..Default::default() }),
                ("RECENT: common word, best per session".into(), w(0), SearchOptions { rank: Rank::Recent, best_per_session: true, ..Default::default() }),
                ("CAP 20000: most common word".into(), w(0), SearchOptions { scan_cap: Some(20_000), ..Default::default() }),
                ("CAP 20000: two common words".into(), format!("{} {}", w(1), w(2)), SearchOptions { scan_cap: Some(20_000), ..Default::default() }),
                ("CAP 20000: 2-letter prefix".into(), strip(&w(5)).chars().take(2).collect(), SearchOptions { scan_cap: Some(20_000), ..Default::default() }),
                ("CAP 5000: most common word".into(), w(0), SearchOptions { scan_cap: Some(5_000), ..Default::default() }),
            ];
            println!("{:<42} {:>8} {:>8} {:>8} {:>8}  hits", "case (20 runs)", "first", "p50", "p95", "max");
            for (name, q, o) in cases {
                let mut ms = vec![];
                let mut hits = 0;
                for _ in 0..20 {
                    let t = Instant::now();
                    hits = ix.search(&q, &o).unwrap().len();
                    ms.push(t.elapsed().as_secs_f64() * 1e3);
                }
                let first = ms[0];
                println!("{:<42} {:>8.1} {:>8.1} {:>8.1} {:>8.1}  {}", name, first, pct(&mut ms.clone(), 0.5), pct(&mut ms.clone(), 0.95), pct(&mut ms, 1.0), hits);
            }
            for (name, q) in [("ADAPTIVE cap 20000: most common word", w(0)), ("ADAPTIVE cap 20000: selective word", w(2000))] {
                let mut ms = vec![];
                let mut deg = false;
                for _ in 0..20 {
                    let t = Instant::now();
                    deg = ix.search_adaptive(&q, &SearchOptions::default(), 20_000).unwrap().1;
                    ms.push(t.elapsed().as_secs_f64() * 1e3);
                }
                let f0 = ms[0];
                println!("{:<42} {:>8.1} {:>8.1} {:>8.1} {:>8.1}  degraded={}", name, f0, pct(&mut ms.clone(), 0.5), pct(&mut ms.clone(), 0.95), pct(&mut ms, 1.0), deg);
            }
            let mut ms = vec![];
            for i in 0..20 {
                let t = Instant::now();
                let _ = ix.search_sessions(&w(10 + i), 20).unwrap();
                ms.push(t.elapsed().as_secs_f64() * 1e3);
            }
            let f0 = ms[0];
            println!("{:<42} {:>8.1} {:>8.1} {:>8.1} {:>8.1}", "search_sessions (titles)", f0, pct(&mut ms.clone(), 0.5), pct(&mut ms.clone(), 0.95), pct(&mut ms, 1.0));
            let mut ms = vec![];
            for i in 0..20 {
                let t = Instant::now();
                let _ = ix.find_in_session(&format!("s{}", i * 1000), &w(0), 50).unwrap();
                ms.push(t.elapsed().as_secs_f64() * 1e3);
            }
            let f0 = ms[0];
            println!("{:<42} {:>8.1} {:>8.1} {:>8.1} {:>8.1}", "find_in_session (40 msgs)", f0, pct(&mut ms.clone(), 0.5), pct(&mut ms.clone(), 0.95), pct(&mut ms, 1.0));
            let t = Instant::now();
            ix.deep_check().unwrap();
            println!("deep_check {:.1} s", t.elapsed().as_secs_f64());
        }
    }
}
