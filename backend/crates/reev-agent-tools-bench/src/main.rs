//! Per-tool measurement harness: microseconds and attributable memory, side by side.
//!
//! Why a separate crate: `reev-agent-tools` sets `unsafe_code = "forbid"`, and a counting global
//! allocator is an unsafe impl by definition. Rather than weaken that lint in the crate that
//! touches the filesystem, the allocator lives here, where nothing ships.
//!
//! Why an allocator at all: `VmHWM` from /proc is process-wide, so it answers "how big did this
//! binary get", not "what did this call cost". A per-tool memory column needs the second answer.
//! `measure` reports the peak live bytes a single call reached above its starting level, which is
//! the number that says whether a tool blows up on a large input.
//!
//! Run: `cargo run -p reev-agent-tools-bench --release` (or without --release for a quick look).
//! The numbers are only comparable between runs on the same machine and the same profile.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() {
            let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = System.realloc(p, l, new);
        if !q.is_null() {
            if new >= l.size() {
                let live = LIVE.fetch_add(new - l.size(), Ordering::Relaxed) + (new - l.size());
                PEAK.fetch_max(live, Ordering::Relaxed);
            } else {
                LIVE.fetch_sub(l.size() - new, Ordering::Relaxed);
            }
        }
        q
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

#[derive(Clone, Copy)]
struct Sample {
    micros: u128,
    peak_bytes: usize,
    net_bytes: i64,
    meta_bytes: usize,
    text_bytes: usize,
}

fn measure<T>(f: impl FnOnce() -> T) -> (T, Sample) {
    let before = LIVE.load(Ordering::SeqCst);
    PEAK.store(before, Ordering::SeqCst);
    let t = Instant::now();
    let out = f();
    let micros = t.elapsed().as_micros();
    let after = LIVE.load(Ordering::SeqCst);
    let peak = PEAK.load(Ordering::SeqCst);
    (
        out,
        Sample {
            micros,
            peak_bytes: peak.saturating_sub(before),
            net_bytes: after as i64 - before as i64,
            meta_bytes: 0,
            text_bytes: 0,
        },
    )
}

fn tree(files: usize, lines: usize) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for f in 0..files {
        let dir = d.path().join(format!("pkg{}", f % 20));
        std::fs::create_dir_all(&dir).unwrap();
        let mut body = String::new();
        for l in 0..lines {
            if l % 10 == 0 {
                body.push_str(&format!("fn f{f}_{l}() {{ let needle = {l}; }}\n"));
            } else {
                body.push_str(&format!("// filler line {l} for file {f}\n"));
            }
        }
        std::fs::write(dir.join(format!("f{f}.rs")), body).unwrap();
    }
    d
}

/// Scaling curve: is the peak a fixed cost or a per-file cost? One size cannot tell you - a buffer
/// and a leak look identical at 2000 files. Three sizes can: flat means a buffer, linear means the
/// tool is holding everything it visits.
fn scale() {
    println!("{:<8} {:<26} {:>10} {:>12} {:>12} {:>11} {:>11}", "files", "tool", "median_us", "peak_bytes", "net_bytes", "meta_bytes", "text_bytes");
    for files in [2_000usize, 10_000, 30_000] {
        let d = tree(files, 20);
        let ctx = reev_agent_tools::ctx_for_tests(d.path());
        let reg = reev_agent_tools::Registry::with_builtin();
        for (label, tool, input) in [
            ("Glob", "Glob", serde_json::json!({"pattern": "**/*.rs"})),
            ("Grep", "Grep", serde_json::json!({"pattern": "needle"})),
        ] {
            let _ = reg.execute(&ctx, tool, input.clone());
            let mut samples: Vec<Sample> = Vec::new();
            for _ in 0..3 {
                let (out, mut s) = measure(|| reg.execute(&ctx, tool, input.clone()));
                s.meta_bytes = serde_json::to_string(&out.meta).map(|t| t.len()).unwrap_or(0);
            s.text_bytes = out.text.len();
                samples.push(s);
            }
            samples.sort_by_key(|s| s.micros);
            let m = samples[samples.len() / 2];
            println!("{:<10} {:<26} {:>10} {:>12} {:>12} {:>11} {:>11}", files, label, m.micros, m.peak_bytes, m.net_bytes, m.meta_bytes, m.text_bytes);
        }
    }
}

/// One tool, verbatim: what it actually returns for a directory we built by hand. The bench exists
/// to stop numbers being trusted over output.
fn show_ls() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..40 {
        std::fs::write(d.path().join(format!("file{i:02}.txt")), "x").unwrap();
    }
    std::fs::create_dir_all(d.path().join("sub_a/nested")).unwrap();
    std::fs::create_dir_all(d.path().join("sub_b")).unwrap();
    std::fs::write(d.path().join("sub_a/nested/deep.rs"), "fn x() {}").unwrap();
    let ctx = reev_agent_tools::ctx_for_tests(d.path());
    let reg = reev_agent_tools::Registry::with_builtin();
    let out = reg.execute(&ctx, "LS", serde_json::json!({"path": "."}));
    println!("--- LS text ({} bytes) ---\n{}", out.text.len(), out.text);
    println!("--- LS meta ---\n{}", out.meta);
    let g = reg.execute(&ctx, "Glob", serde_json::json!({"pattern": "**/*"}));
    println!("--- Glob text ({} bytes), first 300 ---\n{}", g.text.len(), &g.text.chars().take(300).collect::<String>());
}


