//! Opt-in history-context hook: a fake provider stands in for the index.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Rec {
    reqs: Mutex<Vec<Vec<(String, Option<String>, String)>>>,
}
impl ModelClient for Rec {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let v: Vec<_> = req.messages.iter().map(|m| (format!("{:?}", m.role), m.kind.clone(), m.text())).collect();
        let last = v.last().map(|x| x.2.clone()).unwrap_or_default();
        if last.starts_with("Summarize the conversation") {
            emit(ModelEvent::Text("ملخص قصير".into()));
        } else {
            self.reqs.lock().unwrap().push(v);
            emit(ModelEvent::Text("تمام ".repeat(20)));
        }
        Ok(StopReason::EndTurn)
    }
}

struct Fake {
    calls: Mutex<Vec<HistoryContextQuery>>,
    block: String,
}
impl HistoryContextProvider for Fake {
    fn history_context(&self, q: &HistoryContextQuery) -> Option<String> {
        self.calls.lock().unwrap().push(q.clone());
        // the block differs every turn, like real "Related history"
        Some(format!("{} #{}", self.block, self.calls.lock().unwrap().len()))
    }
}

fn run(hook: Option<Arc<Fake>>, turns: usize) -> (Arc<Rec>, Engine, String) {
    let m = Arc::new(Rec::default());
    let mut cfg = EngineConfig::new(Arc::new(MemStore::default()), m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(std::env::var("WIN").ok().and_then(|v| v.parse().ok()).unwrap_or(1000));
    cfg.system_prompt = Some("sys".into());
    cfg.history_context = hook.map(|h| if std::env::var("ALWAYS").is_ok() { HistoryContextCfg::new(h).always() } else { HistoryContextCfg::new(h) });
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for i in 0..turns {
        e.handle("session/send", json!({"sessionId": id, "text": format!("سؤال {i} {}", "كلام ".repeat(std::env::var("QLEN").ok().and_then(|v| v.parse().ok()).unwrap_or(30)))})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
    }
    (m, e, id)
}


/// Billing model of the models lane A/B: tokens = bytes/4, cached prefix 0.1, uncached 1.25, message-level longest
/// identical leading run against the previous request (no TTL, no 4 KB floor), system prompt counted as one message.
fn bill(reqs: &[Vec<(String, Option<String>, String)>]) -> (f64, f64, f64, usize) {
    let tok = |m: &(String, Option<String>, String)| (m.0.len() + m.1.as_deref().unwrap_or("").len() + m.2.len()) as f64 / 4.0;
    let (mut cost, mut cached, mut total) = (0.0, 0.0, 0.0);
    let mut prev: &[(String, Option<String>, String)] = &[];
    for r in reqs {
        let mut k = 0;
        while k < r.len() && k < prev.len() && r[k] == prev[k] { k += 1; }
        let c: f64 = r[..k].iter().map(tok).sum();
        let t: f64 = r.iter().map(tok).sum();
        cost += 0.1 * c + 1.25 * (t - c);
        cached += c;
        total += t;
        prev = r;
    }
    (cost, cached / total, total / reqs.len() as f64, reqs.len())
}

/// Manual cost measurement, not a CI test. Ignored because it only prints numbers (it asserts nothing)
/// and runs tens of seconds of turns: run it with
/// `cargo test -p reev-agent-core --test histctx_cost -- --ignored --nocapture`. `TURNS`, `BLOCK` and
/// `WIN` set the turn count, the history-context block size and the context window.
#[test]
#[ignore]
fn history_hook_cost_on_vs_off() {
    let turns: usize = std::env::var("TURNS").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let block: usize = std::env::var("BLOCK").ok().and_then(|v| v.parse().ok()).unwrap_or(5000);
    let f = Arc::new(Fake { calls: Mutex::new(vec![]), block: "x".repeat(block) });
    let (on, _e1, _) = run(Some(f.clone()), turns);
    let (off, _e2, _) = run(None, turns);
    let (on_r, off_r) = (on.reqs.lock().unwrap().clone(), off.reqs.lock().unwrap().clone());
    let (c_on, h_on, t_on, n_on) = bill(&on_r);
    let (c_off, h_off, t_off, n_off) = bill(&off_r);
    let with = on_r.iter().filter(|r| r.last().map(|l| l.1.as_deref() == Some("historyContext")).unwrap_or(false)).count();
    println!("HOOKCOST turns={turns} win={:?} requests on/off={n_on}/{n_off} with_block={with} tokens/req on/off={t_on:.0}/{t_off:.0} hit on/off={:.1}%/{:.1}% cost_on/cost_off={:.3}", std::env::var("WIN").ok(), h_on * 100.0, h_off * 100.0, c_on / c_off);
}
