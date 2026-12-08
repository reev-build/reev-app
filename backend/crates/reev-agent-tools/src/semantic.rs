//! `CodeSearch`: on-device hybrid code search. BM25 over code-aware tokens (camelCase/snake_case split, light
//! stemming, Arabic normalisation) fused (reciprocal rank) with a dense vector search. The built-in vector is a
//! signed feature-hashed embedding (words, char trigrams, bigrams, concept groups) so it needs no model download and
//! no network; an `Embedder` (remote provider or an on-device model) can replace it. The index is incremental
//! (size+mtime per file), gitignore-aware, optionally persisted in a host-chosen directory.
use crate::{bool_arg, glob, num_arg, str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Instant, UNIX_EPOCH};

pub const HASH_DIM: usize = 256;
const HASH_ID: &str = "hash256-v1";
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_FILES: usize = 20_000;
const LINE_CLIP: usize = 300;
// Bumped when an index written by an older build must not be read: the token dictionary is
// append-only, so an index that holds a credential store's words keeps them even after the file is
// dropped from the file list. RSI2 is the build that refuses to index credential stores at all;
// an RSI1 blob is discarded and rebuilt rather than filtered, which is the only way to be sure the
// old bytes are gone.
const MAGIC: &[u8; 4] = b"RSI2";

/// Dense embedding backend (remote provider or on-device model). Vectors need not be normalised.
pub trait Embedder: Send + Sync {
    fn id(&self) -> String;
    fn dim(&self) -> usize;
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String>;
}

// ------------------------------------------------------------------ text analysis
fn norm_char(c: char) -> Option<char> {
    Some(match c {
        '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}' => return None,
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ى' => 'ي',
        'ة' => 'ه',
        '\u{0660}'..='\u{0669}' => (b'0' + (c as u32 - 0x660) as u8) as char,
        '\u{06F0}'..='\u{06F9}' => (b'0' + (c as u32 - 0x6F0) as u8) as char,
        _ => c,
    })
}

fn stem(s: String) -> String {
    if s.is_ascii() {
        let mut t = s;
        if t.len() > 4 && t.ends_with("ies") {
            t.truncate(t.len() - 3);
            t.push('y');
        } else if t.len() > 5 && t.ends_with("ing") {
            t.truncate(t.len() - 3);
        } else if t.len() > 4 && t.ends_with("ed") {
            t.truncate(t.len() - 2);
        } else if t.len() > 3 && t.ends_with('s') && !t.ends_with("ss") {
            t.pop();
        }
        if t.len() > 3 && t.ends_with('e') {
            t.pop();
        }
        t
    } else if s.starts_with("ال") && s.chars().count() > 4 {
        s.chars().skip(2).collect()
    } else {
        s
    }
}

fn push_word(word: &[char], out: &mut Vec<String>) {
    if word.is_empty() || word.len() > 64 {
        return;
    }
    let mut parts: Vec<String> = vec![];
    let mut cur = String::new();
    for i in 0..word.len() {
        let c = word[i];
        if i > 0 {
            let p = word[i - 1];
            let split = (p.is_lowercase() && c.is_uppercase())
                || (p.is_alphabetic() && c.is_ascii_digit())
                || (p.is_ascii_digit() && c.is_alphabetic())
                || (p.is_uppercase() && c.is_uppercase() && word.get(i + 1).map(|n| n.is_lowercase()).unwrap_or(false));
            if split && !cur.is_empty() {
                parts.push(std::mem::take(&mut cur));
            }
        }
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    if parts.len() > 1 {
        out.push(stem(word.iter().flat_map(|c| c.to_lowercase()).collect()));
    }
    for p in parts {
        if p.chars().count() >= 2 {
            out.push(stem(p));
        }
    }
}

/// Code-aware tokens: identifiers are kept whole and also split into their parts.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut w: Vec<char> = vec![];
    for c in text.chars() {
        match norm_char(c) {
            None => {}
            Some(n) if n.is_alphanumeric() => w.push(n),
            Some(_) => {
                push_word(&w, &mut out);
                w.clear();
            }
        }
    }
    push_word(&w, &mut out);
    out
}

const STOP: [&str; 24] = [
    "the", "an", "of", "to", "in", "is", "ar", "for", "and", "or", "how", "where", "what", "doe", "do", "with", "that", "thi", "it", "which", "wher", "from", "can", "be",
];

fn query_tokens(q: &str) -> Vec<String> {
    let all = tokenize(q);
    let kept: Vec<String> = all.iter().filter(|t| !STOP.contains(&t.as_str())).cloned().collect();
    if kept.is_empty() {
        all
    } else {
        kept
    }
}

const GROUPS: &[&[&str]] = &[
    &["login", "signin", "sign", "authenticate", "authentication", "auth", "credential", "password", "logout", "session", "دخول", "مصادقة"],
    &["delete", "remove", "erase", "drop", "destroy", "purge", "clear", "حذف", "مسح", "إزالة"],
    &["create", "add", "new", "insert", "make", "build", "generate", "spawn", "إنشاء", "اضافة", "إضافة"],
    &["read", "load", "fetch", "get", "retrieve", "open", "parse", "قراءة", "تحميل", "جلب"],
    &["write", "save", "store", "persist", "put", "update", "modify", "edit", "كتابة", "حفظ", "تعديل", "تحديث"],
    &["error", "fail", "failure", "exception", "panic", "crash", "bug", "fault", "خطأ", "فشل", "استثناء"],
    &["http", "request", "response", "url", "network", "socket", "client", "server", "api", "شبكة", "طلب"],
    &["file", "path", "directory", "folder", "fs", "filesystem", "ملف", "مسار", "مجلد"],
    &["config", "configuration", "setting", "option", "preference", "env", "إعدادات", "اعدادات"],
    &["test", "spec", "assert", "mock", "fixture", "اختبار"],
    &["search", "find", "query", "lookup", "match", "grep", "بحث"],
    &["database", "db", "sql", "table", "row", "schema", "migration", "قاعدة", "بيانات"],
    &["log", "trace", "debug", "print", "logging", "سجل"],
    &["permission", "allow", "deny", "access", "sandbox", "policy", "rule", "صلاحية", "إذن"],
    &["start", "stop", "run", "launch", "kill", "terminate", "cancel", "abort", "begin", "تشغيل", "إيقاف", "إلغاء"],
    &["message", "chat", "prompt", "conversation", "reply", "رسالة", "محادثة"],
    &["model", "provider", "llm", "embedding", "ai", "نموذج", "مزود"],
    &["time", "date", "timestamp", "duration", "timeout", "delay", "schedule", "وقت"],
    &["ui", "view", "render", "screen", "widget", "component", "layout", "واجهة"],
];

