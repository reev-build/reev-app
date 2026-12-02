//! On-device semantic search. Complements the FTS5 `session_search` (exact/keyword, authoritative filters):
//! this crate answers "find things that mean/look like this" and `rrf_fuse` merges both ranked lists.
//!
//! Embedder: signed feature hashing of word unigrams + camel/snake-split subwords + character trigrams into
//! 256 dims, L2-normalised, int8-quantised (1 KB/chunk). No model download, no network, ~µs per chunk.
//! It is lexical-semantic (shared subwords, identifiers, typos, morphology), not a neural model; the
//! `Embedder` trait lets a real small model (e.g. int8 MiniLM via ONNX) replace it without schema changes
//! because the store records the embedder id and rebuilds when it changes.
//! The index lives in its own SQLite file (never the CLI db.sqlite, never the tasks index).

use rusqlite::{params, Connection, OptionalExtension};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
}
pub type Result<T> = std::result::Result<T, SearchError>;

pub const DIM: usize = 1024;

pub trait Embedder {
    /// Stable id; a change invalidates stored vectors.
    fn id(&self) -> &str;
    fn dim(&self) -> usize;
    fn embed(&self, text: &str) -> Vec<f32>;
}

#[derive(Default)]
pub struct HashEmbedder;

fn fnv(bytes: &[u8], seed: u64) -> u64 {
    let mut h = 0xcbf29ce484222325u64 ^ seed;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    // splitmix64 finalizer: FNV low bits are weak for short strings
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58476d1ce4e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d049bb133111eb);
    h ^ (h >> 31)
}

/// Split identifiers: `fooBarBaz_qux-1` -> foo bar baz qux 1 (lowercased).
pub fn tokens(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut prev_lower = false;
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.is_empty() {
            out.push(std::mem::take(cur));
        }
    };
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            if ch.is_uppercase() && prev_lower {
                flush(&mut cur, &mut out);
            }
            prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
            cur.extend(ch.to_lowercase());
        } else {
            flush(&mut cur, &mut out);
            prev_lower = false;
        }
    }
    flush(&mut cur, &mut out);
    out
}

impl Embedder for HashEmbedder {
    fn id(&self) -> &str {
        "hash1024-v1"
    }
    fn dim(&self) -> usize {
        DIM
    }
    fn embed(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0f32; DIM];
        let mut add = |feat: &[u8], w: f32| {
            let h = fnv(feat, 0);
            let idx = (h % DIM as u64) as usize;
            let sign = if (h >> 63) & 1 == 1 { -1.0 } else { 1.0 };
            v[idx] += sign * w;
        };
        for t in tokens(text) {
            add(t.as_bytes(), 1.0);
            let cs: Vec<char> = format!("^{t}$").chars().collect();
            if cs.len() >= 3 {
                for w in cs.windows(3) {
                    let s: String = w.iter().collect();
                    add(s.as_bytes(), 0.35);
                }
            }
        }
        // sublinear tf damping, then L2
        for x in v.iter_mut() {
            *x = x.signum() * (1.0 + x.abs()).ln();
        }
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if n > 0.0 {
            v.iter_mut().for_each(|x| *x /= n);
        }
        v
    }
}

fn quantize(v: &[f32]) -> Vec<u8> {
    v.iter().map(|x| ((x * 127.0).round().clamp(-127.0, 127.0) as i8) as u8).collect()
}
fn dot_i8(a: &[u8], b: &[i8]) -> i32 {
    a.iter().zip(b).map(|(x, y)| (*x as i8) as i32 * *y as i32).sum()
}

/// Split text into overlapping line windows (~`max_lines`, overlap `overlap`), skipping blank-only windows.
pub fn chunk_lines(text: &str, max_lines: usize, overlap: usize) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let step = max_lines.saturating_sub(overlap).max(1);
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        let end = (i + max_lines).min(lines.len());
        let body = lines[i..end].join("\n");
        if !body.trim().is_empty() {
            out.push((i + 1, body.chars().take(2000).collect()));
        }
        if end == lines.len() {
            break;
        }
        i += step;
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub kind: String,
    pub source_id: String,
    pub ord: i64,
    pub line: i64,
    pub score: f32,
    pub snippet: String,
}

pub struct SemanticIndex<E: Embedder = HashEmbedder> {
    db: Connection,
    emb: E,
    /// Lazily loaded prune sketches (id, kind, bitsets); dropped on every write.
    cache: RefCell<Option<Vec<Sk>>>,
}

struct Sk {
    id: i64,
    kind: String,
    bits: Vec<u64>,
}

