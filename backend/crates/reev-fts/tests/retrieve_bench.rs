//! Bandwidth R&D measurements (host-only, synthetic labelled corpus).
//! Ignored by default:
//!   cargo test -p reev-fts --release --test retrieve_bench -- --ignored --nocapture
//!
//! (a) FTS-backed history retrieval vs full transcript replay: recall /
//!     precision at k and bytes on the wire.
//! (c) session export size: plain vs zstd levels, with encode time.
use reev_fts::{ExportOptions, FtsIndex, MessageRec, Rank, SearchOptions, SessionRec, RETRIEVE_HIT_OVERHEAD};
use std::time::Instant;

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
    fn pick<'a>(&mut self, v: &'a [String]) -> &'a str {
        v[(self.next() as usize) % v.len()].as_str()
    }
}

fn vocab() -> Vec<String> {
    let mut v: Vec<String> = (0..160).map(|i| format!("كلمة{i}")).collect();
    v.extend((0..40).map(|i| format!("token{i}")));
    v
}

const FILLER: usize = 10_000;
const QUERIES: usize = 20;
const RELEVANT_PER_Q: usize = 5;
const DISTRACTORS_PER_Q: usize = 50;

/// A labelled transcript: filler plus, per query, 5 messages with all three
/// query terms (relevant) and 50 with exactly one (distractors).
fn build() -> (tempfile::TempDir, FtsIndex, Vec<(Vec<String>, Vec<String>)>) {
    let d = tempfile::tempdir().unwrap();
    let mut ix = FtsIndex::open(&d.path().join("fts.sqlite")).unwrap();
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "transcript".into(), project: None, updated_at: 1 }).unwrap();
    let v = vocab();
    let mut rng = Rng(0xDEADBEEFCAFEF00D);
    let mut ms: Vec<MessageRec> = Vec::with_capacity(FILLER + QUERIES * (RELEVANT_PER_Q + DISTRACTORS_PER_Q));
    for i in 0..FILLER {
        let text: Vec<&str> = (0..15).map(|_| rng.pick(&v)).collect();
        ms.push(rec(format!("f{i}"), i as i64, text.join(" ")));
    }
    let mut labelled = vec![];
    for q in 0..QUERIES {
        let terms: Vec<String> = (0..3).map(|t| format!("استعلام{q}جزء{t}")).collect();
        let mut relevant = vec![];
        for k in 0..RELEVANT_PER_Q {
            let id = format!("q{q}r{k}");
            let text = format!("{} {} {} {}", terms[0], terms[1], terms[2], rng.pick(&v));
            relevant.push(id.clone());
            ms.push(rec(id, (FILLER + q * 100 + k) as i64, text));
        }
        for k in 0..DISTRACTORS_PER_Q {
            let t = &terms[(rng.next() as usize) % 3];
            ms.push(rec(format!("q{q}d{k}"), (FILLER + q * 100 + 10 + k) as i64, format!("{} {}", t, rng.pick(&v))));
        }
        labelled.push((terms, relevant));
    }
    ix.upsert_messages(&ms).unwrap();
    (d, ix, labelled)
}

fn rec(id: String, seq: i64, text: String) -> MessageRec {
    MessageRec { message_id: id, session_id: "s1".into(), seq, role: "user".into(), ts: seq, text }
}

#[test]
#[ignore]
fn retrieval_vs_replay() {
    let (_d, ix, labelled) = build();
    let full_bytes: u64 = {
        let c = rusqlite::Connection::open(_d.path().join("fts.sqlite")).unwrap();
        let total: i64 = c.query_row("SELECT sum(length(text)) FROM messages", [], |r| r.get(0)).unwrap();
        let n: i64 = c.query_row("SELECT count(*) FROM messages", [], |r| r.get(0)).unwrap();
        (total + n * RETRIEVE_HIT_OVERHEAD as i64) as u64
    };
    eprintln!("full replay: {} messages, {} bytes", FILLER + QUERIES * (RELEVANT_PER_Q + DISTRACTORS_PER_Q), full_bytes);
    for k in [4usize, 8, 16, 32] {
        let o = SearchOptions { limit: k, prefix_last: false, rank: Rank::Relevance, scan_cap: Some(2000), ..SearchOptions::default() };
        let mut found = 0usize;
        let mut total = 0usize;
        let mut returned = 0usize;
        let mut bytes = 0u64;
        for (terms, relevant) in &labelled {
            let rep = ix.retrieve(&terms.join(" "), &o, u64::MAX).unwrap();
            bytes += rep.bytes;
            returned += rep.hits.len();
            let ids: Vec<&str> = rep.hits.iter().map(|h| h.message_id.as_str()).collect();
            found += relevant.iter().filter(|id| ids.contains(&id.as_str())).count();
            total += relevant.len();
        }
        let recall = found as f64 / total as f64;
        let precision = found as f64 / returned.max(1) as f64;
        eprintln!(
            "k={k}: recall={recall:.2} precision@{k}={precision:.2} bytes={bytes} ({:.2}% of full replay, {:.0}x reduction)",
            bytes as f64 / full_bytes as f64 * 100.0 * QUERIES as f64, // per-query share is bytes/QUERIES vs full
            full_bytes as f64 / (bytes as f64 / QUERIES as f64)
        );
    }
}

