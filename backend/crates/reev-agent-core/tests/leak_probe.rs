//! Leak hunt: tool-heavy turns, FileStore, notifier set (like the engine-only soak). Prints RSS + structure sizes.
//! Run: LEAK_TURNS=3000 cargo test --release -p reev-agent-core --test leak_probe -- --ignored --nocapture
use reev_agent_core::*;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok())).unwrap_or(0)
}
struct LoopModel {
    n: AtomicU64,
    tools: u64,
    bytes: usize,
}
impl ModelClient for LoopModel {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        if c.load(Ordering::SeqCst) {
            return Ok(StopReason::Cancelled);
        }
        let n = self.n.fetch_add(1, Ordering::Relaxed);
        if n % (self.tools + 1) < self.tools {
            emit(ModelEvent::Text(format!("step {n}: reading files")));
            emit(ModelEvent::ToolCall(ToolCall { id: format!("c{n}"), name: "echo".into(), input: json!({"text": "x".repeat(self.bytes)}) }));
            Ok(StopReason::ToolUse)
        } else {
            emit(ModelEvent::Text(format!("done {n}")));
            emit(ModelEvent::Usage(Usage { input_tokens: 1000, output_tokens: 50, ..Default::default() }));
            Ok(StopReason::EndTurn)
        }
    }
}

/// Manual leak probe, not part of the CI sweep. Ignored because it drives thousands of turns through a
/// real `FileStore` and takes minutes: run it with
/// `LEAK_TURNS=3000 cargo test --release -p reev-agent-core --test leak_probe -- --ignored --nocapture`.
/// `TOOL_BYTES` sets the tool-result size, `WIN` overrides the context window, `MEM` swaps in the
/// in-memory store.
#[test]
#[ignore]
fn leak_probe() {
    let turns: usize = std::env::var("LEAK_TURNS").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
    let bytes: usize = std::env::var("TOOL_BYTES").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
    let d = std::env::temp_dir().join(format!("leak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let store: Arc<dyn SessionStore> = if std::env::var("MEM").is_ok() { Arc::new(MemStore::new()) } else { Arc::new(FileStore::new(&d).unwrap()) };
    let mut cfg = EngineConfig::new(store, Arc::new(LoopModel { n: AtomicU64::new(0), tools: 3, bytes }), Arc::new(reev_agent_core::testing::FakeTools));
    if let Ok(w) = std::env::var("WIN") {
        cfg.context_window = w.parse().ok();
    }
    let e = Engine::new(cfg);
    let cnt = Arc::new(AtomicU64::new(0));
    let c2 = cnt.clone();
    e.set_notification_handler(Arc::new(move |_m: &str, p: serde_json::Value| {
        c2.fetch_add(1, Ordering::Relaxed);
        let _ = p.to_string();
    }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let step = (turns / 10).max(1);
    let mut last = 0u64;
    for i in 0..turns {
        e.handle("session/send", json!({"sessionId": id, "text": format!("turn {i}")})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(30)));
        if (i + 1) % step == 0 {
            let r = rss_kb();
            let kb = if last == 0 { 0.0 } else { (r as f64 - last as f64) / step as f64 };
            last = r;
            eprintln!("turn {} rss={}KB d={:.1}KB/turn notifs={} {}", i + 1, r, kb, cnt.load(Ordering::Relaxed), e.debug_sizes(&id));
        }
    }
}