fn group_map() -> &'static HashMap<String, usize> {
    static M: OnceLock<HashMap<String, usize>> = OnceLock::new();
    M.get_or_init(|| {
        let mut m = HashMap::new();
        for (i, g) in GROUPS.iter().enumerate() {
            for w in g.iter() {
                for t in tokenize(w) {
                    m.entry(t).or_insert(i);
                }
            }
        }
        m
    })
}

fn group_members() -> &'static Vec<Vec<String>> {
    static M: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    M.get_or_init(|| GROUPS.iter().map(|g| g.iter().flat_map(|w| tokenize(w)).collect()).collect())
}

fn hash64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h ^ (h >> 29)
}

/// Hashed features of one term: the term itself, its char trigrams and its concept group (sparse (index, weight)).
fn term_feats(t: &str, dim: usize) -> Vec<(usize, f32)> {
    let mut v: Vec<(usize, f32)> = vec![];
    let mut put = |f: &str, w: f32| {
        let h = hash64(f);
        v.push((((h >> 8) as usize) % dim, if h & 1 == 0 { w } else { -w }));
    };
    put(t, 1.0);
    let cs: Vec<char> = format!("<{t}>").chars().collect();
    if cs.len() >= 6 {
        for win in cs.windows(3) {
            let g: String = win.iter().collect();
            put(&format!("3:{g}"), 0.25);
        }
    }
    if let Some(g) = group_map().get(t) {
        put(&format!("g:{g}"), 0.8);
    }
    v
}

fn normalize(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
}

fn quantize(v: &[f32]) -> Vec<i8> {
    v.iter().map(|x| (x * 127.0).round().clamp(-127.0, 127.0) as i8).collect()
}

fn dot_q(a: &[i8], b: &[i8]) -> f32 {
    a.iter().zip(b).map(|(x, y)| *x as i32 * *y as i32).sum::<i32>() as f32 / (127.0 * 127.0)
}

fn clip(s: &str, n: usize) -> &str {
    if s.len() <= n {
        return s;
    }
    let mut i = n;
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    &s[..i]
}

// ------------------------------------------------------------------ index
struct Chunk {
    start: u32, // 0-based first line
    end: u32,   // exclusive
    len: u32,
    hash: u64,
    terms: Vec<(u32, u16)>,
    vec: Vec<i8>,
}

struct FileRec {
    rel: String,
    size: u64,
    mtime: u64,
    chunks: Vec<Chunk>,
}

struct Index {
    embedder_id: String,
    dim: usize,
    dict: Vec<String>,
    dict_map: HashMap<String, u32>,
    files: Vec<FileRec>,
    // derived
    flat: Vec<(u32, u32)>,
    postings: HashMap<u32, Vec<(u32, u16)>>,
    avg_len: f32,
    // file-level BM25 (term -> (file, tf)) and per-file token length
    fpost: HashMap<u32, Vec<(u32, u32)>>,
    flen: Vec<u32>,
    avg_flen: f32,
    // hashed-mode chunk vectors (computed with IDF from the term stats; not persisted)
    hvecs: Vec<Vec<i8>>,
}

impl Index {
    fn new(embedder_id: String, dim: usize) -> Self {
        Index { embedder_id, dim, dict: vec![], dict_map: HashMap::new(), files: vec![], flat: vec![], postings: HashMap::new(), avg_len: 1.0, fpost: HashMap::new(), flen: vec![], avg_flen: 1.0, hvecs: vec![] }
    }
    fn term(&mut self, t: &str) -> u32 {
        if let Some(i) = self.dict_map.get(t) {
            return *i;
        }
        let i = self.dict.len() as u32;
        self.dict.push(t.to_string());
        self.dict_map.insert(t.to_string(), i);
        i
    }
    fn hashed(&self) -> bool {
        self.embedder_id == HASH_ID
    }
    fn idf(&self, t: u32) -> f32 {
        let df = self.postings.get(&t).map(|p| p.len()).unwrap_or(0) as f32;
        (1.0 + (self.flat.len() as f32 + 1.0) / (df + 1.0)).ln()
    }
    fn rebuild_derived(&mut self) {
        self.flat.clear();
        self.postings.clear();
        self.fpost.clear();
        self.flen.clear();
        let mut total = 0u64;
        for (fi, f) in self.files.iter().enumerate() {
            let mut ftf: HashMap<u32, u32> = HashMap::new();
            let mut fl = 0u32;
            for (ci, c) in f.chunks.iter().enumerate() {
                let id = self.flat.len() as u32;
                self.flat.push((fi as u32, ci as u32));
                total += c.len as u64;
                fl += c.len;
                for (t, tf) in &c.terms {
                    self.postings.entry(*t).or_default().push((id, *tf));
                    *ftf.entry(*t).or_insert(0) += *tf as u32;
                }
            }
            for (t, n) in ftf {
                self.fpost.entry(t).or_default().push((fi as u32, n));
            }
            self.flen.push(fl);
        }
        self.avg_len = if self.flat.is_empty() { 1.0 } else { (total as f32 / self.flat.len() as f32).max(1.0) };
        self.avg_flen = if self.files.is_empty() { 1.0 } else { (self.flen.iter().map(|x| *x as u64).sum::<u64>() as f32 / self.files.len() as f32).max(1.0) };
        self.hvecs.clear();
        if self.hashed() {
            let feats: Vec<Vec<(usize, f32)>> = self.dict.iter().map(|t| term_feats(t, self.dim)).collect();
            let idf: Vec<f32> = (0..self.dict.len() as u32).map(|t| self.idf(t)).collect();
            for (fi, ci) in &self.flat {
                let c = &self.files[*fi as usize].chunks[*ci as usize];
                let mut v = vec![0f32; self.dim];
                for (t, tf) in &c.terms {
                    let w = (1.0 + (*tf as f32).ln()) * idf[*t as usize];
                    for (i, fw) in &feats[*t as usize] {
                        v[*i] += fw * w;
                    }
                }
                normalize(&mut v);
                self.hvecs.push(quantize(&v));
            }
        }
    }
    fn query_vec(&self, qt: &[String]) -> Vec<f32> {
        let mut v = vec![0f32; self.dim];
        let uniq: HashSet<&String> = qt.iter().collect();
        for t in uniq {
            let w = match self.dict_map.get(t) {
                Some(i) => self.idf(*i),
                None => (1.0 + self.flat.len() as f32 + 1.0).ln(),
            };
            for (i, fw) in term_feats(t, self.dim) {
                v[i] += fw * w;
            }
        }
        normalize(&mut v);
        v
    }
    fn chunk(&self, id: u32) -> (&FileRec, &Chunk) {
        let (f, c) = self.flat[id as usize];
        (&self.files[f as usize], &self.files[f as usize].chunks[c as usize])
    }
}