/// Sparse sign sketch: bitset of positive dims then bitset of negative dims (2*dim bits = 256 B at 1024 dims).
fn sketch(v: &[f32]) -> Vec<u8> {
    let words = v.len().div_ceil(64);
    let mut b = vec![0u64; words * 2];
    for (i, x) in v.iter().enumerate() {
        if *x > 0.02 {
            b[i / 64] |= 1 << (i % 64);
        } else if *x < -0.02 {
            b[words + i / 64] |= 1 << (i % 64);
        }
    }
    b.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn sketch_words(b: &[u8]) -> Vec<u64> {
    b.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()
}
fn sketch_score(q: &[u64], c: &[u64]) -> i32 {
    let h = q.len() / 2;
    let mut s = 0i32;
    for i in 0..h {
        s += (q[i] & c[i]).count_ones() as i32 + (q[h + i] & c[h + i]).count_ones() as i32;
        s -= (q[i] & c[h + i]).count_ones() as i32 + (q[h + i] & c[i]).count_ones() as i32;
    }
    s
}

impl SemanticIndex<HashEmbedder> {
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with(Connection::open(path)?, HashEmbedder)
    }
    pub fn open_in_memory() -> Result<Self> {
        Self::open_with(Connection::open_in_memory()?, HashEmbedder)
    }
}

