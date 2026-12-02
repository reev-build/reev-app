//! Consent-based, content-free session recorder. Writes one JSON line per model request and per tool call:
//! timings, token counts, cache read/write, tool names and sizes. Never writes message text, tool arguments,
//! tool output, file paths or the system prompt. Arguments are reduced to a salted 64-bit hash so repeated calls
//! can be counted without recording what they were. Off unless `consent` is true.
//!
//! The summary (`summarize`) turns a log into the numbers the research assumed: idle-gap distribution, cache hit
//! ratio, steps where the cached prefix changed, tool mix, tool latencies and re-call rate.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Write;

/// Schema version written on the first line.
pub const SCHEMA: u32 = 1;
/// Idle gap (seconds) above which the default 5-minute cache has expired.
pub const TTL_5M_S: f64 = 300.0;

#[derive(Clone, Debug, Default)]
pub struct RequestRec {
    /// Wall clock at request start, milliseconds.
    pub start_ms: u64,
    /// Wall clock when the response finished, milliseconds.
    pub end_ms: u64,
    pub model: String,
    /// Effort or thinking level label ("low", "high", ...), empty if none.
    pub effort: String,
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_creation_tokens: u64,
    pub output_tokens: u64,
    pub message_count: u32,
    pub tool_count: u32,
    /// Hash of the tools block and of the system prompt, to detect prefix changes without storing them.
    pub tools_hash: u64,
    pub system_hash: u64,
    /// True for requests made by the engine for compaction or titles rather than the main loop.
    pub side_request: bool,
    /// Milliseconds spent connecting (DNS + TCP + TLS) before the request could be sent.
    /// 0 when the connection was reused (warm pool) or unknown.
    pub connect_ms: u64,
    /// Milliseconds from request sent to the first response byte (TTFB). 0 when unknown.
    pub ttfb_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ToolRec {
    pub name: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub args_bytes: u64,
    pub result_bytes: u64,
    pub is_error: bool,
    /// Hash of the arguments (use `Recorder::hash_args`), 0 if unknown.
    pub args_hash: u64,
}

pub struct Recorder<W: Write> {
    out: W,
    consent: bool,
    salt: [u8; 16],
    wrote_header: bool,
}

impl<W: Write> Recorder<W> {
    /// `consent` must come from an explicit user setting. With `false` nothing is ever written.
    pub fn new(out: W, consent: bool, salt: [u8; 16]) -> Self {
        Recorder { out, consent, salt, wrote_header: false }
    }
    pub fn hash_args(&self, args: &str) -> u64 {
        let mut h = Sha256::new();
        h.update(self.salt);
        h.update(args.as_bytes());
        u64::from_be_bytes(h.finalize()[..8].try_into().unwrap())
    }
    fn line(&mut self, v: Value) {
        if !self.consent {
            return;
        }
        if !self.wrote_header {
            let _ = writeln!(self.out, "{}", json!({"t": "header", "schema": SCHEMA}));
            self.wrote_header = true;
        }
        let _ = writeln!(self.out, "{v}");
    }
    pub fn request(&mut self, r: &RequestRec) {
        self.line(json!({"t":"req","start":r.start_ms,"end":r.end_ms,"model":r.model,"effort":r.effort,
            "in":r.input_tokens,"cr":r.cache_read_tokens,"cw":r.cache_creation_tokens,"out":r.output_tokens,
            "msgs":r.message_count,"tools":r.tool_count,"th":r.tools_hash,"sh":r.system_hash,"side":r.side_request,
            "cms":r.connect_ms,"tfb":r.ttfb_ms}));
    }
    pub fn tool(&mut self, r: &ToolRec) {
        self.line(json!({"t":"tool","name":r.name,"start":r.start_ms,"end":r.end_ms,"ab":r.args_bytes,"rb":r.result_bytes,
            "err":r.is_error,"ah":r.args_hash}));
    }
    /// The context gate cleared a tool result. Content-free: only the tool name, the salted args hash, the
    /// cleared size and the result's age in requests. A later tool line with the same (name, ah) is a re-fetch
    /// of something that was cleared: the quality-risk signal for clearing.
    pub fn clear(&mut self, c: &ClearRec) {
        self.line(json!({"t":"clear","name":c.name,"ah":c.args_hash,"tok":c.tokens,"age":c.age_requests}));
    }
}

#[derive(Clone, Debug, Default)]
pub struct ClearRec {
    pub name: String,
    /// Hash of the original call's arguments (same scheme as ToolRec::args_hash).
    pub args_hash: u64,
    /// Tokens removed from the model's view.
    pub tokens: u64,
    /// Requests between the result arriving and being cleared.
    pub age_requests: u32,
}

#[derive(Debug, Default, Clone)]
pub struct Summary {
    pub requests: usize,
    pub side_requests: usize,
    pub tool_calls: usize,
    /// Seconds between the end of a main-loop request and the start of the next one.
    pub gaps_s: Vec<f64>,
    pub idle_share_5m: f64,
    pub gap_p50: f64,
    pub gap_p90: f64,
    pub gap_p99: f64,
    /// cache_read / (cache_read + cache_creation + input) over main-loop requests.
    pub cache_hit_ratio: f64,
    /// Main-loop requests whose tools or system hash differs from the previous one (cache rebuilt).
    pub prefix_changes: usize,
    /// Requests that wrote a lot to the cache (cache_creation above half of the total input): rebuilds and cold starts.
    pub rebuild_requests: usize,
    pub effort_changes: usize,
    pub tool_mix: Vec<(String, usize)>,
    pub tool_latency_p50_ms: HashMap<String, u64>,
    pub tool_latency_p95_ms: HashMap<String, u64>,
    /// Share of tool calls whose (name, args hash) appeared earlier in the session.
    pub recall_rate: f64,
    pub error_rate: f64,
    /// Tool results the context gate cleared during the session.
    pub cleared_results: usize,
    /// Cleared results whose (name, args hash) was called again later: the agent needed what was cleared.
    pub refetch_after_clear: usize,
    /// refetch_after_clear / cleared_results.
    pub refetch_rate: f64,
    /// Explicit recall() tool calls (the model asked for cleared content back).
    pub recall_calls: usize,
    /// Requests with a known TTFB, and its p50/p95 in milliseconds: the user-visible
    /// first-token latency. TTFB includes queuing and prefill, so it moves with cache hits.
    pub ttfb_known: usize,
    pub ttfb_p50_ms: u64,
    pub ttfb_p95_ms: u64,
    /// Requests that paid a connect (cms > 0) and the p50/p95 of connect time: how often
    /// the pool was cold and what the handshake costs on this network.
    pub connect_paid: usize,
    pub connect_p50_ms: u64,
    pub connect_p95_ms: u64,
}

fn q(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[(((v.len() - 1) as f64) * p).round() as usize]
}

pub fn summarize(log: &str) -> Summary {
    let mut s = Summary::default();
    type SummState = (Option<u64>, Option<(u64, u64)>, Option<u64>, Option<String>);
    let (mut last_end, mut last_th, mut last_sh, mut last_eff): SummState = (None, None, None, None);
    let _ = &mut last_sh;
    let (mut cr, mut cw, mut inp) = (0u64, 0u64, 0u64);
    let mut lat: HashMap<String, Vec<f64>> = HashMap::new();
    let mut mix: HashMap<String, usize> = HashMap::new();
    let mut seen: std::collections::HashSet<(String, u64)> = Default::default();
    let mut cleared: std::collections::HashSet<(String, u64)> = Default::default();
    let (mut recalls, mut errs) = (0usize, 0usize);
    let (mut ttfbs, mut conns): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
    for l in log.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
        let g = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
        match v.get("t").and_then(Value::as_str) {
            Some("req") => {
                if v.get("side").and_then(Value::as_bool).unwrap_or(false) {
                    s.side_requests += 1;
                    continue;
                }
                s.requests += 1;
                if let Some(e) = last_end {
                    s.gaps_s.push(g("start").saturating_sub(e) as f64 / 1000.0);
                }
                last_end = Some(g("end"));
                let pair = (g("th"), g("sh"));
                if let Some(p) = last_th {
                    if p != pair {
                        s.prefix_changes += 1;
                    }
                }
                last_th = Some(pair);
                let eff = v.get("effort").and_then(Value::as_str).unwrap_or("").to_string();
                if let Some(p) = &last_eff {
                    if *p != eff {
                        s.effort_changes += 1;
                    }
                }
                last_eff = Some(eff);
                cr += g("cr");
                cw += g("cw");
                inp += g("in");
                if g("cw") * 2 > g("in") + g("cr") + g("cw") {
                    s.rebuild_requests += 1;
                }
                if g("tfb") > 0 {
                    ttfbs.push(g("tfb") as f64);
                }
                if g("cms") > 0 {
                    conns.push(g("cms") as f64);
                }
            }
            Some("clear") => {
                let name = v.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                cleared.insert((name, g("ah")));
                s.cleared_results += 1;
            }
            Some("tool") => {
                s.tool_calls += 1;
                let name = v.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                *mix.entry(name.clone()).or_default() += 1;
                lat.entry(name.clone()).or_default().push(g("end").saturating_sub(g("start")) as f64);
                if v.get("err").and_then(Value::as_bool).unwrap_or(false) {
                    errs += 1;
                }
                let ah = g("ah");
                if ah != 0 && !seen.insert((name.clone(), ah)) {
                    recalls += 1;
                }
                if name == "recall" {
                    s.recall_calls += 1;
                } else if ah != 0 && cleared.contains(&(name.clone(), ah)) {
                    s.refetch_after_clear += 1;
                }
            }
            _ => {}
        }
    }
    let mut gaps = s.gaps_s.clone();
    s.idle_share_5m = if gaps.is_empty() { 0.0 } else { gaps.iter().filter(|&&x| x > TTL_5M_S).count() as f64 / gaps.len() as f64 };
    s.gap_p50 = q(&mut gaps, 0.5);
    s.gap_p90 = q(&mut gaps, 0.9);
    s.gap_p99 = q(&mut gaps, 0.99);
    let tot = (cr + cw + inp).max(1);
    s.cache_hit_ratio = cr as f64 / tot as f64;
    let mut mv: Vec<(String, usize)> = mix.into_iter().collect();
    mv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    s.tool_mix = mv;
    for (k, mut v) in lat {
        s.tool_latency_p50_ms.insert(k.clone(), q(&mut v, 0.5) as u64);
        s.tool_latency_p95_ms.insert(k, q(&mut v, 0.95) as u64);
    }
    s.recall_rate = if s.tool_calls > 0 { recalls as f64 / s.tool_calls as f64 } else { 0.0 };
    s.error_rate = if s.tool_calls > 0 { errs as f64 / s.tool_calls as f64 } else { 0.0 };
    s.refetch_rate = if s.cleared_results > 0 { s.refetch_after_clear as f64 / s.cleared_results as f64 } else { 0.0 };
    s.ttfb_known = ttfbs.len();
    s.ttfb_p50_ms = q(&mut ttfbs, 0.5) as u64;
    s.ttfb_p95_ms = q(&mut ttfbs, 0.95) as u64;
    s.connect_paid = conns.len();
    s.connect_p50_ms = q(&mut conns, 0.5) as u64;
    s.connect_p95_ms = q(&mut conns, 0.95) as u64;
    s
}

