//! A failing store never kills the live session, and the host hears about the first persist
//! failure exactly once (`session.persistError`) instead of silently losing durability.
use reev_agent_core::testing::*;
use reev_agent_core::store::Loaded;
use reev_agent_core::*;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

struct FlakyStore {
    inner: MemStore,
    fail_meta: AtomicBool,
}
impl FlakyStore {
    fn new() -> Self {
        Self { inner: MemStore::new(), fail_meta: AtomicBool::new(false) }
    }
}
impl SessionStore for FlakyStore {
    fn save_meta(&self, m: &SessionMeta) -> std::io::Result<()> {
        if self.fail_meta.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("disk full"));
        }
        self.inner.save_meta(m)
    }
    fn append_message(&self, id: &str, m: &Message) -> std::io::Result<()> {
        if self.fail_meta.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("disk full"));
        }
        self.inner.append_message(id, m)
    }
    fn append_event(&self, id: &str, e: &Event) -> std::io::Result<()> {
        self.inner.append_event(id, e)
    }
    fn load(&self, id: &str) -> std::io::Result<Option<Loaded>> {
        self.inner.load(id)
    }
    fn list(&self) -> std::io::Result<Vec<SessionMeta>> {
        self.inner.list()
    }
    fn delete(&self, id: &str) -> std::io::Result<()> {
        self.inner.delete(id)
    }
}

#[test]
fn persist_failure_signals_once_and_session_survives() {
    let store = Arc::new(FlakyStore::new());
    let model = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())]]));
    let e = Engine::new(EngineConfig::new(store.clone(), model, Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();

    store.fail_meta.store(true, Ordering::SeqCst);
    e.handle("session/rename", json!({"sessionId": id, "title": "أول"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)), "session keeps running with a failing store");

    let kinds: Vec<String> = store.inner.load(&id).unwrap().unwrap().events.iter().filter(|e| e.kind == "session.persistError").map(|e| e.data["what"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(kinds.len(), 1, "persist failure is reported exactly once, not per write: {kinds:?}");
    assert_eq!(kinds[0], "save_meta");

    // the store recovering makes writes durable again
    store.fail_meta.store(false, Ordering::SeqCst);
    e.handle("session/rename", json!({"sessionId": id, "title": "تاني"})).unwrap();
    assert_eq!(store.inner.load(&id).unwrap().unwrap().meta.title, "تاني");
}