#[test]
#[ignore]
fn export_compression() {
    let d = tempfile::tempdir().unwrap();
    let mut ix = FtsIndex::open(&d.path().join("fts.sqlite")).unwrap();
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "t".into(), project: None, updated_at: 1 }).unwrap();
    let v = vocab();
    let mut rng = Rng(7);
    let mut ms = vec![];
    for i in 0..50_000usize {
        let text: Vec<&str> = (0..15).map(|_| rng.pick(&v)).collect();
        ms.push(rec(format!("m{i}"), i as i64, text.join(" ")));
    }
    ix.upsert_messages(&ms).unwrap();
    for level in [None, Some(1), Some(3), Some(19)] {
        let f = d.path().join(format!("out-{level:?}.reevx"));
        let t = Instant::now();
        let r = ix.export_to(&f, &ExportOptions { session_ids: None, created_at: 1, compress: level, ..Default::default() }).unwrap();
        eprintln!("export level={level:?}: {} bytes in {:.1}s", r.bytes, t.elapsed().as_secs_f64());
        // verify it imports
        let mut b = FtsIndex::open(&d.path().join(format!("imp-{level:?}.sqlite"))).unwrap();
        let ri = b.import_from(&f, reev_fts::ImportMode::Merge).unwrap();
        assert_eq!(ri.messages_upserted, 50_000);
    }
}

/// (a2) Realistic baseline: the engine's windowed/cleared history (newest
/// messages up to the same byte budget) vs `build_history_context`
/// (tail + FTS retrieval) at equal budgets. Recall = share of the planted
/// facts a later turn needs that actually make it into the context.
#[test]
#[ignore]
fn windowed_baseline_vs_history_context() {
    let (_d, ix, labelled) = build();
    // engine windowed baseline: newest-first lines until the budget is spent
    let windowed = |budget: u64| -> Vec<String> {
        let c = rusqlite::Connection::open(_d.path().join("fts.sqlite")).unwrap();
        let mut st = c.prepare("SELECT m.message_id, s.title, m.seq, m.role, m.text FROM messages m JOIN sessions s ON s.session_id=m.session_id ORDER BY m.ts DESC, m.seq DESC LIMIT 500").unwrap();
        let rows: Vec<(String, String, i64, String, String)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        let mut bytes = 12u64; // "## Recent\n\n"
        let mut kept: Vec<(String, String)> = vec![];
        for (id, title, seq, role, text) in rows {
            let line = format!("[{title} #{seq} {role}] {text}\n");
            if bytes + line.len() as u64 > budget && !kept.is_empty() {
                break;
            }
            bytes += line.len() as u64;
            kept.push((id, line));
        }
        kept.reverse();
        kept.into_iter().map(|(id, _)| id).collect()
    };
    for budget in [2048u64, 4096, 8192] {
        let mut base_found = 0usize;
        let mut ctx_found = 0usize;
        let mut total = 0usize;
        let mut ctx_bytes = 0u64;
        for (terms, relevant) in &labelled {
            let w = windowed(budget);
            base_found += relevant.iter().filter(|id| w.contains(id)).count();
            let ctx = ix
                .build_history_context(&reev_fts::HistoryContextRequest {
                    query: terms.join(" "),
                    max_bytes: budget,
                    session_id: None,
                    recent: 500,
                })
                .unwrap();
            ctx_found += relevant.iter().filter(|id| ctx.included_ids.contains(id)).count();
            ctx_bytes += ctx.bytes;
            total += relevant.len();
        }
        eprintln!(
            "budget={budget}B (~{} tok): windowed recall={:.2} | context recall={:.2} bytes/query={}",
            budget / 4,
            base_found as f64 / total as f64,
            ctx_found as f64 / total as f64,
            ctx_bytes / QUERIES as u64
        );
    }
}
