//! Replays a synthetic coding session (real Rust source files as tool output, doc comments as assistant prose)
//! and measures bytes on the wire for each bandwidth strategy. `cargo run --release -p reev-protocol --example bandwidth_bench -- ../`
use reev_protocol::bandwidth::*;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn walk(p: &Path, out: &mut Vec<String>) {
    if let Ok(rd) = fs::read_dir(p) {
        let mut v: Vec<_> = rd.flatten().collect();
        v.sort_by_key(|e| e.path());
        for e in v {
            let p = e.path();
            if p.is_dir() {
                if !p.ends_with("target") { walk(&p, out) }
            } else if p.extension().map_or(false, |x| x == "rs") {
                if let Ok(s) = fs::read_to_string(&p) {
                    if s.len() > 3000 { out.push(s) }
                }
            }
        }
    }
}

fn main() {
    let root = std::env::args().nth(1).unwrap_or_else(|| "..".into());
    let mut files = vec![];
    walk(Path::new(&root), &mut files);
    assert!(files.len() > 20, "need source files");
    let prose: Vec<String> = files.iter().flat_map(|f| f.lines().filter(|l| l.trim_start().starts_with("//") && l.len() > 40).map(|l| l.trim_start().trim_start_matches('/').trim().to_string()).collect::<Vec<_>>()).collect();
    println!("source files: {}, prose lines: {}", files.len(), prose.len());
    let turns = 60usize;
    let p_open = 0.2;
    let mut frames: Vec<Value> = vec![]; // live frames, full outputs
    let mut rows_full: Vec<Value> = vec![];
    let mut seq = 0u64;
    let mut rid = 0u64;
    let mut pi = 0usize;
    for t in 0..turns {
        // assistant text streamed as deltas of ~3 words
        rid += 1;
        let row = json!({"rowId":rid,"kind":"assistantText","text":""});
        seq += 1;
        frames.push(json!({"topic":"conversation","seq":seq,"frame":{"kind":"delta","delta":{"op":"row.appended","row":row}}}));
        let mut text = String::new();
        for _ in 0..3 {
            let line = &prose[pi % prose.len()];
            pi += 7;
            for chunk in line.split_inclusive(' ').collect::<Vec<_>>().chunks(3) {
                let c: String = chunk.concat();
                text.push_str(&c);
                seq += 1;
                frames.push(json!({"topic":"conversation","seq":seq,"frame":{"kind":"delta","delta":{"op":"row.delta","rowId":rid,"path":"text","append":c}}}));
            }
        }
        rows_full.push(json!({"rowId":rid,"kind":"assistantText","text":text}));
        // tool call with real file output
        rid += 1;
        let f = &files[(t * 5 + 3) % files.len()];
        let len = (2000 + (t * 977) % 10000).min(f.len());
        let mut cut = len;
        while !f.is_char_boundary(cut) { cut -= 1 }
        let out = &f[..cut];
        let call = json!({"rowId":rid,"kind":"toolCall","toolName":"read_file","status":"completed","input":{"path":format!("crates/x{}/src/lib.rs", t % 9)},"output":{"text":out}});
        seq += 1;
        frames.push(json!({"topic":"conversation","seq":seq,"frame":{"kind":"delta","delta":{"op":"row.upserted","row":call}}}));
        rows_full.push(call);
        seq += 1;
        frames.push(json!({"topic":"conversation","seq":seq,"frame":{"kind":"delta","delta":{"op":"state.updated","patch":{"usage":{"inputTokens":5000+t*900,"outputTokens":200+t*10,"cachedTokens":4000+t*850},"revision":seq}}}}));
    }
    // lazy variants
    let mut store = BlobStore::default();
    let mut frames_lazy = frames.clone();
    for f in frames_lazy.iter_mut() {
        if let Some(r) = f.pointer_mut("/frame/delta/row") {
            elide_row(r, 1500, 400, &mut store);
        }
    }
    let rows_lazy: Vec<Value> = rows_full.iter().cloned().map(|mut r| { elide_row(&mut r, 1500, 400, &mut store); r }).collect();

    let ser = |fs: &[Value]| -> Vec<Vec<u8>> { fs.iter().map(|f| f.to_string().into_bytes()).collect() };
    let live = |bytes: &[Vec<u8>]| -> [usize; 5] {
        let raw: usize = bytes.iter().map(|b| b.len()).sum();
        let pf: usize = bytes.iter().map(|b| compress_frame(b, b"").unwrap().len()).sum();
        let pfd: usize = bytes.iter().map(|b| compress_frame(b, dict_bytes()).unwrap().len()).sum();
        let mut e = StreamEncoder::new(b"");
        let st: usize = bytes.iter().map(|b| e.encode(b).len()).sum();
        let mut e = StreamEncoder::new(dict_bytes());
        let std_: usize = bytes.iter().map(|b| e.encode(b).len()).sum();
        [raw, pf, pfd, st, std_]
    };
    let full = live(&ser(&frames));
    let lazy = live(&ser(&frames_lazy));
    // on-demand fetches: p_open of elided outputs, fetched whole (range responses, stream-compressed)
    let mut fetch_raw = 0usize;
    let mut fetch_c = 0usize;
    let mut e = StreamEncoder::new(dict_bytes());
    let mut n_el = 0;
    for r in &rows_lazy {
        if r.pointer("/output/elided").is_some() {
            n_el += 1;
            if (n_el as f64 * p_open).fract() < p_open && ((n_el as f64 * p_open) as usize) != (((n_el - 1) as f64 * p_open) as usize) {
                let id = r["output"]["id"].as_str().unwrap();
                let (t, _) = store.range(id, 0, usize::MAX).unwrap();
                let msg = json!({"id":id,"offset":0,"text":t}).to_string();
                fetch_raw += msg.len();
                fetch_c += e.encode(msg.as_bytes()).len();
            }
        }
    }
    let names = ["raw JSON", "deflate/frame", "deflate/frame+dict", "deflate stream", "deflate stream+dict"];
    println!("\n### Live session ({} frames, {} turns), bytes sent host->phone\n", frames.len(), turns);
    println!("| strategy | full outputs | lazy outputs (no fetches) | lazy + {}% expanded | vs raw full |", (p_open * 100.0) as u32);
    println!("|---|---|---|---|---|");
    for i in 0..5 {
        let fetch = if i == 0 { fetch_raw } else { fetch_c };
        println!("| {} | {} | {} | {} | {:.1}% |", names[i], full[i], lazy[i], lazy[i] + fetch, 100.0 * (lazy[i] + fetch) as f64 / full[0] as f64);
    }
    // resume snapshot after reconnect
    let snap = |rows: &[Value]| -> Vec<u8> { json!({"rows":{"window":rows,"totalCount":rows.len()},"seq":seq}).to_string().into_bytes() };
    let sf = snap(&rows_full);
    let sl = snap(&rows_lazy);
    let z = |b: &[u8]| compress_frame(b, dict_bytes()).unwrap().len();
    println!("\n### Resume snapshot after reconnect ({} rows)\n", rows_full.len());
    println!("| snapshot | bytes | vs full raw |\n|---|---|---|");
    for (n, b) in [("full, raw", sf.len()), ("full, deflate+dict", z(&sf)), ("lazy, raw", sl.len()), ("lazy, deflate+dict", z(&sl))] {
        println!("| {} | {} | {:.1}% |", n, b, 100.0 * b as f64 / sf.len() as f64);
    }
    println!("\navg frame raw bytes: {:.0}; text delta frames dominate count.", full[0] as f64 / frames.len() as f64);
}
