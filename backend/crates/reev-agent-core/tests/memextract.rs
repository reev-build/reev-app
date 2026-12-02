//! Built-in memory extractor: off by default, propose-only (even with approval off), skips short chatter, Arabic.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Store(Mutex<Vec<String>>);
impl MemoryStorePort for Store {
    fn write(&self, k: &str, t: &str, x: &str) -> Result<String, String> {
        self.0.lock().unwrap().push(format!("{k} {t} {x}"));
        Ok("v1".into())
    }
    fn undo(&self, _: &str, _: &str) -> Result<(), String> { Ok(()) }
}

fn setup(steps: Vec<Vec<ModelEvent>>, on: bool) -> (Engine, String, Arc<Store>) {
    let st = Arc::new(Store::default());
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(FakeTools));
    cfg.memory_store = Some(st.clone());
    cfg.memory_approval = false; // the extractor must still only propose
    if on {
        cfg.memory_extract = Some(MemExtractCfg::default());
    }
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "workspace": {"id": "ws"}})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id, st)
}
fn txt(s: &str) -> Vec<ModelEvent> { vec![ModelEvent::Text(s.into())] }
fn pending(e: &Engine, id: &str) -> Vec<Value> {
    e.handle("memory/pending", json!({"sessionId": id})).unwrap()["proposals"].as_array().unwrap().clone()
}
fn wait_for(e: &Engine, id: &str, n: usize) {
    let t = Instant::now();
    while pending(e, id).len() < n && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn proposes_only_never_writes_even_with_approval_off() {
    let (e, id, st) = setup(vec![txt("تمام"), txt("[{\"topic\":\"لغة\",\"text\":\"المستخدم يفضل الردود بالعربية. api_key=sk-abcdefghijklmnop1234\"}]")], true);
    e.handle("session/send", json!({"sessionId": id, "text": "تذكر إني بفضل الردود بالعربي دايما"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    wait_for(&e, &id, 1);
    let p = pending(&e, &id);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0]["state"], "pending");
    assert!(!p[0]["text"].as_str().unwrap().contains("sk-abc"), "redacted");
    assert!(st.0.lock().unwrap().is_empty(), "nothing written without approval");
}

#[test]
fn off_by_default_and_skips_short_chatter() {
    let (e, id, _) = setup(vec![txt("ok"), txt("[{\"text\":\"x\"}]")], false);
    e.handle("session/send", json!({"sessionId": id, "text": "تذكر إني بفضل الردود بالعربي دايما"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    std::thread::sleep(Duration::from_millis(150));
    assert!(pending(&e, &id).is_empty(), "off by default");
    let (e, id, _) = setup(vec![txt("ok"), txt("[{\"text\":\"x\"}]")], true);
    e.handle("session/send", json!({"sessionId": id, "text": "شكرا"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    std::thread::sleep(Duration::from_millis(150));
    assert!(pending(&e, &id).is_empty(), "no user prose -> no side call");
}