fn chunk_ranges(lines: &[&str]) -> Vec<(usize, usize)> {
    let n = lines.len();
    let (target, max, overlap) = (30usize, 60usize, 5usize);
    let mut out = vec![];
    let mut s = 0;
    while s < n {
        let mut e = (s + target).min(n);
        if e < n {
            let lim = (s + max).min(n);
            let mut j = e;
            while j < lim && !lines[j].trim().is_empty() {
                j += 1;
            }
            e = if j < lim { j } else { lim };
        }
        if lines[s..e].iter().any(|l| !l.trim().is_empty()) {
            out.push((s, e));
        }
        if e >= n {
            break;
        }
        s = e.saturating_sub(overlap).max(s + 1);
    }
    out
}

fn skip_ext(p: &str) -> bool {
    let l = p.to_lowercase();
    [".lock", ".min.js", ".min.css", ".map", ".svg", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".pdf", ".zip", ".gz", ".tgz", ".so", ".a", ".o", ".class", ".jar", ".apk", ".aab", ".woff", ".woff2", ".ttf", ".otf", ".mp3", ".mp4", ".wasm", ".db", ".sqlite"]
        .iter()
        .any(|e| l.ends_with(e))
}

struct Built {
    chunks: Vec<(usize, usize, Vec<String>, u64)>, // start,end,tokens(with path),hash
    texts: Vec<String>,
}

fn analyse_file(rel: &str, bytes: &[u8]) -> Option<Built> {
    if bytes[..bytes.len().min(8000)].contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().map(|l| clip(l, LINE_CLIP)).collect();
    let path_toks = tokenize(rel);
    let mut chunks = vec![];
    let mut texts = vec![];
    for (s, e) in chunk_ranges(&lines) {
        let body = lines[s..e].join("\n");
        let toks = tokenize(&body);
        if toks.is_empty() {
            continue;
        }
        let hash = hash64(&toks.join(" "));
        let mut all = toks;
        all.extend(path_toks.iter().cloned());
        chunks.push((s, e, all, hash));
        let mut t = format!("{rel}\n{body}");
        t.truncate(clip(&t, 2000).len());
        texts.push(t);
    }
    Some(Built { chunks, texts })
}

#[derive(Default, Debug, Clone)]
struct Stats {
    files: usize,
    chunks: usize,
    reindexed: usize,
    removed: usize,
    ms: u128,
    embed_error: Option<String>,
}

// ---- persistence
fn w32(b: &mut Vec<u8>, v: u32) {
    b.extend_from_slice(&v.to_le_bytes());
}
fn w64(b: &mut Vec<u8>, v: u64) {
    b.extend_from_slice(&v.to_le_bytes());
}
fn wstr(b: &mut Vec<u8>, s: &str) {
    w32(b, s.len() as u32);
    b.extend_from_slice(s.as_bytes());
}

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn str(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
}

fn serialize(ix: &Index) -> Vec<u8> {
    let mut b = vec![];
    b.extend_from_slice(MAGIC);
    wstr(&mut b, &ix.embedder_id);
    w32(&mut b, ix.dim as u32);
    w32(&mut b, ix.dict.len() as u32);
    for t in &ix.dict {
        wstr(&mut b, t);
    }
    w32(&mut b, ix.files.len() as u32);
    for f in &ix.files {
        wstr(&mut b, &f.rel);
        w64(&mut b, f.size);
        w64(&mut b, f.mtime);
        w32(&mut b, f.chunks.len() as u32);
        for c in &f.chunks {
            w32(&mut b, c.start);
            w32(&mut b, c.end);
            w32(&mut b, c.len);
            w64(&mut b, c.hash);
            w32(&mut b, c.terms.len() as u32);
            for (t, n) in &c.terms {
                w32(&mut b, *t);
                b.extend_from_slice(&n.to_le_bytes());
            }
            w32(&mut b, c.vec.len() as u32);
            b.extend(c.vec.iter().map(|x| *x as u8));
        }
    }
    b
}

fn deserialize(buf: &[u8]) -> Option<Index> {
    let mut r = Rd { b: buf, p: 0 };
    if r.take(4)? != MAGIC {
        return None;
    }
    let embedder_id = r.str()?;
    let dim = r.u32()? as usize;
    let mut ix = Index::new(embedder_id, dim);
    for _ in 0..r.u32()? {
        let t = r.str()?;
        ix.term(&t);
    }
    for _ in 0..r.u32()? {
        let rel = r.str()?;
        let (size, mtime) = (r.u64()?, r.u64()?);
        let mut chunks = vec![];
        for _ in 0..r.u32()? {
            let (start, end, len, hash) = (r.u32()?, r.u32()?, r.u32()?, r.u64()?);
            let mut terms = vec![];
            for _ in 0..r.u32()? {
                terms.push((r.u32()?, r.u16()?));
            }
            let vl = r.u32()? as usize;
            let vec = r.take(vl)?.iter().map(|x| *x as i8).collect();
            chunks.push(Chunk { start, end, len, hash, terms, vec });
        }
        ix.files.push(FileRec { rel, size, mtime, chunks });
    }
    ix.rebuild_derived();
    Some(ix)
}