/// Real gaps for `trace::Gaps` (replaces the assumed generator in ttl_bench).
pub fn gaps_from_log(log: &str) -> Vec<f64> {
    summarize(log).gaps_s
}

/// Load the install-wide recorder salt, creating it on first use. Entropy is std-only (time, pid, a stack
/// address) mixed with SHA-256; the salt only needs to differ per install, not to be cryptographic.
pub fn load_or_create_salt(path: &std::path::Path) -> std::io::Result<[u8; 16]> {
    if let Ok(b) = std::fs::read(path) {
        if b.len() >= 16 {
            let mut s = [0u8; 16];
            s.copy_from_slice(&b[..16]);
            return Ok(s);
        }
    }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let marker = 0u8;
    let mut h = Sha256::new();
    h.update(t.to_be_bytes());
    h.update(std::process::id().to_be_bytes());
    h.update((&marker as *const u8 as usize).to_be_bytes());
    let d = h.finalize();
    let mut s = [0u8; 16];
    s.copy_from_slice(&d[..16]);
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::write(path, s)?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(start: u64, end: u64, cr: u64, cw: u64, th: u64, eff: &str) -> RequestRec {
        RequestRec { start_ms: start, end_ms: end, model: "m".into(), effort: eff.into(), input_tokens: 50, cache_read_tokens: cr, cache_creation_tokens: cw, output_tokens: 200, message_count: 5, tool_count: 12, tools_hash: th, system_hash: 7, side_request: false, connect_ms: 0, ttfb_ms: 0 }
    }

    #[test]
    fn no_consent_writes_nothing() {
        let mut buf: Vec<u8> = vec![];
        let mut r = Recorder::new(&mut buf, false, [1; 16]);
        r.request(&req(0, 1000, 0, 100, 1, ""));
        r.tool(&ToolRec { name: "Read".into(), ..Default::default() });
        assert!(buf.is_empty());
    }

    #[test]
    fn ttfb_and_connect_stats() {
        let mut buf: Vec<u8> = vec![];
        let mut r = Recorder::new(&mut buf, true, [1; 16]);
        let mut a = req(0, 3000, 0, 100, 1, "");
        a.connect_ms = 800;
        a.ttfb_ms = 1200;
        r.request(&a);
        let mut b = req(4000, 6000, 100, 0, 1, "");
        b.ttfb_ms = 400; // warm pool: no connect
        r.request(&b);
        let s = summarize(std::str::from_utf8(&buf).unwrap());
        assert_eq!(s.ttfb_known, 2);
        assert_eq!(s.ttfb_p50_ms, 1200);
        assert_eq!(s.connect_paid, 1);
        assert_eq!(s.connect_p50_ms, 800);
    }

    #[test]
    fn log_holds_no_content_and_summarizes() {
        let mut buf: Vec<u8> = vec![];
        {
            let mut r = Recorder::new(&mut buf, true, [9; 16]);
            let secret = "/home/user/secret-project/keys.txt";
            let ah = r.hash_args(secret);
            r.request(&req(0, 4_000, 0, 9_000, 1, "high"));
            r.tool(&ToolRec { name: "Read".into(), start_ms: 4_000, end_ms: 4_030, args_bytes: secret.len() as u64, result_bytes: 5000, is_error: false, args_hash: ah });
            r.request(&req(10_000, 14_000, 9_000, 300, 1, "high"));
            r.tool(&ToolRec { name: "Read".into(), start_ms: 14_000, end_ms: 14_050, args_bytes: 30, result_bytes: 5000, is_error: false, args_hash: ah });
            // user away 20 minutes, tools changed (an MCP server connected), effort changed
            r.request(&req(1_214_000, 1_218_000, 0, 9_500, 2, "low"));
            r.request(&RequestRec { side_request: true, start_ms: 1_219_000, end_ms: 1_220_000, ..Default::default() });
        }
        let text = String::from_utf8(buf).unwrap();
        assert!(!text.contains("secret") && !text.contains("keys.txt") && !text.contains("/home"));
        let s = summarize(&text);
        assert_eq!(s.requests, 3);
        assert_eq!(s.side_requests, 1);
        assert_eq!(s.tool_calls, 2);
        assert_eq!(s.gaps_s.len(), 2);
        assert!((s.gaps_s[0] - 6.0).abs() < 1e-9 && (s.gaps_s[1] - 1200.0).abs() < 1e-9);
        assert!((s.idle_share_5m - 0.5).abs() < 1e-9);
        assert_eq!(s.prefix_changes, 1);
        assert_eq!(s.effort_changes, 1);
        assert_eq!(s.rebuild_requests, 2); // cold start and the rebuild after the change
        assert!((s.recall_rate - 0.5).abs() < 1e-9);
        assert_eq!(s.tool_mix[0], ("Read".to_string(), 2));
        assert_eq!(s.tool_latency_p50_ms["Read"], 50); // nearest rank, rounds up on ties
        assert!(s.cache_hit_ratio > 0.2 && s.cache_hit_ratio < 0.5);
        assert_eq!(gaps_from_log(&text).len(), 2);
    }

    #[test]
    fn clear_events_feed_the_refetch_rate() {
        let mut buf: Vec<u8> = vec![];
        {
            let mut r = Recorder::new(&mut buf, true, [3; 16]);
            let ah = r.hash_args("/src/main.rs");
            r.tool(&ToolRec { name: "Read".into(), args_hash: ah, ..Default::default() });
            r.clear(&ClearRec { name: "Read".into(), args_hash: ah, tokens: 4200, age_requests: 9 });
            // the agent reads the same file again after the clear: a re-fetch
            r.tool(&ToolRec { name: "Read".into(), args_hash: ah, ..Default::default() });
            // and once asks for cleared content explicitly
            r.tool(&ToolRec { name: "recall".into(), args_hash: r.hash_args("abc123"), ..Default::default() });
        }
        let text = String::from_utf8(buf).unwrap();
        assert!(!text.contains("main.rs"), "clear lines hold no content");
        let s = summarize(&text);
        assert_eq!(s.cleared_results, 1);
        assert_eq!(s.refetch_after_clear, 1);
        assert!((s.refetch_rate - 1.0).abs() < 1e-9);
        assert_eq!(s.recall_calls, 1);
    }

    #[test]
    fn clear_respects_consent() {
        let mut buf: Vec<u8> = vec![];
        let mut r = Recorder::new(&mut buf, false, [1; 16]);
        r.clear(&ClearRec { name: "Read".into(), args_hash: 7, tokens: 100, age_requests: 2 });
        assert!(buf.is_empty());
    }

    #[test]
    fn salt_is_stable_and_created_once() {
        let dir = std::env::temp_dir().join(format!("reev-salt-test-{}", std::process::id()));
        let p = dir.join("recorder.salt");
        let _ = std::fs::remove_file(&p);
        let a = load_or_create_salt(&p).unwrap();
        let b = load_or_create_salt(&p).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, [0u8; 16]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn salt_changes_hash_and_bad_lines_are_skipped() {
        let a = Recorder::new(Vec::<u8>::new(), true, [1; 16]).hash_args("x");
        let b = Recorder::new(Vec::<u8>::new(), true, [2; 16]).hash_args("x");
        assert_ne!(a, b);
        let s = summarize("not json\n{\"t\":\"req\",\"start\":0,\"end\":10}\n\n");
        assert_eq!(s.requests, 1);
    }
}
