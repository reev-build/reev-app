//! CI latency regression gate for FTS queries (relative budgets).
//!
//! Absolute millisecond budgets flake across CI hosts, so every budget here is
//! RELATIVE to a calibration measured in the same process: the p95 of a full
//! table scan (`SELECT sum(length(text)) FROM messages`). A query whose plan
//! regresses (index no longer used, unbounded ranking) stops beating that
//! scan long before it trips an absolute number on any machine.
//!
//! Budgets (proposals, set from docs/perf-bench.md host runs):
//!   - rare-term MATCH:            p95 <= 1.0 x scan p95  (indexed lookup beats a full scan)
//!   - common-term MATCH (capped): p95 <= 2.0 x scan p95
//!   - prefix MATCH:               p95 <= 2.0 x scan p95
//!   - absolute guard:             every p95 < 750 ms (catches degenerate blowups)
//!
//! Runs in the normal suite (not ignored): ~30k rows, a few seconds.

use reev_fts::{FtsIndex, MessageRec, Rank, SearchOptions};
use std::time::Instant;

const SESSIONS: usize = 50;
const ROWS: usize = 30_000;
const VOCAB: usize = 500;
const ITERS: usize = 60;

/// Deterministic xorshift so CI runs are reproducible.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn word(i: u64) -> String {
    format!("w{i}")
}

fn build() -> (tempfile::TempDir, std::path::PathBuf, FtsIndex) {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("fts.sqlite");
    let mut ix = FtsIndex::open(&path).unwrap();
    let mut rng = Rng(0x9E3779B97F4A7C15);
    for s in 0..SESSIONS {
        ix.upsert_session(&reev_fts::SessionRec {
            session_id: format!("s{s}"),
            title: format!("session {s}"),
            project: None,
            updated_at: s as i64,
        })
        .unwrap();
    }
    let mut batch = Vec::with_capacity(2000);
    for i in 0..ROWS {
        let mut words: Vec<String> = (0..20)
            .map(|_| {
                // skewed toward low indices: w0 is a stopword, high indices are rare
                let x = rng.next() % 32;
                word((x * x) % VOCAB as u64)
            })
            .collect();
        if i % 7 == 0 && i / 7 < 40 {
            words.push(word((VOCAB - 1) as u64)); // plant the rare term ~40 times
        }
        batch.push(MessageRec {
            message_id: format!("m{i}"),
            session_id: format!("s{}", i % SESSIONS),
            seq: i as i64,
            role: if i % 2 == 0 { "user" } else { "assistant" }.into(),
            ts: i as i64,
            text: words.join(" "),
        });
        if batch.len() == 2000 {
            ix.upsert_messages(&batch).unwrap();
            batch.clear();
        }
    }
    if !batch.is_empty() {
        ix.upsert_messages(&batch).unwrap();
    }
    (d, path, ix)
}

fn p95(mut samples: Vec<u128>) -> u128 {
    samples.sort_unstable();
    samples[(samples.len() * 95 / 100).min(samples.len() - 1)]
}

fn time_queries(iters: usize, mut f: impl FnMut(usize)) -> u128 {
    let mut samples = Vec::with_capacity(iters);
    for i in 0..iters {
        let t = Instant::now();
        f(i);
        samples.push(t.elapsed().as_micros());
    }
    p95(samples)
}

fn opts(rank: Rank) -> SearchOptions {
    SearchOptions { limit: 20, prefix_last: false, rank, scan_cap: Some(2000), ..SearchOptions::default() }
}

#[test]
fn query_latency_gate() {
    let (_d, path, ix) = build();

    // Calibration: full table scan, same process and machine, through a
    // separate read connection (FtsIndex keeps its handle private).
    let scan_db = rusqlite::Connection::open(&path).unwrap();
    let scan_us = time_queries(20, |_| {
        scan_db
            .query_row("SELECT sum(length(text)) FROM messages", [], |r| r.get::<_, i64>(0))
            .unwrap();
    });
    assert!(scan_us > 0);

    let rare_us = time_queries(ITERS, |_| {
        ix.search(&word((VOCAB - 1) as u64), &opts(Rank::Relevance)).unwrap();
    });
    let common_us = time_queries(ITERS, |_| {
        ix.search(&word(0), &opts(Rank::Relevance)).unwrap();
    });
    let prefix_us = time_queries(ITERS, |i| {
        ix.search(&format!("w{}", 40 + (i % 5)), &SearchOptions { prefix_last: true, ..opts(Rank::Relevance) })
            .unwrap();
    });

    eprintln!(
        "latency gate (microseconds, p95): scan={scan_us} rare={rare_us} common={common_us} prefix={prefix_us}"
    );

    let guard_us = 750_000; // 750 ms absolute backstop
    for (name, got, budget) in [
        ("rare-term", rare_us, scan_us),
        ("common-term", common_us, 2 * scan_us),
        ("prefix", prefix_us, 2 * scan_us),
    ] {
        assert!(
            got <= budget,
            "{name} query p95 {got}us exceeds relative budget {budget}us (scan p95 {scan_us}us)"
        );
        assert!(got < guard_us, "{name} query p95 {got}us exceeds absolute guard {guard_us}us");
    }
}