fn update_index(ix: &mut Index, root: &Path, ctx: &ToolCtx, emb: Option<&Arc<dyn Embedder>>) -> Result<Stats, ToolError> {
    let t0 = Instant::now();
    let mut st = Stats::default();
    // current files
    let mut cur: Vec<(String, PathBuf, u64, u64)> = vec![];
    for e in crate::search_tools::walker(root).build().filter_map(Result::ok) {
        if !e.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let p = e.into_path();
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        if skip_ext(&rel) {
            continue;
        }
        // A credential store is not indexable material. The walker skips hidden entries and
        // skip_ext skips binaries, so neither of them was ever a decision about credentials:
        // prod.env and secrets.yaml are ordinary files to both, and their contents were read,
        // chunked and returned as snippets - and written into the persisted index blob.
        if crate::scrub::is_secret_file(&p.to_string_lossy()) {
            continue;
        }
        let mt = meta.modified().ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0);
        cur.push((rel, p, meta.len(), mt));
        if cur.len() >= MAX_FILES {
            break;
        }
    }
    let mut old: HashMap<String, FileRec> = std::mem::take(&mut ix.files).into_iter().map(|f| (f.rel.clone(), f)).collect();
    let mut files = Vec::with_capacity(cur.len());
    for (rel, p, size, mt) in cur {
        if ctx.cancelled() {
            return Err(ToolError::Cancelled);
        }
        if let Some(o) = old.remove(&rel) {
            if o.size == size && o.mtime == mt {
                files.push(o);
                continue;
            }
        }
        st.reindexed += 1;
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let built = analyse_file(&rel, &bytes);
        let mut chunks = vec![];
        if let Some(b) = built {
            let vecs: Vec<Vec<i8>> = match emb {
                Some(em) if !b.texts.is_empty() && st.embed_error.is_none() => {
                    let mut out = vec![];
                    for batch in b.texts.chunks(32) {
                        match em.embed(batch) {
                            Ok(v) if v.len() == batch.len() => out.extend(v.into_iter().map(|mut x| {
                                normalize(&mut x);
                                quantize(&x)
                            })),
                            Ok(_) => {
                                st.embed_error = Some("embedder returned a wrong number of vectors".into());
                                break;
                            }
                            Err(e) => {
                                st.embed_error = Some(e);
                                break;
                            }
                        }
                    }
                    out
                }
                Some(_) => vec![],
                None => vec![],
            };
            for (i, (s, e, toks, hash)) in b.chunks.iter().enumerate() {
                let mut tf: HashMap<&str, u16> = HashMap::new();
                for t in toks {
                    let c = tf.entry(t.as_str()).or_insert(0);
                    *c = c.saturating_add(1);
                }
                let mut terms: Vec<(u32, u16)> = tf.into_iter().map(|(t, n)| (ix.term(t), n)).collect();
                terms.sort_unstable();
                chunks.push(Chunk { start: *s as u32, end: *e as u32, len: toks.len() as u32, hash: *hash, terms, vec: vecs.get(i).cloned().unwrap_or_default() });
            }
        }
        files.push(FileRec { rel, size, mtime: mt, chunks });
    }
    st.removed = old.len();
    let changed = st.reindexed > 0 || st.removed > 0;
    ix.files = files;
    if changed || ix.flat.is_empty() {
        ix.rebuild_derived();
    }
    st.files = ix.files.len();
    st.chunks = ix.flat.len();
    st.ms = t0.elapsed().as_millis();
    if changed {
        st.ms = t0.elapsed().as_millis();
    }
    Ok(st)
}

// ------------------------------------------------------------------ search
struct Hit {
    id: u32,
    score: f32,
}

fn bm25(ix: &Index, q: &[String], allowed: &[bool]) -> Vec<(u32, f32)> {
    let n = ix.flat.len() as f32;
    let mut weights: HashMap<u32, f32> = HashMap::new();
    let gm = group_map();
    for t in q {
        if let Some(i) = ix.dict_map.get(t) {
            *weights.entry(*i).or_insert(0.0) += 1.0;
        }
        if let Some(g) = gm.get(t) {
            for m in group_members()[*g].iter().take(14) {
                if m != t {
                    if let Some(i) = ix.dict_map.get(m) {
                        weights.entry(*i).or_insert(0.25);
                    }
                }
            }
        }
    }
    let mut scores: HashMap<u32, f32> = HashMap::new();
    for (t, w) in weights {
        let Some(p) = ix.postings.get(&t) else { continue };
        let df = p.len() as f32;
        let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
        for (id, tf) in p {
            let (_, c) = ix.chunk(*id);
            if !allowed[ix.flat[*id as usize].0 as usize] {
                continue;
            }
            let tf = *tf as f32;
            let norm = 1.2 * (1.0 - 0.75 + 0.75 * c.len as f32 / ix.avg_len);
            *scores.entry(*id).or_insert(0.0) += w * idf * tf * 2.2 / (tf + norm);
        }
    }
    let mut v: Vec<(u32, f32)> = scores.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(100);
    v
}

/// File-level BM25 rank (rank 0 = best) so chunks of files that concentrate the query terms get a boost.
fn file_ranks(ix: &Index, q: &[String], allowed: &[bool]) -> HashMap<u32, usize> {
    let n = ix.files.len() as f32;
    let mut sc: HashMap<u32, f32> = HashMap::new();
    let uniq: HashSet<&String> = q.iter().collect();
    for t in uniq {
        let Some(i) = ix.dict_map.get(t) else { continue };
        let Some(p) = ix.fpost.get(i) else { continue };
        let df = p.len() as f32;
        let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
        for (f, tf) in p {
            if !allowed[*f as usize] {
                continue;
            }
            let tf = *tf as f32;
            let norm = 1.2 * (0.25 + 0.75 * ix.flen[*f as usize] as f32 / ix.avg_flen);
            *sc.entry(*f).or_insert(0.0) += idf * tf * 2.2 / (tf + norm);
        }
    }
    let mut v: Vec<(u32, f32)> = sc.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter().take(50).enumerate().map(|(r, (f, _))| (f, r)).collect()
}

fn vector_search(ix: &Index, qv: &[i8], allowed: &[bool]) -> Vec<(u32, f32)> {
    let mut v: Vec<(u32, f32)> = vec![];
    for (id, (fi, ci)) in ix.flat.iter().enumerate() {
        if !allowed[*fi as usize] {
            continue;
        }
        let c = &ix.files[*fi as usize].chunks[*ci as usize];
        let cv: &Vec<i8> = if ix.hashed() { &ix.hvecs[id] } else { &c.vec };
        if cv.len() != qv.len() {
            continue;
        }
        let s = dot_q(cv, qv);
        if s > 0.12 {
            v.push((id as u32, s));
        }
    }
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(100);
    v
}

