//! Delta T: trace-driven measurement of the delta-L scheduling features (parallel-safe
//! batching + speculative prefetch) through the REAL engine and REAL fs/search/bash tools
//! against a temp repo on disk. The model is reev_agent_core::testing::ScriptedModel, so
//! the traces are scripted; the tool executions are real. Report every number as such.
//!
//! Arms: serial (no batching, no prefetch) | parallel (batching only) | full (delta L).
//!
//! Knobs (env): REPS (default 7, median reported), DELAY_MS (scripted model delay per
//! event; 0 isolates the tool path), TRACE (read|write|all, default all).

use reev_agent_core::testing::ScriptedModel;
use reev_agent_core::traits::{PermissionNeed, ToolContext, ToolOutput, ToolRuntime};
use reev_agent_core::types::{Cancel, Mode, ToolCall, ToolSpec};
use reev_agent_core::{Engine, EngineConfig, MemStore, ModelEvent};
use reev_agent_tools::runtime::{AgentTools, ToolsConfig};
use reev_agent_tools::Registry;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Ablation wrapper: delegates everything to the real AgentTools except the two delta-L
/// surfaces, which can be independently disabled.
struct Ablate {
    inner: AgentTools,
    parallel: bool,
    prefetch: bool,
    /// Simulated extra latency per parallel-safe op (device flash / network stand-in). The
    /// output labels every run that uses it as simulated-latency.
    op_delay_ms: u64,
}
impl ToolRuntime for Ablate {
    fn specs(&self, mode: Mode) -> Vec<ToolSpec> {
        self.inner.specs(mode)
    }
    fn permission(&self, call: &ToolCall, ctx: &ToolContext) -> PermissionNeed {
        self.inner.permission(call, ctx)
    }
    fn is_mutating(&self, call: &ToolCall) -> bool {
        self.inner.is_mutating(call)
    }
    fn is_parallel_safe(&self, call: &ToolCall) -> bool {
        self.parallel && self.inner.is_parallel_safe(call)
    }
    fn prefetch_hints(&self, call: &ToolCall, out: &ToolOutput) -> Vec<String> {
        if self.prefetch { self.inner.prefetch_hints(call, out) } else { vec![] }
    }
    fn prefetch(&self, paths: Vec<String>, ctx: &ToolContext) {
        if self.prefetch {
            self.inner.prefetch(paths, ctx);
        }
    }
    fn sched_stats(&self, session_id: &str) -> Value {
        self.inner.sched_stats(session_id)
    }
    fn execute(&self, call: &ToolCall, ctx: &ToolContext, cancel: &Cancel) -> ToolOutput {
        if self.op_delay_ms > 0 && self.inner.is_parallel_safe(call) {
            // The simulated latency stands in for the disk read; a prefetch-cache hit skips
            // the disk, so it skips the simulated latency too.
            let hit = call.name == "Read" && {
                let sess = self.inner.session(ctx);
                let p = sess.resolve(call.input["file_path"].as_str().unwrap_or(""));
                std::fs::metadata(&p)
                    .ok()
                    .map(|m| {
                        let mt = m
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        sess.prefetch.peek_hit(&p.to_string_lossy(), m.len(), mt)
                    })
                    .unwrap_or(false)
            };
            if !hit {
                std::thread::sleep(Duration::from_millis(self.op_delay_ms));
            }
        }
        self.inner.execute(call, ctx, cancel)
    }
}

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

/// Deterministic repo: a few named files plus filler modules, 64KB each (Read truncates
/// past its token budget, so bigger files only add I/O cost, not output).
fn make_repo(dir: &Path) {
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    let body = |tag: &str| {
        let mut s = format!("// {tag}\npub fn validate_{tag}() -> bool {{\n");
        while s.len() < 64 * 1024 {
            s.push_str("    let _ = compute_hash(payload, nonce, retry_budget); // warm line\n");
        }
        s.push_str("    true\n}\n");
        s
    };
    for f in ["client.rs", "server.rs", "config.rs", "validate.rs"] {
        std::fs::write(src.join(f), body(f)).unwrap();
    }
    for i in 0..36 {
        std::fs::write(src.join(format!("mod_{i}.rs")), body(&format!("mod_{i}"))).unwrap();
    }
    std::fs::write(dir.join("ok.sh"), "sleep 0.05\necho build ok\n").unwrap();
    std::fs::write(
        dir.join("fail.sh"),
        "sleep 0.05\necho 'error[E0308]: mismatched types' >&2\necho '  --> src/server.rs:42:5' >&2\nexit 1\n",
    )
    .unwrap();
}

/// "Find and fix the validation bug": grep/glob exploration, many parallel reads, one edit.
fn read_heavy() -> Vec<Vec<ModelEvent>> {
    vec![
        vec![
            tc("g1", "Glob", json!({"pattern": "src/*.rs"})),
            tc("g2", "Grep", json!({"pattern": "validate_"})),
            tc("g3", "Grep", json!({"pattern": "retry_budget"})),
        ],
        vec![
            tc("r1", "Read", json!({"file_path": "src/validate.rs"})),
            tc("r2", "Read", json!({"file_path": "src/config.rs"})),
            tc("r3", "Read", json!({"file_path": "src/server.rs"})),
            tc("r4", "Read", json!({"file_path": "src/server.rs"})),
            tc("r5", "Read", json!({"file_path": "src/mod_0.rs"})),
            tc("r6", "Read", json!({"file_path": "src/mod_1.rs"})),
        ],
        vec![
            tc("r7", "Read", json!({"file_path": "src/mod_2.rs"})),
            tc("r8", "Read", json!({"file_path": "src/mod_3.rs"})),
            tc("g4", "Grep", json!({"pattern": "compute_hash"})),
        ],
        vec![tc("e1", "Edit", json!({"file_path": "src/validate.rs", "old_string": "true", "new_string": "false"}))],
        vec![tc("b1", "Bash", json!({"command": "sh ok.sh"}))],
        vec![ModelEvent::Text("done".into())],
    ]
}