/// Print the full text and meta of the tools whose output must not change when their internals
/// do, so two builds can be diffed byte for byte (`dump > a.txt`, `dump > b.txt`, `diff a b`).
fn dump() {
    let d = tree(2000, 40);
    let ctx = reev_agent_tools::ctx_for_tests(d.path());
    let reg = reev_agent_tools::Registry::with_builtin();
    let cases: Vec<(&str, serde_json::Value)> = vec![
        ("Grep files_with_matches", serde_json::json!({"pattern":"needle","output_mode":"files_with_matches"})),
        ("Grep content", serde_json::json!({"pattern":"needle","output_mode":"content","head_limit":40})),
        ("Grep count", serde_json::json!({"pattern":"needle","output_mode":"count"})),
        ("Grep glob filter", serde_json::json!({"pattern":"needle","glob":"pkg1/**","output_mode":"files_with_matches"})),
        ("Glob rs", serde_json::json!({"pattern":"**/*.rs"})),
        ("Glob all truncated", serde_json::json!({"pattern":"**/*"})),
        ("Glob sub", serde_json::json!({"pattern":"pkg1/*"})),
        ("LS root truncated", serde_json::json!({"path": "."})),
        ("LS subdir", serde_json::json!({"path": "pkg1"})),
        ("LS with ignore", serde_json::json!({"path": ".", "ignore": ["*.rs"]})),
    ];
    for (name, input) in cases {
        let tool = if name.starts_with("Glob") { "Glob" } else if name.starts_with("LS") { "LS" } else { "Grep" };
        let o = reg.execute(&ctx, tool, input);
        let mut meta = o.meta.clone();
        // durationMs is a wall clock reading; it can never match between two runs.
        if let Some(m) = meta.as_object_mut() { m.remove("durationMs"); }
        println!("### {name}\ntext_len={} text_sha={:016x}\n{}\nmeta={}", o.text.len(), fnv(&o.text), o.text, meta);
    }
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn main() {
    if std::env::args().any(|a| a == "ls") {
        show_ls();
        return;
    }
    if std::env::args().any(|a| a == "dump") {
        dump();
        return;
    }
    if std::env::args().any(|a| a == "scale") {
        scale();
        return;
    }
    let d = tree(2000, 40);
    let ctx = reev_agent_tools::ctx_for_tests(d.path());
    let reg = reev_agent_tools::Registry::with_builtin();

    let cases: Vec<(&str, serde_json::Value)> = vec![
        ("Grep files_with_matches", serde_json::json!({"pattern":"needle","output_mode":"files_with_matches"})),
        ("Grep content", serde_json::json!({"pattern":"needle","output_mode":"content"})),
        ("Grep count", serde_json::json!({"pattern":"needle","output_mode":"count"})),
        ("Glob", serde_json::json!({"pattern":"**/*.rs"})),
        ("Read", serde_json::json!({"file_path":"pkg0/f0.rs"})),
        ("LS", serde_json::json!({"path":"."})),
    ];

    println!("{:<26} {:>10} {:>12} {:>12} {:>11} {:>11}  {}", "tool", "median_us", "peak_bytes", "net_bytes", "meta_bytes", "text_bytes", "min..max_us");
    for (label, input) in cases {
        let tool = label.split(' ').next().unwrap();
        let _ = reg.execute(&ctx, tool, input.clone()); // warm caches
        // One discarded warm-up, then 7 measured: the first touch of a freshly generated corpus
        // pays for page-cache misses that have nothing to do with the tool.
        let _ = measure(|| reg.execute(&ctx, tool, input.clone()));
        let mut samples: Vec<Sample> = Vec::new();
        for _ in 0..7 {
            let (out, mut s) = measure(|| reg.execute(&ctx, tool, input.clone()));
            s.meta_bytes = serde_json::to_string(&out.meta).map(|t| t.len()).unwrap_or(0);
            s.text_bytes = out.text.len();
            samples.push(s);
        }
        samples.sort_by_key(|s| s.micros);
        let m = samples[samples.len() / 2];
        let spread = format!("{}..{}", samples[0].micros, samples[samples.len() - 1].micros);
        println!("{:<26} {:>10} {:>12} {:>12} {:>11} {:>11}  {}", label, m.micros, m.peak_bytes, m.net_bytes, m.meta_bytes, m.text_bytes, spread);
    }
}