fn fuse(lists: &[(&Vec<(u32, f32)>, f32)]) -> Vec<Hit> {
    let mut m: HashMap<u32, f32> = HashMap::new();
    for (l, w) in lists {
        for (rank, (id, _)) in l.iter().enumerate() {
            *m.entry(*id).or_insert(0.0) += w / (60.0 + rank as f32);
        }
    }
    let mut v: Vec<Hit> = m.into_iter().map(|(id, score)| Hit { id, score }).collect();
    v.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.id.cmp(&b.id)));
    v
}

fn snippet(path: &Path, start: usize, end: usize, qset: &HashSet<String>, ctx_lines: usize) -> Vec<(usize, String)> {
    let Ok(bytes) = std::fs::read(path) else { return vec![] };
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let end = end.min(lines.len());
    if start >= end {
        return vec![];
    }
    let mut best = (0usize, start);
    for (i, line) in lines.iter().enumerate().take(end).skip(start) {
        let toks = tokenize(clip(line, LINE_CLIP));
        let mut seen = HashSet::new();
        let score = toks.iter().filter(|t| qset.contains(*t) && seen.insert(*t)).count();
        if score > best.0 {
            best = (score, i);
        }
    }
    let half = ctx_lines / 2;
    let mut s = best.1.saturating_sub(half).max(start);
    let e = (s + ctx_lines).min(end);
    s = e.saturating_sub(ctx_lines).max(start);
    (s..e).map(|i| (i + 1, clip(lines[i].trim_end(), 140).to_string())).collect()
}

// ------------------------------------------------------------------ tool
pub struct CodeSearch {
    index_dir: Option<PathBuf>,
    embedder: Option<Arc<dyn Embedder>>,
    cache: Mutex<HashMap<PathBuf, Index>>,
}

impl CodeSearch {
    pub fn new() -> Self {
        Self { index_dir: None, embedder: None, cache: Mutex::new(HashMap::new()) }
    }
    /// Persist indexes under `dir` (pick a directory outside the repo; one file per searched root).
    pub fn with_index_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.index_dir = Some(dir.into());
        self
    }
    pub fn with_embedder(mut self, e: Arc<dyn Embedder>) -> Self {
        self.embedder = Some(e);
        self
    }
    fn store_path(&self, root: &Path) -> Option<PathBuf> {
        self.index_dir.as_ref().map(|d| d.join(format!("{:016x}.idx", hash64(&root.to_string_lossy()))))
    }
    fn ids(&self) -> (String, usize) {
        match &self.embedder {
            Some(e) => (e.id(), e.dim()),
            None => (HASH_ID.to_string(), HASH_DIM),
        }
    }
}