/// "Add retry to the client": interleaved writes/edits (serial), a failing build whose
/// error points at a file the model then reads (the speculative-prefetch case).
fn write_heavy() -> Vec<Vec<ModelEvent>> {
    vec![
        vec![
            tc("r1", "Read", json!({"file_path": "src/client.rs"})),
            tc("r2", "Read", json!({"file_path": "src/config.rs"})),
        ],
        vec![
            tc("w1", "Write", json!({"file_path": "src/retry.rs", "content": "pub fn retry() {}\n"})),
            tc("e1", "Edit", json!({"file_path": "src/client.rs", "old_string": "let _ = compute_hash", "new_string": "let _ = retry_compute"})),
        ],
        vec![
            tc("e2", "Edit", json!({"file_path": "src/config.rs", "old_string": "let _ = compute_hash", "new_string": "let _ = retry_config"})),
            tc("w2", "Write", json!({"file_path": "src/retry_test.rs", "content": "#[test] fn t() {}\n"})),
        ],
        vec![tc("b1", "Bash", json!({"command": "sh fail.sh"}))],
        vec![
            tc("r3", "Read", json!({"file_path": "src/server.rs"})),
            tc("e3", "Edit", json!({"file_path": "src/server.rs", "old_string": "let _ = compute_hash", "new_string": "let _ = retry_hash"})),
        ],
        vec![tc("b2", "Bash", json!({"command": "sh ok.sh"}))],
        vec![ModelEvent::Text("done".into())],
    ]
}

fn rand_suffix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64
}

fn run_once(trace: &[Vec<ModelEvent>], parallel: bool, prefetch: bool, delay_ms: u64, op_delay_ms: u64) -> (u128, Value) {
    let dir = std::env::temp_dir().join(format!("spec-bench-{}-{}", std::process::id(), rand_suffix()));
    make_repo(&dir);
    let mut model = ScriptedModel::new(trace.to_vec());
    model.delay_ms = delay_ms;
    let tools = Ablate {
        inner: AgentTools::new(
            Registry::with_builtin(),
            ToolsConfig { allow: vec!["*".into()], ..Default::default() },
        ),
        parallel,
        prefetch,
        op_delay_ms,
    };
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(model), Arc::new(tools)));
    let sid = e.handle("session/create", json!({"cwd": dir})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let t0 = Instant::now();
    e.handle("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
    assert!(e.wait_idle(&sid, Duration::from_secs(120)), "turn did not finish");
    let wall = t0.elapsed().as_micros();
    let ev = e.handle("session/events", json!({"sessionId": sid})).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    (wall, ev)
}

fn main() {
    let reps: usize = std::env::var("REPS").ok().and_then(|v| v.parse().ok()).unwrap_or(7);
    let delay_ms: u64 = std::env::var("DELAY_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let which = std::env::var("TRACE").unwrap_or_else(|_| "all".into());
    let mut traces: Vec<(&str, Vec<Vec<ModelEvent>>)> = vec![];
    if which != "write" {
        traces.push(("read", read_heavy()));
    }
    if which != "read" {
        traces.push(("write", write_heavy()));
    }
    // OP_DELAY_MS injects a simulated per-op latency for parallel-safe ops (stand-in for
    // device flash and remote/network tools). Sweep it: batching benefit scales with op latency.
    let op_delays: Vec<u64> = std::env::var("OP_DELAY_MS")
        .map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .unwrap_or_else(|_| vec![0]);
    let arms = [("serial", false, false), ("parallel", true, false), ("full", true, true)];

    println!("{{\"simulated\": \"scripted traces via ScriptedModel; real engine + tools on host; wall = session/send -> idle; op_delay_ms>0 = simulated per-op latency\", \"delay_ms\": {delay_ms}, \"reps\": {reps}}}");
    for op_delay in op_delays {
    for (tname, trace) in &traces {
        for (aname, par, pf) in &arms {
            let mut walls = vec![];
            let mut batches = 0u64;
            let mut batched = 0u64;
            let mut sched = Value::Null;
            let mut calls = 0u64;
            for _ in 0..reps {
                let (w, ev) = run_once(trace, *par, *pf, delay_ms, op_delay);
                walls.push(w);
                for e in ev["events"].as_array().cloned().unwrap_or_default() {
                    if e["type"] == "turn.completed" {
                        batches += e["data"]["batches"].as_u64().unwrap_or(0);
                        batched += e["data"]["batchedCalls"].as_u64().unwrap_or(0);
                        sched = e["data"]["sched"].clone();
                    }
                    if e["type"] == "tool.started" {
                        calls += 1;
                    }
                }
            }
            walls.sort();
            let med = walls[walls.len() / 2] as f64 / 1000.0;
            let min = walls[0] as f64 / 1000.0;
            println!(
                "{}",
                json!({
                    "trace": tname, "arm": aname,
                    "wall_median_ms": (med * 10.0).round() / 10.0,
                    "wall_min_ms": (min * 10.0).round() / 10.0,
                    "tool_calls_per_rep": calls / reps as u64,
                    "batches_per_rep": batches / reps as u64,
                    "batched_calls_per_rep": batched / reps as u64,
                    "prefetch": sched,
                    "op_delay_ms": op_delay,
                })
            );
        }
    }
    }
}