impl<E: Embedder> SemanticIndex<E> {
    pub fn open_with(db: Connection, emb: E) -> Result<Self> {
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS chunks(
               id INTEGER PRIMARY KEY,
               kind TEXT NOT NULL, source_id TEXT NOT NULL, ord INTEGER NOT NULL, line INTEGER NOT NULL DEFAULT 0,
               hash INTEGER NOT NULL, snippet TEXT NOT NULL, vec BLOB NOT NULL, sketch BLOB NOT NULL,
               UNIQUE(kind, source_id, ord));",
        )?;
        let want = format!("{}/s2", emb.id());
        let cur: Option<String> = db.query_row("SELECT v FROM meta WHERE k='embedder'", [], |r| r.get(0)).optional()?;
        if cur.as_deref() != Some(want.as_str()) {
            db.execute("DELETE FROM chunks", [])?;
            db.execute("INSERT OR REPLACE INTO meta(k,v) VALUES('embedder',?)", [want])?;
        }
        Ok(Self { db, emb, cache: RefCell::new(None) })
    }

    /// Replace all chunks of a source. Unchanged chunks (same hash) are not re-embedded. Returns embedded count.
    pub fn upsert_source(&mut self, kind: &str, source_id: &str, chunks: &[(usize, String)]) -> Result<usize> {
        let tx = self.db.transaction()?;
        let mut existing: HashMap<i64, i64> = HashMap::new();
        {
            let mut st = tx.prepare("SELECT ord, hash FROM chunks WHERE kind=? AND source_id=?")?;
            for r in st.query_map(params![kind, source_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
                let (o, h) = r?;
                existing.insert(o, h);
            }
        }
        let mut embedded = 0;
        for (ord, (line, text)) in chunks.iter().enumerate() {
            let h = fnv(text.as_bytes(), 7) as i64;
            if existing.remove(&(ord as i64)) == Some(h) {
                tx.execute("UPDATE chunks SET line=? WHERE kind=? AND source_id=? AND ord=?", params![*line as i64, kind, source_id, ord as i64])?;
                continue;
            }
            let e = self.emb.embed(text);
            let q = quantize(&e);
            tx.execute(
                "INSERT INTO chunks(kind,source_id,ord,line,hash,snippet,vec,sketch) VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(kind,source_id,ord) DO UPDATE SET line=excluded.line,hash=excluded.hash,snippet=excluded.snippet,vec=excluded.vec,sketch=excluded.sketch",
                params![kind, source_id, ord as i64, *line as i64, h, text.chars().take(240).collect::<String>(), q, sketch(&e)],
            )?;
            embedded += 1;
        }
        for ord in existing.keys() {
            tx.execute("DELETE FROM chunks WHERE kind=? AND source_id=? AND ord=?", params![kind, source_id, ord])?;
        }
        tx.commit()?;
        *self.cache.borrow_mut() = None;
        Ok(embedded)
    }

    pub fn delete_source(&mut self, kind: &str, source_id: &str) -> Result<usize> {
        *self.cache.borrow_mut() = None;
        Ok(self.db.execute("DELETE FROM chunks WHERE kind=? AND source_id=?", params![kind, source_id])?)
    }

    pub fn len(&self) -> Result<i64> {
        Ok(self.db.query_row("SELECT count(*) FROM chunks", [], |r| r.get(0))?)
    }
    pub fn is_empty(&self) -> Result<bool> {
        Ok(self.len()? == 0)
    }

    /// Exact int8 cosine top-k over everything (reference path; also used for small indexes).
    pub fn search_exact(&self, query: &str, kind: Option<&str>, k: usize, min_score: f32) -> Result<Vec<Hit>> {
        let q: Vec<i8> = quantize(&self.emb.embed(query)).into_iter().map(|b| b as i8).collect();
        let mut st = self.db.prepare("SELECT kind,source_id,ord,line,snippet,vec FROM chunks WHERE (?1 IS NULL OR kind=?1)")?;
        let mut hits: Vec<Hit> = vec![];
        let mut rows = st.query(params![kind])?;
        while let Some(r) = rows.next()? {
            let v: Vec<u8> = r.get(5)?;
            let score = dot_i8(&v, &q) as f32 / (127.0 * 127.0);
            if score < min_score {
                continue;
            }
            hits.push(Hit { kind: r.get(0)?, source_id: r.get(1)?, ord: r.get(2)?, line: r.get(3)?, score, snippet: r.get(4)? });
        }
        Ok(finish(hits, k))
    }

    /// Two-stage search: in-memory sparse-sign sketch popcount prune (256 B/chunk) to `PRUNE` candidates, then exact
    /// int8 rerank of those rows only. Indexes below `PRUNE * 4` chunks use the exact path.
    pub fn search(&self, query: &str, kind: Option<&str>, k: usize, min_score: f32) -> Result<Vec<Hit>> {
        let total = self.len()? as usize;
        let cand_n = PRUNE.max(k * 10);
        if total <= cand_n * 4 {
            return self.search_exact(query, kind, k, min_score);
        }
        let qe = self.emb.embed(query);
        let qs = sketch_words(&sketch(&qe));
        if self.cache.borrow().is_none() {
            let mut st = self.db.prepare("SELECT id,kind,sketch FROM chunks")?;
            let mut v = vec![];
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                let b: Vec<u8> = r.get(2)?;
                v.push(Sk { id: r.get(0)?, kind: r.get(1)?, bits: sketch_words(&b) });
            }
            *self.cache.borrow_mut() = Some(v);
        }
        let cache = self.cache.borrow();
        let mut scored: Vec<(i32, i64)> = cache.as_ref().unwrap().iter().filter(|c| kind.is_none_or(|k| k == c.kind)).map(|c| (sketch_score(&qs, &c.bits), c.id)).collect();
        if scored.len() > cand_n {
            scored.select_nth_unstable_by(cand_n, |a, b| b.0.cmp(&a.0));
            scored.truncate(cand_n);
        }
        let q: Vec<i8> = quantize(&qe).into_iter().map(|b| b as i8).collect();
        let mut st = self.db.prepare("SELECT kind,source_id,ord,line,snippet,vec FROM chunks WHERE id=?")?;
        let mut hits = vec![];
        for (_, id) in scored {
            let h = st.query_row([id], |r| {
                let v: Vec<u8> = r.get(5)?;
                Ok(Hit { kind: r.get(0)?, source_id: r.get(1)?, ord: r.get(2)?, line: r.get(3)?, score: dot_i8(&v, &q) as f32 / (127.0 * 127.0), snippet: r.get(4)? })
            })?;
            if h.score >= min_score {
                hits.push(h);
            }
        }
        Ok(finish(hits, k))
    }
}

/// Candidates kept by the sketch prune before exact rerank.
pub const PRUNE: usize = 4000;

fn finish(mut hits: Vec<Hit>, k: usize) -> Vec<Hit> {
    hits.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.source_id.cmp(&b.source_id)).then(a.ord.cmp(&b.ord)));
    hits.truncate(k);
    hits
}

/// Reciprocal Rank Fusion of ranked id lists (e.g. FTS5 `session_search` ids + semantic source ids).
/// Score = sum 1/(60+rank). Stable: ties keep first-list order. Duplicates inside one list count once.
pub fn rrf_fuse(lists: &[Vec<String>], limit: usize) -> Vec<(String, f32)> {
    let mut score: HashMap<&str, f32> = HashMap::new();
    let mut order: Vec<&str> = vec![];
    for l in lists {
        let mut seen: Vec<&str> = vec![];
        for id in l {
            if seen.contains(&id.as_str()) {
                continue;
            }
            seen.push(id);
            if !score.contains_key(id.as_str()) {
                order.push(id);
            }
            *score.entry(id).or_default() += 1.0 / (60.0 + seen.len() as f32);
        }
    }
    let mut v: Vec<(String, f32)> = order.iter().map(|id| (id.to_string(), score[id])).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(limit);
    v
}
