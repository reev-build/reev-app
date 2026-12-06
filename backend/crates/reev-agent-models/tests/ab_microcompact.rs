//! A/B of cost-gated microcompact on a multi-turn Arabic/English coding transcript. The model is a mock (synthetic):
//! it asks for 4 large tool results per user turn and answers. Requests are rendered to the Anthropic wire shape
//! and fed to the prefix-cache simulator, so cached/uncached token counts are simulated, not provider-measured.
//! Run `cargo test -p reev-agent-models --features auth --test ab_microcompact -- --nocapture` for the table.
use reev_agent_core::testing::FakeTools;
use reev_agent_core::traits::*;
use reev_agent_core::types::*;
use reev_agent_core::{Engine, EngineConfig, MemStore, MicroCfg, RecallStore};
use reev_agent_models::cache_harness::{segments, CacheSim};
use reev_agent_models::core_adapter::to_wire_messages;
use reev_agent_models::types::ApiType;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PRICE_CACHED: f64 = 0.1;
const PRICE_UNCACHED: f64 = 1.25;
const TURNS: usize = 8;
const STEPS: usize = 4;

#[derive(Default, Clone, Debug)]
struct Stats { requests: usize, tokens: f64, cached: f64, cost: f64, last_tokens: f64, per_turn_tokens: Vec<f64>, rewrites: usize }

struct SimModel { sim: Mutex<CacheSim>, st: Mutex<Stats>, reset_on_user_turn: bool }
fn blob(i: usize) -> String {
    let ar = format!("نتيجة فحص الملف رقم {i}: الدالة دي بتحسب المجموع وبترجع خطأ لو القيمة فاضية. ");
    let en = format!("// file_{i}.rs fn total(xs:&[i64])->i64 {{ xs.iter().sum() }} // line {i} ");
    format!("{}{}", ar.repeat(14), en.repeat(14))
}
impl ModelClient for SimModel {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        if cancel.load(Ordering::SeqCst) { return Ok(StopReason::Cancelled); }
        let last_user_text = req.messages.iter().rposition(|m| m.role == Role::User && m.parts.iter().any(|p| matches!(p, Part::Text { .. })));
        let start = last_user_text.unwrap_or(0);
        let steps_done = req.messages[start..].iter().filter(|m| m.role == Role::Assistant && m.parts.iter().any(|p| matches!(p, Part::ToolCall { .. }))).count();
        let first_of_turn = steps_done == 0;
        let tools: Vec<Value> = req.tools.iter().map(|t| json!({"name":t.name,"description":t.description,"input_schema":t.input_schema})).collect();
        let body = json!({"system": req.system.clone().unwrap_or_default(), "tools": tools, "messages": to_wire_messages(&req.messages)});
        let mut sim = self.sim.lock().unwrap();
        if self.reset_on_user_turn && first_of_turn { *sim = CacheSim::new(4096); } // cache expired while the user was away
        let h = sim.observe("m", ApiType::AnthropicMessages, &body);
        let total = segments(ApiType::AnthropicMessages, &body).iter().map(|s| s.len()).sum::<usize>() as f64 / 4.0;
        let cached = if h.below_minimum { 0.0 } else { h.cached_bytes as f64 / 4.0 };
        let mut st = self.st.lock().unwrap();
        st.requests += 1; st.tokens += total; st.cached += cached; st.cost += cached * PRICE_CACHED + (total - cached) * PRICE_UNCACHED;
        if h.diverged_at.is_some() && st.requests > 1 && !first_of_turn { st.rewrites += 1; }
        if first_of_turn && st.requests > 1 { let l = st.last_tokens; st.per_turn_tokens.push(l); }
        st.last_tokens = total;
        if steps_done < STEPS {
            let id = format!("c{}-{}", start, steps_done);
            emit(ModelEvent::ToolCall(ToolCall { id, name: "echo".into(), input: json!({"t": blob(start * 10 + steps_done)}) }));
            Ok(StopReason::ToolUse)
        } else { emit(ModelEvent::Text("تمام، خلصت. Done.".into())); Ok(StopReason::EndTurn) }
    }
}

fn run(micro: bool, ttl_ms: u64, reset: bool) -> Stats {
    let m = Arc::new(SimModel { sim: Mutex::new(CacheSim::new(4096)), st: Mutex::default(), reset_on_user_turn: reset });
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.cache_ttl_ms = ttl_ms;
    if micro {
        cfg.microcompact = Some(MicroCfg { cfg_for: Arc::new(|_, _| Some(reev_context::cscontext::CostAwareCfg::with_prices(PRICE_CACHED, PRICE_UNCACHED))), store: RecallStore::new() });
    }
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for t in 0..TURNS {
        let text = if t % 2 == 0 { format!("افتح الملفات واشرحلي المشكلة رقم {t}") } else { format!("check module {t} and fix the failing test") };
        if reset { std::thread::sleep(Duration::from_millis(120)); } // user away: past the engine TTL (60 ms), steps inside a turn stay under it
        e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(20)));
    }
    let mut s = m.st.lock().unwrap().clone();
    let l = s.last_tokens; s.per_turn_tokens.push(l);
    s
}

#[test]
fn microcompact_on_vs_off_warm_and_cold_cache() {
    let rows = [("off / warm cache", run(false, 10_000_000, false)), ("on / warm cache", run(true, 10_000_000, false)),
        ("off / cold between turns", run(false, 60, true)), ("on / cold between turns", run(true, 60, true))];
    println!("\n| scenario | requests | tokens/request | prefix-cache hit | relative cost | final-turn context tokens |\n|---|---|---|---|---|---|");
    let base_warm = rows[0].1.cost; let base_cold = rows[2].1.cost;
    for (i, (n, s)) in rows.iter().enumerate() {
        let base = if i < 2 { base_warm } else { base_cold };
        println!("| {n} | {} | {:.0} | {:.1}% | {:.2}x | {:.0} |", s.requests, s.tokens / s.requests as f64, 100.0 * s.cached / s.tokens, s.cost / base, s.per_turn_tokens.last().unwrap());
    }
    for (n, s) in &rows { println!("{n}: per-turn context tokens {:?}", s.per_turn_tokens.iter().map(|x| *x as u64).collect::<Vec<_>>()); }
    assert!(rows.iter().all(|(_, s)| s.requests == TURNS * (STEPS + 1)));
    assert!(rows[3].1.per_turn_tokens.last() < rows[2].1.per_turn_tokens.last(), "clearing must shrink the context when the cache is cold");
}
