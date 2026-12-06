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
    cfg.context_window = Some(1000);
    cfg.system_prompt = Some("sys".into());
    cfg.history_context = hook.map(|h| HistoryContextCfg::new(h).always());
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for i in 0..turns {
        e.handle("session/send", json!({"sessionId": id, "text": format!("سؤال {i} {}", "كلام ".repeat(30))})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
    }
    (m, e, id)
}

#[test]
fn default_off_adds_nothing() {
    let (m, _e, _) = run(None, 12);
    assert!(m.reqs.lock().unwrap().iter().all(|r| r.iter().all(|x| x.1.as_deref() != Some("historyContext"))));
}

#[test]
fn block_is_trailing_only_and_prefix_is_byte_identical() {
    let f = Arc::new(Fake { calls: Mutex::new(vec![]), block: "## Related history\n[قديم #3 user] نص قديم".into() });
    let (on, _e1, _) = run(Some(f.clone()), 12);
    let (off, _e2, _) = run(None, 12);
    let (on, off) = (on.reqs.lock().unwrap().clone(), off.reqs.lock().unwrap().clone());
    assert_eq!(on.len(), off.len(), "same number of model calls");
    let mut with_block = 0;
    for (a, b) in on.iter().zip(off.iter()) {
        match a.last() {
            Some(l) if l.1.as_deref() == Some("historyContext") => {
                with_block += 1;
                assert_eq!(&a[..a.len() - 1], &b[..], "everything before the block is byte-identical to the hook-off request");
                assert!(l.2.contains("نص قديم"));
            }
            _ => assert_eq!(a, b),
        }
        assert_eq!(a.iter().filter(|x| x.1.as_deref() == Some("historyContext")).count() <= 1, true);
    }
    assert!(with_block > 0, "block shows up once the history outgrew the window");
    // not asked before the history outgrew the window, and never with an empty query
    let calls = f.calls.lock().unwrap();
    assert!(calls.len() < 12 && !calls.is_empty());
    assert!(calls.iter().all(|c| c.query.starts_with("سؤال") && c.max_bytes == 1000 * 4 * 3 / 100 && c.recent == 20));
}

#[test]
fn block_is_not_persisted_and_is_capped_to_the_budget() {
    let f = Arc::new(Fake { calls: Mutex::new(vec![]), block: "ع".repeat(5000) });
    let (m, e, id) = run(Some(f), 12);
    let big = m.reqs.lock().unwrap().iter().flat_map(|r| r.iter()).filter(|x| x.1.as_deref() == Some("historyContext")).map(|x| x.2.len()).max().unwrap_or(0);
    assert!(big > 0 && big <= 1000 * 4 / 10 + 40, "capped: {big}");
    let all = e.handle("session/messages", json!({"sessionId": &id, "limit": 100000})).unwrap();
    assert!(!all.to_string().contains("historyContext"), "request-only, never stored");
}

#[test]
fn banner_events_reach_the_wire_with_arabic_text() {
    let f = Arc::new(Fake { calls: Mutex::new(vec![]), block: "x".into() });
    let (_m, e, id) = run(Some(f), 12);
    let evs = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 100000})).unwrap()["events"].as_array().unwrap().clone();
    let b = evs.iter().find(|x| x["payload"]["kind"] == "history_context").expect("history_context banner");
    let banner = &b["payload"]["detail"]["banner"];
    assert_eq!(banner["code"], "history_context");
    assert!(banner["text"]["ar"].as_str().unwrap().contains("سياق قديم"));
    assert!(banner["text"]["en"].as_str().unwrap().contains("Older conversation context"));
    let c = reev_agent_core::banner::context_cleared("t1", 3, 1200, "cacheCold");
    assert_eq!(c["params"]["tokensRemoved"], 1200);
    assert!(c["text"]["ar"].as_str().unwrap().contains("3 نتيجة") && c["text"]["ar"].as_str().unwrap().contains("الكاش بقى بارد"));
}
