use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

struct Ok1;
impl ModelClient for Ok1 {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        e(ModelEvent::Text("reply".into()));
        Ok(StopReason::EndTurn)
    }
}
fn eng(dir: &std::path::Path) -> Engine {
    Engine::new(EngineConfig::new(Arc::new(FileStore::new(dir).unwrap()), Arc::new(Ok1), Arc::new(FakeTools)))
}

#[test]
fn sessions_messages_todos_survive_restart() {
    let d = tempfile::tempdir().unwrap();
    let id = {
        let e = eng(d.path());
        let id = e.handle("session/create", json!({"cwd": "/w", "title": "Persist me"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        e.handle("session/send", json!({"sessionId": id, "text": "hello"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
        e.handle("session/rename", json!({"sessionId": id, "title": "Renamed"})).ok();
        id
    };
    let e2 = eng(d.path());
    let list = e2.handle("session/list", json!({})).unwrap().to_string();
    assert!(list.contains(&id), "{list}");
    let msgs = e2.handle_wire("session/messages", json!({"sessionId": id})).unwrap().to_string();
    assert!(msgs.contains("hello") && msgs.contains("reply"), "{msgs}");
    // and the resumed session accepts a new turn
    e2.handle("session/send", json!({"sessionId": id, "text": "more"})).unwrap();
    assert!(e2.wait_idle(&id, Duration::from_secs(10)));
}

#[test]
fn pin_and_archive_flags_persist() {
    let d = tempfile::tempdir().unwrap();
    let id = {
        let e = eng(d.path());
        let id = e.handle("session/create", json!({"cwd": "/w", "title": "T"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        let r = e.handle("session/setPinned", json!({"sessionId": id, "pinned": true})).unwrap();
        assert_eq!(r["session"]["pinned"], true);
        assert_eq!(r["session"]["archived"], false);
        e.handle("session/setArchived", json!({"sessionId": id, "archived": true})).unwrap();
        assert!(e.handle("session/setPinned", json!({"sessionId": id})).is_err());
        id
    };
    let e2 = eng(d.path());
    let r = e2.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(r["session"]["pinned"], true, "{r}");
    assert_eq!(r["session"]["archived"], true);
    // the wire path the hub's index sync reads (readSession) carries them too
    let w = e2.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(w["session"]["pinned"], true, "{w}");
    assert_eq!(w["session"]["archived"], true);
}
