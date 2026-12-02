//! Link-aware bandwidth layer (LARM): lazy tool output + dictionary/stream deflate.
//!
//! * Lazy rows: large `output.text` of a row is replaced by a preview plus `{id, bytes}`; the client fetches
//!   byte ranges on demand from a [`BlobStore`] (content-addressed, so repeated fetches and resumes are
//!   idempotent). A resume snapshot therefore carries kilobytes instead of whole tool outputs.
//! * Compression: raw deflate with a preset dictionary of protocol keys, per frame (stateless, loss
//!   tolerant) or as a stream with context takeover (best ratio, needs ordered lossless transport).
//!   Pure Rust backend (no C toolchain, Android friendly).
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Preset dictionary: protocol keys and values that appear in nearly every frame.
pub const DEFAULT_DICT: &str = concat!(
    r#"{"topic":"conversation","seq":,"frame":{"kind":"delta","delta":{"op":"row.appended","row":{"rowId":,"entityId":,"kind":"toolCall","assistantText","userInput","reasoning","status":"completed","running","toolName":"read_file","run_command","edit_file","input":{"path":,"command":},"output":{"text":,"elided":true,"bytes":,"id":}}}}}"#,
    r#"{"op":"row.delta","rowId":,"path":"text","output.text","append":""}{"op":"state.updated","patch":{"usage":{"inputTokens":,"outputTokens":,"cachedTokens":},"revision":}}"#,
);

pub fn dict_bytes() -> &'static [u8] {
    DEFAULT_DICT.as_bytes()
}

#[derive(Debug)]
pub enum BwError {
    Deflate(String),
}

/// Hard cap on decompressed frame size: raw deflate expands up to ~1032x, so an uncapped
/// decode of hostile or corrupt input exhausts memory (found by the prop_bandwidth fuzz
/// hooks: a few hundred bytes of crafted input OOM-killed the process). 64 MiB is far
/// above any legitimate protocol frame (snapshots are tail-windowed, big tool outputs are
/// elided to previews) and only affects Rust-side decoders; the hub only encodes.
pub const MAX_INFLATE_BYTES: usize = 64 << 20;

/// Drive a compressor over `msg` with a sync flush so the peer can decode it immediately.
fn run_compress(c: &mut Compress, msg: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(msg.len() / 2 + 64);
    let start = c.total_in() as usize;
    loop {
        let used = c.total_in() as usize - start;
        let (in0, out0) = (c.total_in(), c.total_out());
        let _ = c.compress_vec(&msg[used..], &mut out, FlushCompress::Sync);
        if c.total_in() == in0 && c.total_out() == out0 {
            break; // no progress: flush settled (fuzz-found spin guard)
        }
        if c.total_in() as usize - start >= msg.len() && out.capacity() > out.len() {
            break;
        }
        // geometric growth: fixed-size reserve turns large outputs quadratic
        out.reserve(out.capacity().max(256));
    }
    out
}

fn run_decompress(d: &mut Decompress, data: &[u8]) -> Result<Vec<u8>, BwError> {
    let mut out = Vec::with_capacity(data.len() * 4 + 64);
    let start = d.total_in() as usize;
    loop {
        let used = d.total_in() as usize - start;
        let (in0, out0) = (d.total_in(), d.total_out());
        d.decompress_vec(&data[used..], &mut out, FlushDecompress::Sync).map_err(|e| BwError::Deflate(e.to_string()))?;
        if d.total_in() == in0 && d.total_out() == out0 {
            break; // no progress: stream ended or stalled (fuzz-found spin guard)
        }
        if out.len() > MAX_INFLATE_BYTES {
            return Err(BwError::Deflate(format!(
                "decompressed size exceeds {MAX_INFLATE_BYTES} byte cap"
            )));
        }
        if d.total_in() as usize - start >= data.len() && out.capacity() > out.len() {
            break;
        }
        // geometric growth bounded by the cap, so one decode peaks near MAX_INFLATE_BYTES
        // instead of doubling past it before the check above can fire
        out.reserve(out.capacity().max(1024).min(MAX_INFLATE_BYTES + 1 - out.len()));
    }
    Ok(out)
}

/// The pure-Rust deflate backend has no preset-dictionary call, so the dictionary is "primed": both peers
/// deterministically compress it first (encoder) / decode that same output (decoder), which loads the
/// window. Requires both ends to run the same build, which holds for the app-to-hub pair we ship.
fn primed(dict: &[u8]) -> (Compress, Decompress) {
    let mut c = Compress::new(Compression::new(6), false);
    let mut d = Decompress::new(false);
    if !dict.is_empty() {
        let pre = run_compress(&mut c, dict);
        let _ = run_decompress(&mut d, &pre);
    }
    (c, d)
}

