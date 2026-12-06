//! Helpers shared by the soak targets.
//!
//! A directory under tests/ is not a test target of its own, so nothing here
//! runs as a suite; each target pulls it in with `mod soak_common;`.
//!
//! Each target uses a subset of these, so the unused ones are allowed to be
//! unused in the other target rather than duplicated per file.
//!
//! There is no mutex serialising the tests any more. RSS is process-wide, so the
//! old shared binary needed one; each target now holds a single test, and a
//! second test in the ceiling target would re-create the false red the split
//! removed rather than be fixed by a lock.
#![allow(dead_code)]

use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok())).unwrap_or(0)
}

pub struct Echo {
    pub max_msgs: Mutex<usize>,
}
impl ModelClient for Echo {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let last = req.messages.last().map(|m| m.text()).unwrap_or_default();
        if last.starts_with("Summarize the conversation") {
            emit(ModelEvent::Text("ملخص قصير للمحادثة".into()));
        } else {
            let mut g = self.max_msgs.lock().unwrap();
            *g = (*g).max(req.messages.len());
            emit(ModelEvent::Text("تمام، اتعمل. ".repeat(10)));
        }
        Ok(StopReason::EndTurn)
    }
}

pub fn run(n: usize, store: Arc<dyn SessionStore>) -> (Engine, String, Arc<Echo>, Vec<u64>) {
    let m = Arc::new(Echo { max_msgs: Mutex::new(0) });
    let mut cfg = EngineConfig::new(store, m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(4000);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let mut marks = vec![];
    for i in 0..n {
        e.handle("session/send", json!({"sessionId": id, "text": format!("رسالة رقم {i} {}", "كلام ".repeat(20))})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
        if (i + 1) % (n / 20) == 0 {
            marks.push(rss_kb());
        }
    }
    (e, id, m, marks)
}

pub fn texts(e: &Engine, id: &str) -> Vec<(String, String)> {
    e.handle("session/messages", json!({"sessionId": id, "limit": 1_000_000})).unwrap()["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "user" && !m["parts"][0]["text"].as_str().unwrap_or("").starts_with("[Conversation summary]")).map(|m| (m["id"].as_str().unwrap().to_string(), m["parts"][0]["text"].as_str().unwrap_or("").to_string())).collect()
}

pub fn fresh(d: &std::path::Path) -> Engine {
    Engine::new(EngineConfig::new(Arc::new(FileStore::new(d).unwrap()), Arc::new(Echo { max_msgs: Mutex::new(0) }), Arc::new(FakeTools)))
}