impl Default for CodeSearch {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for CodeSearch {
    fn name(&self) -> &str {
        "CodeSearch"
    }
    fn description(&self) -> String {
        "Find code by meaning, not just exact text. Describe what you are looking for in natural language or identifiers (English or Arabic), e.g. \"where is the user login handled\". Hybrid ranking (keyword BM25 + semantic vectors) over an incremental local index; results are ranked, deduplicated snippets with path:lines. Use Grep for exact patterns, CodeSearch to locate the right files first. mode: hybrid (default), keyword, semantic.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "query":{"type":"string","description":"What to look for (natural language or identifiers)"},
            "path":{"type":"string","description":"Directory (or file) to search. Defaults to the working directory."},
            "glob":{"type":"string","description":"Only files matching this glob (e.g. \"*.rs\")"},
            "type":{"type":"string","description":"Only files of this type: rust, ts, js, py, go, java, kotlin, c, cpp, md, json, yaml, toml, html, css, sh, swift, ruby, txt, sql, xml, log, dart, php, lua (long spellings such as typescript, text and python work too). Omit it to search every file."},
            "limit":{"type":"number","description":"Max results (default 8, max 30)"},
            "mode":{"type":"string","enum":["hybrid","keyword","semantic"]},
            "snippet_lines":{"type":"number","description":"Lines per snippet (default 8, max 40, 0 = paths only)"},
            "rebuild":{"type":"boolean","description":"Discard and rebuild the index first"}
        },"required":["query"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("path").and_then(Value::as_str).map(str::to_string)
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        vec![match input.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            Some(p) => ctx.resolve(p),
            None => ctx.cwd(),
        }]
    }
    fn max_output_tokens(&self) -> Option<usize> {
        Some(6000)
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let query = str_arg(&input, "query")?;
        let limit = num_arg(&input, "limit").unwrap_or(8).clamp(1, 30) as usize;
        let snip_lines = num_arg(&input, "snippet_lines").unwrap_or(8).clamp(0, 40) as usize;
        let mode = input.get("mode").and_then(Value::as_str).unwrap_or("hybrid");
        if !["hybrid", "keyword", "semantic"].contains(&mode) {
            return Err(ToolError::InvalidInput(format!("unknown mode: {mode}")));
        }
        let (given, note) = match input.get("path").and_then(Value::as_str).filter(|s| !s.is_empty() && *s != "undefined" && *s != "null") {
            Some(p) => {
                let (r, n) = ctx.resolve_or_refuse(p).map_err(ToolError::InvalidInput)?;
                (Some(r), n.unwrap_or_default())
            }
            None => (None, String::new()),
        };
        let cwd = ctx.cwd();
        let target = given.clone().unwrap_or_else(|| cwd.clone());
        if !target.exists() {
            return Err(ToolError::NotFound(format!("Path does not exist: {}", target.display())));
        }
        let (root, only_file) = if target.is_file() { (target.parent().unwrap_or(&target).to_path_buf(), Some(target.clone())) } else { (target.clone(), None) };
        let gl = input.get("glob").and_then(Value::as_str).map(str::to_string);
        let ty = crate::search_tools::type_filter(&input)?;
        let (eid, dim) = self.ids();
        let mut cache = crate::lock_recover(&self.cache);
        if bool_arg(&input, "rebuild").unwrap_or(false) {
            cache.remove(&root);
        }
        if !cache.contains_key(&root) {
            let loaded = self.store_path(&root).and_then(|p| std::fs::read(p).ok()).and_then(|b| deserialize(&b)).filter(|ix| ix.embedder_id == eid && ix.dim == dim);
            cache.insert(root.clone(), loaded.unwrap_or_else(|| Index::new(eid.clone(), dim)));
        }
        let ix = cache.get_mut(&root).unwrap();
        let st = update_index(ix, &root, ctx, self.embedder.as_ref())?;
        if st.reindexed > 0 || st.removed > 0 {
            if let Some(p) = self.store_path(&root) {
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let tmp = p.with_extension("tmp");
                if std::fs::write(&tmp, serialize(ix)).is_ok() {
                    let _ = std::fs::rename(&tmp, &p);
                }
            }
        }
        // file filter
        let allowed: Vec<bool> = ix
            .files
            .iter()
            .map(|f| {
                if let Some(of) = &only_file {
                    return root.join(&f.rel) == *of;
                }
                if let Some(g) = &gl {
                    if !glob::matches_path(g, &f.rel) {
                        return false;
                    }
                }
                if let Some(tg) = ty.as_deref() {
                    if !tg.iter().any(|g| glob::matches_path(g, &f.rel)) {
                        return false;
                    }
                }
                true
            })
            .collect();
        let qt = query_tokens(query);
        let qset: HashSet<String> = qt.iter().cloned().collect();
        let mut notes: Vec<String> = vec![];
        let kw = if mode != "semantic" { bm25(ix, &qt, &allowed) } else { vec![] };
        let mut vs = vec![];
        if mode != "keyword" && !ix.flat.is_empty() {
            let qv: Option<Vec<i8>> = match &self.embedder {
                Some(em) => match em.embed(&[query.to_string()]) {
                    Ok(mut v) if v.len() == 1 && v[0].len() == ix.dim => {
                        normalize(&mut v[0]);
                        Some(quantize(&v[0]))
                    }
                    Ok(_) => {
                        notes.push("embedder returned an unexpected vector; used keyword ranking".into());
                        None
                    }
                    Err(e) => {
                        notes.push(format!("embedder unavailable ({e}); used keyword ranking"));
                        None
                    }
                },
                None => Some(quantize(&ix.query_vec(&qt))),
            };
            if let Some(qv) = qv {
                vs = vector_search(ix, &qv, &allowed);
            }
        }
        if let Some(e) = &st.embed_error {
            notes.push(format!("indexing without embeddings for some files ({e})"));
        }
        let mut ranked = match mode {
            "keyword" => fuse(&[(&kw, 1.0)]),
            "semantic" => fuse(&[(&vs, 1.0)]),
            // the built-in hashed vector is a fuzzy/concept signal, weaker than a learned embedder
            _ => fuse(&[(&kw, 1.0), (&vs, if self.embedder.is_some() { 1.0 } else { 0.5 })]),
        };
        if mode != "semantic" {
            let fr = file_ranks(ix, &qt, &allowed);
            for h in ranked.iter_mut() {
                if let Some(r) = fr.get(&ix.flat[h.id as usize].0) {
                    h.score += 0.6 / (60.0 + *r as f32);
                }
            }
            ranked.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.id.cmp(&b.id)));
        }
        // dedupe: overlapping chunks of a file, identical content elsewhere, per-file cap
        let mut chosen: Vec<(u32, f32)> = vec![];
        let mut per_file: HashMap<u32, usize> = HashMap::new();
        let mut seen_hash: HashMap<u64, usize> = HashMap::new();
        let mut dup_extra: HashMap<u64, usize> = HashMap::new();
        for h in &ranked {
            let (fi, ci) = ix.flat[h.id as usize];
            let c = &ix.files[fi as usize].chunks[ci as usize];
            if seen_hash.contains_key(&c.hash) {
                *dup_extra.entry(c.hash).or_insert(0) += 1;
                continue;
            }
            if chosen.iter().any(|(id, _)| {
                let (f2, c2) = ix.flat[*id as usize];
                f2 == fi && {
                    let o = &ix.files[f2 as usize].chunks[c2 as usize];
                    c.start < o.end && o.start < c.end
                }
            }) {
                continue;
            }
            if *per_file.get(&fi).unwrap_or(&0) >= 2 {
                continue;
            }
            *per_file.entry(fi).or_insert(0) += 1;
            seen_hash.insert(c.hash, chosen.len());
            chosen.push((h.id, h.score));
            if chosen.len() >= limit {
                break;
            }
        }
        let top = chosen.first().map(|c| c.1).unwrap_or(1.0).max(1e-9);
        let show = |p: &Path| -> String {
            match p.strip_prefix(&cwd) {
                Ok(r) if !r.as_os_str().is_empty() => r.to_string_lossy().to_string(),
                _ => p.to_string_lossy().to_string(),
            }
        };
        let mut out = String::new();
        let mut metas = vec![];
        for (n, (id, score)) in chosen.iter().enumerate() {
            let (f, c) = ix.chunk(*id);
            let abs = root.join(&f.rel);
            let (s, e) = (c.start as usize, c.end as usize);
            let rel_score = score / top;
            let sn = if snip_lines > 0 { snippet(&abs, s, e, &qset, snip_lines) } else { vec![] };
            let (l0, l1) = (s + 1, e);
            let extra = dup_extra.get(&c.hash).copied().unwrap_or(0);
            out.push_str(&format!("{}. {}:{}-{}  ({:.2}){}\n", n + 1, show(&abs), l0, l1, rel_score, if extra > 0 { format!("  +{extra} identical elsewhere") } else { String::new() }));
            for (ln, t) in &sn {
                out.push_str(&format!("   {ln:>5}  {t}\n"));
            }
            metas.push(json!({"path":abs.to_string_lossy(),"startLine":l0,"endLine":l1,"score":rel_score,
                "snippet":sn.iter().map(|(l,t)| format!("{l}: {t}")).collect::<Vec<_>>()}));
        }
        let head = format!(
            "CodeSearch \"{}\" ({mode}): {} result(s) from {} files / {} chunks{}",
            clip(query, 80),
            chosen.len(),
            st.files,
            st.chunks,
            if st.reindexed > 0 || st.removed > 0 { format!(", indexed {} changed file(s) in {}ms", st.reindexed, st.ms) } else { String::new() }
        );
        let mut text = if chosen.is_empty() { format!("{head}\nNo results. Try other keywords or a synonym, drop the glob/type filter, or use Grep for an exact pattern.") } else { format!("{head}\n{}", out.trim_end()) };
        for n in notes {
            text.push_str(&format!("\n[{n}]"));
        }
        // `files`/`chunks`/`reindexed` read like flags and like the result list; they are counts of
        // what the index holds and of how many files this call re-indexed. Named for that.
        text.push_str(&note);
        Ok(ToolOutput::ok(text).with_meta(json!({
            "results": metas,
            "mode": mode,
            "indexedFiles": st.files,
            "indexedChunks": st.chunks,
            "reindexedFiles": st.reindexed,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx_for_tests;
    use std::fs;

    #[test]
    fn the_snippet_lines_ceiling_is_in_the_text_the_model_reads() {
        // `snippet_lines` is clamped to 0..=40 in call(). The description gave the default and the
        // 0-means-paths-only case but not the ceiling, so a model asking for 200 lines of context per
        // hit got 40 and was never told its number had been changed.
        let t = CodeSearch::new();
        let d = t.input_schema()["properties"]["snippet_lines"]["description"].as_str().unwrap_or_default().to_string();
        assert!(d.contains("40"), "the ceiling the code applies has to be in the text: {d}");
        assert!(d.contains("default 8") && d.contains("0 = paths only"), "and the parts that were right stay: {d}");
    }

    fn put(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    fn corpus(root: &Path) {
        put(root, "src/auth/session.rs", "// verify the password and create a session token for the user\npub fn sign_in_user(name: &str, password: &str) -> Token {\n    let ok = check_password(name, password);\n    issue_session_token(name)\n}\n");
        put(root, "src/net/client.rs", "pub struct HttpClient;\nimpl HttpClient {\n    pub fn send_request(&self, url: &str) -> Response { todo!() }\n}\n");
        put(root, "src/files/cleanup.rs", "// حذف الملفات المؤقتة من المجلد\npub fn remove_temp_files(dir: &Path) {\n    for f in list(dir) { fs::remove_file(f); }\n}\n");
        put(root, "src/ui/render.rs", "pub fn render_screen(widget: &Widget) { layout(widget); draw(widget); }\n");
        put(root, "ignored/skip.rs", "fn login_secret_password() {}\n");
        put(root, ".gitignore", "ignored/\n");
        put(root, "bin.dat", "abc\0def");
    }

    #[test]
    fn code_search_root_outside_workspace_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let ws = files.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(files.join("agent")).unwrap();
        std::fs::write(files.join("agent").join("h.json"), "{}").unwrap();
        let ctx = ctx_for_tests(&files);
        ctx.set_root_remap(files.clone(), ws.clone());
        let r = crate::Registry::with_builtin();
        let live = files.join("agent").join("h.json");
        let o = r.execute(&ctx, "CodeSearch", json!({"query":"x","path": live.to_str().unwrap()}));
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("outside the workspace"), "{}", o.text);
    }

    #[test]
    fn tokenizer_splits_code_and_normalises_arabic() {
        assert!(tokenize("parseHTTPConfig_v2").contains(&"parsehttpconfig".to_string()) || tokenize("parseHTTPConfig_v2").len() >= 3);
        let t = tokenize("parseConfig");
        assert!(t.contains(&"pars".to_string()) && t.contains(&"config".to_string()), "{t:?}");
        assert_eq!(tokenize("الملفّات"), tokenize("الملفات"));
        assert_eq!(tokenize("أحمد"), tokenize("احمد"));
        assert_eq!(tokenize("إلغاء")[0], tokenize("الغاء")[0]);
    }

    #[test]
    fn finds_by_meaning_and_respects_gitignore() {
        let d = tempfile::tempdir().unwrap();
        corpus(d.path());
        let ctx = ctx_for_tests(d.path());
        let tool = CodeSearch::new();
        let o = tool.call(&ctx, json!({"query":"where is the user login handled"})).unwrap();
        let first = o.text.lines().nth(1).unwrap();
        assert!(first.contains("session.rs"), "{}", o.text);
        assert!(!o.text.contains("ignored/") && !o.text.contains("skip.rs"), "{}", o.text);
        let o = tool.call(&ctx, json!({"query":"send a web request","mode":"semantic"})).unwrap();
        assert!(o.text.lines().nth(1).unwrap().contains("client.rs"), "{}", o.text);
        // Arabic query finds Arabic comment + the English synonym identifier
        let o = tool.call(&ctx, json!({"query":"حذف ملفات"})).unwrap();
        assert!(o.text.lines().nth(1).unwrap().contains("cleanup.rs"), "{}", o.text);
        let o = tool.call(&ctx, json!({"query":"delete files","glob":"*.rs"})).unwrap();
        assert!(o.text.lines().nth(1).unwrap().contains("cleanup.rs"), "{}", o.text);
        // snippet has line numbers
        assert!(o.text.contains("remove_temp_files"), "{}", o.text);
    }

    /// A credential store that is not a dotfile is an ordinary file to the walker: prod.env and
    /// secrets.yaml are neither hidden nor in skip_ext, so the indexer read them and a search handed
    /// their contents back. The index is also written to disk, so the value lands in the index blob
    /// too. The file decides, at the one point the indexer knows which file it is reading.
    #[test]
    fn a_credential_store_never_enters_the_index() {
        let d = tempfile::tempdir().unwrap();
        corpus(d.path());
        put(d.path(), "deploy/prod.env", "DB_PASSWORD=hunter2hunter2\n");
        let ctx = ctx_for_tests(d.path());
        let store = tempfile::tempdir().unwrap();
        let tool = CodeSearch::new().with_index_dir(store.path());
        // The query is echoed in the header line, so the assertion is on results, not on the text.
        let o = tool.call(&ctx, json!({"query":"hunter2hunter2","mode":"keyword"})).unwrap();
        assert!(o.text.contains("0 result(s)"), "a credential store was indexed and returned: {}", o.text);
        // Not only the result: the index is written to disk, so the blob itself has to be clean.
        let blob = String::from_utf8_lossy(&std::fs::read(tool.store_path(d.path()).expect("index dir set")).unwrap()).into_owned();
        assert!(!blob.contains("hunter2hunter2"), "the credential is in the persisted index blob");
        assert!(!blob.contains("prod.env"), "the store is still listed in the index");
        // The index still holds everything else: this must not become a way to switch search off.
        let o = tool.call(&ctx, json!({"query":"session token sign in","mode":"keyword"})).unwrap();
        assert!(o.text.contains("session.rs"), "the index stopped working: {}", o.text);
    }

    /// An index written before this change already holds what it holds, and the token dictionary is
    /// append-only: dropping the file from the file list would leave its words in the blob. So the
    /// format version is bumped and an older blob is refused and rebuilt, not filtered.
    #[test]
    fn an_index_written_before_the_fix_is_rebuilt_not_filtered() {
        let d = tempfile::tempdir().unwrap();
        corpus(d.path());
        put(d.path(), "deploy/prod.env", "DB_PASSWORD=hunter2hunter2\n");
        let store = tempfile::tempdir().unwrap();
        let tool = CodeSearch::new().with_index_dir(store.path());
        let path = tool.store_path(d.path()).expect("index dir set");
        // A blob from the previous build: previous magic, and the credential's words in its dictionary.
        let mut ix = Index::new(HASH_ID.to_string(), HASH_DIM);
        ix.dict.push("hunter2hunter2".to_string());
        ix.dict_map.insert("hunter2hunter2".to_string(), 0);
        let mut blob = serialize(&ix);
        blob[0..4].copy_from_slice(b"RSI1");
        std::fs::write(&path, &blob).unwrap();
        assert!(String::from_utf8_lossy(&blob).contains("hunter2hunter2"));
        // The blob must be refused for the version and for nothing else. The same bytes under the
        // current magic have to load, or a future header change would leave this test green for the
        // wrong reason: it would be testing a parse failure that has nothing to do with RSI1.
        assert!(deserialize(&blob).is_none(), "an RSI1 blob must be refused");
        let mut current = blob.clone();
        current[0..4].copy_from_slice(MAGIC);
        assert!(deserialize(&current).is_some(),
            "the same bytes must load under the current magic, so the refusal above is about the version");
        let ctx = ctx_for_tests(d.path());
        let o = tool.call(&ctx, json!({"query":"session token sign in","mode":"keyword"})).unwrap();
        assert!(o.text.contains("session.rs"), "the index was not rebuilt: {}", o.text);
        let after = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
        assert!(!after.contains("hunter2hunter2"), "the old credential survived in the index blob");
        assert!(!after.contains("prod.env"), "the credential store is still listed in the index");
    }

    #[test]
    fn incremental_update_and_persistence() {
        let d = tempfile::tempdir().unwrap();
        let store = tempfile::tempdir().unwrap();
        corpus(d.path());
        let ctx = ctx_for_tests(d.path());
        let tool = CodeSearch::new().with_index_dir(store.path());
        let o = tool.call(&ctx, json!({"query":"render widget"})).unwrap();
        assert!(o.meta["reindexedFiles"].as_u64().unwrap() >= 4);
        let o = tool.call(&ctx, json!({"query":"render widget"})).unwrap();
        assert_eq!(o.meta["reindexedFiles"], 0, "no work when nothing changed");
        std::thread::sleep(std::time::Duration::from_millis(20));
        put(d.path(), "src/new/zebra.rs", "pub fn zebra_stripes_pattern() {}\n");
        let o = tool.call(&ctx, json!({"query":"zebra stripes"})).unwrap();
        assert_eq!(o.meta["reindexedFiles"], 1);
        assert!(o.text.lines().nth(1).unwrap().contains("zebra.rs"), "{}", o.text);
        fs::remove_file(d.path().join("src/new/zebra.rs")).unwrap();
        let o = tool.call(&ctx, json!({"query":"zebra stripes"})).unwrap();
        assert!(!o.text.contains("zebra.rs"), "{}", o.text);
        // a fresh tool instance loads the persisted index: nothing to reindex
        let tool2 = CodeSearch::new().with_index_dir(store.path());
        let o = tool2.call(&ctx, json!({"query":"render widget"})).unwrap();
        assert_eq!(o.meta["reindexedFiles"], 0, "{}", o.text);
        assert!(o.text.contains("render.rs"));
    }

    #[test]
    fn dedupes_identical_chunks_and_caps_per_file() {
        let d = tempfile::tempdir().unwrap();
        let body = "pub fn compute_checksum(data: &[u8]) -> u32 {\n    data.iter().fold(0, |a, b| a ^ *b as u32)\n}\n";
        put(d.path(), "a/one.rs", body);
        put(d.path(), "b/two.rs", body);
        put(d.path(), "c/three.rs", body);
        let ctx = ctx_for_tests(d.path());
        let o = CodeSearch::new().call(&ctx, json!({"query":"compute checksum"})).unwrap();
        assert_eq!(o.meta["results"].as_array().unwrap().len(), 1, "{}", o.text);
        assert!(o.text.contains("+2 identical elsewhere"), "{}", o.text);
        // long file: results from one file never overlap and are capped at 2
        let mut big = String::new();
        for i in 0..400 {
            big.push_str(&format!("fn handler_{i}() {{ checksum_{i}(); }}\n"));
        }
        put(d.path(), "d/big.rs", &big);
        let o = CodeSearch::new().call(&ctx, json!({"query":"handler checksum","path":"d"})).unwrap();
        assert!(o.meta["results"].as_array().unwrap().len() <= 2, "{}", o.text);
    }

    struct FakeEmb;
    impl Embedder for FakeEmb {
        fn id(&self) -> String {
            "fake".into()
        }
        fn dim(&self) -> usize {
            4
        }
        fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
            Ok(texts.iter().map(|t| {
                let l = t.to_lowercase();
                vec![l.contains("password") as u8 as f32, l.contains("request") as u8 as f32, l.contains("widget") as u8 as f32, 0.1]
            }).collect())
        }
    }
    struct BadEmb;
    impl Embedder for BadEmb {
        fn id(&self) -> String {
            "bad".into()
        }
        fn dim(&self) -> usize {
            4
        }
        fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>, String> {
            Err("offline".into())
        }
    }

    #[test]
    fn custom_embedder_and_graceful_failure() {
        let d = tempfile::tempdir().unwrap();
        corpus(d.path());
        let ctx = ctx_for_tests(d.path());
        let t = CodeSearch::new().with_embedder(Arc::new(FakeEmb));
        let o = t.call(&ctx, json!({"query":"password","mode":"semantic"})).unwrap();
        assert!(o.text.lines().nth(1).unwrap().contains("session.rs"), "{}", o.text);
        let t = CodeSearch::new().with_embedder(Arc::new(BadEmb));
        let o = t.call(&ctx, json!({"query":"render widget"})).unwrap();
        assert!(o.text.contains("render.rs") && o.text.contains("offline"), "{}", o.text);
    }

    #[test]
    fn invalid_inputs() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let t = CodeSearch::new();
        assert!(t.call(&ctx, json!({"query":"x","mode":"nope"})).is_err());
        assert!(t.call(&ctx, json!({"query":"x","path":"missing"})).is_err());
        let o = t.call(&ctx, json!({"query":"nothing here"})).unwrap();
        assert!(o.text.contains("No results"));
    }
}