/// Stateless per-frame compression with a primed dictionary (survives loss/reorder of other frames).
pub fn compress_frame(data: &[u8], dict: &[u8]) -> Result<Vec<u8>, BwError> {
    let (mut c, _) = primed(dict);
    Ok(run_compress(&mut c, data))
}

pub fn decompress_frame(data: &[u8], dict: &[u8]) -> Result<Vec<u8>, BwError> {
    let (_, mut d) = primed(dict);
    run_decompress(&mut d, data)
}

/// Stream compressor with context takeover: each message is sync-flushed so the peer can decode it at once.
pub struct StreamEncoder {
    c: Compress,
}
impl StreamEncoder {
    pub fn new(dict: &[u8]) -> Self {
        StreamEncoder { c: primed(dict).0 }
    }
    pub fn encode(&mut self, msg: &[u8]) -> Vec<u8> {
        run_compress(&mut self.c, msg)
    }
}
pub struct StreamDecoder {
    d: Decompress,
}
impl StreamDecoder {
    pub fn new(dict: &[u8]) -> Self {
        StreamDecoder { d: primed(dict).1 }
    }
    pub fn decode(&mut self, data: &[u8]) -> Result<Vec<u8>, BwError> {
        run_decompress(&mut self.d, data)
    }
}

// ---------- lazy rows ----------

pub const BW_MAX_INLINE: usize = 2048;
pub const BW_PREVIEW: usize = 512;

/// Per-connection opt-in bandwidth features, negotiated by `reev/bandwidth/negotiate`.
/// Pure parse+clamp so it can be property-tested: every field is bounded regardless of input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bw {
    pub lazy: bool,
    pub compress: bool,
    pub max_inline: usize,
    pub preview: usize,
}

/// Parse the negotiate params. Opt-in only: `lazyRows` (bool) and the exact string
/// `compression == "deflate-stream"`; anything else (wrong types, unknown strings) stays off.
/// Numeric knobs are clamped: maxInline to [256, 1MiB], preview to [0, 64KiB].
pub fn negotiate(p: &Value) -> Bw {
    Bw {
        lazy: p.get("lazyRows").and_then(Value::as_bool).unwrap_or(false),
        compress: p.get("compression").and_then(Value::as_str) == Some("deflate-stream"),
        max_inline: p
            .get("maxInline")
            .and_then(Value::as_u64)
            .map_or(BW_MAX_INLINE, |n| (n as usize).clamp(256, 1 << 20)),
        preview: p
            .get("preview")
            .and_then(Value::as_u64)
            .map_or(BW_PREVIEW, |n| (n as usize).clamp(0, 1 << 16)),
    }
}

/// Default cap on resident blob bytes (64 MiB). Oldest-put blobs go first; a fetch for an evicted id
/// returns None and the client falls back to a snapshot.
pub const BLOB_STORE_CAP_BYTES: usize = 64 << 20;

#[derive(Clone)]
pub struct BlobStore {
    map: HashMap<String, String>,
    order: std::collections::VecDeque<String>,
    bytes: usize,
    cap: usize,
}
impl Default for BlobStore {
    fn default() -> Self {
        Self::with_cap(BLOB_STORE_CAP_BYTES)
    }
}
fn blob_id(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}
impl BlobStore {
    pub fn with_cap(cap: usize) -> Self {
        Self { map: HashMap::new(), order: Default::default(), bytes: 0, cap }
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn len(&self) -> usize {
        self.map.len()
    }
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
    pub fn put(&mut self, s: &str) -> String {
        let id = blob_id(s);
        if self.map.contains_key(&id) {
            // re-put refreshes recency
            self.order.retain(|k| k != &id);
        } else {
            self.bytes += s.len();
            self.map.insert(id.clone(), s.to_string());
        }
        self.order.push_back(id.clone());
        while self.bytes > self.cap && self.order.len() > 1 {
            let Some(old) = self.order.pop_front() else { break };
            if let Some(v) = self.map.remove(&old) {
                self.bytes -= v.len();
            }
        }
        id
    }
    /// Byte range `[offset, offset+len)` snapped inwards to char boundaries. Returns (text, total_bytes).
    pub fn range(&self, id: &str, offset: usize, len: usize) -> Option<(String, usize)> {
        let s = self.map.get(id)?;
        let mut a = offset.min(s.len());
        let mut b = (offset.saturating_add(len)).min(s.len());
        while a < s.len() && !s.is_char_boundary(a) {
            a += 1;
        }
        while b > a && !s.is_char_boundary(b) {
            b -= 1;
        }
        Some((s[a..b].to_string(), s.len()))
    }
}

/// Replace `row.output.text` larger than `max_inline` bytes with a head preview and a blob reference.
/// Returns true if the row was elided. Rows are plain JSON (`Row` serialised).
pub fn elide_row(row: &mut Value, max_inline: usize, preview: usize, store: &mut BlobStore) -> bool {
    let Some(text) = row.pointer("/output/text").and_then(Value::as_str).map(str::to_string) else { return false };
    if text.len() <= max_inline {
        return false;
    }
    let id = store.put(&text);
    let mut cut = preview.min(text.len());
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    row["output"] = json!({"text": &text[..cut], "elided": true, "bytes": text.len(), "id": id});
    true
}

/// Total serialized size of a list of rows (resume snapshot payload proxy).
pub fn rows_bytes(rows: &[Value]) -> usize {
    rows.iter().map(|r| r.to_string().len()).sum()
}

#[cfg(test)]
mod tests {
    #[test]
    fn blob_store_evicts_oldest_over_cap_and_keeps_newest() {
        let mut b = BlobStore::with_cap(100);
        let a = b.put(&"a".repeat(60));
        let c = b.put(&"c".repeat(60));
        assert!(b.range(&a, 0, 1).is_none(), "oldest evicted");
        assert!(b.range(&c, 0, 1).is_some());
        assert!(b.bytes() <= 100);
        let big = b.put(&"z".repeat(500));
        assert!(b.range(&big, 0, 1).is_some(), "single oversize blob stays");
    }

    use super::*;

    fn sample() -> Vec<u8> {
        br#"{"topic":"conversation","seq":42,"frame":{"kind":"delta","delta":{"op":"row.delta","rowId":7,"path":"text","append":" hello world"}}}"#.to_vec()
    }

    #[test]
    fn frame_roundtrip_with_and_without_dict() {
        for dict in [&b""[..], dict_bytes()] {
            let s = sample();
            let c = compress_frame(&s, dict).unwrap();
            assert_eq!(decompress_frame(&c, dict).unwrap(), s);
        }
    }

    #[test]
    fn dict_helps_small_frames() {
        let s = sample();
        let plain = compress_frame(&s, b"").unwrap().len();
        let with = compress_frame(&s, dict_bytes()).unwrap().len();
        assert!(with < plain, "{with} !< {plain}");
        assert!(with < s.len());
    }

    #[test]
    fn stream_roundtrip_many_messages() {
        let mut e = StreamEncoder::new(dict_bytes());
        let mut d = StreamDecoder::new(dict_bytes());
        for i in 0..200 {
            let m = format!(r#"{{"topic":"conversation","seq":{i},"frame":{{"delta":{{"op":"row.delta","rowId":3,"path":"text","append":"tok{i} "}}}}}}"#);
            let c = e.encode(m.as_bytes());
            assert_eq!(d.decode(&c).unwrap(), m.as_bytes(), "msg {i}");
        }
    }

    #[test]
    fn elide_and_range_fetch() {
        let mut st = BlobStore::default();
        let big = "héllo wörld ".repeat(2000);
        let mut row = json!({"rowId":1,"kind":"toolCall","output":{"text":big}});
        assert!(elide_row(&mut row, 2000, 300, &mut st));
        assert!(row.to_string().len() < 600);
        let id = row["output"]["id"].as_str().unwrap().to_string();
        let total = row["output"]["bytes"].as_u64().unwrap() as usize;
        assert_eq!(total, big.len());
        // reassemble by ranges, chunk boundaries inside multibyte chars are snapped, so walk by returned length
        let mut got = String::new();
        let mut off = 0;
        while off < total {
            let (t, _) = st.range(&id, off, 1001).unwrap();
            assert!(!t.is_empty());
            off += t.len();
            got.push_str(&t);
        }
        assert_eq!(got, big);
        assert!(st.range("nope", 0, 1).is_none());
    }

    #[test]
    fn small_rows_untouched() {
        let mut st = BlobStore::default();
        let mut row = json!({"rowId":1,"kind":"toolCall","output":{"text":"ok"}});
        let before = row.clone();
        assert!(!elide_row(&mut row, 2000, 300, &mut st));
        assert_eq!(row, before);
    }
}
