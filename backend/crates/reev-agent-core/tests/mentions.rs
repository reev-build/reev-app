//! @-mentions: server-side expansion with bounds, path safety, line ranges and the "N tokens added" report.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn setup(reader: bool) -> (Engine, String, Arc<ScriptedModel>) {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    if reader {
        cfg.mention_reader = Some(Arc::new(|_cwd, p| match p {
            "src/a.rs" => Ok("l1\nl2\nl3\nl4".into()),
            "big.txt" => Ok("x".repeat(100_000)),
            "ملف.md" => Ok("مرحبا".into()),
            _ => Err("not found".into()),
        }));
    }
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id, m)
}

fn send(e: &Engine, id: &str, mentions: Value) -> Value {
    let r = e.handle("session/send", json!({"sessionId": id, "text": "راجع", "mentions": mentions})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
    r
}

fn user_text(m: &ScriptedModel) -> String {
    let rq = m.requests.lock().unwrap();
    let last = rq.last().unwrap();
    last.messages.iter().filter(|x| x.role == Role::User).map(|x| x.text()).collect::<Vec<_>>().join("\n")
}

#[test]
fn expands_file_range_arabic_and_reports_tokens() {
    let (e, id, m) = setup(true);
    let r = send(&e, &id, json!([{"type": "file", "path": "src/a.rs", "range": {"start": 2, "end": 3}}, {"type": "file", "path": "ملف.md"}]));
    assert_eq!(r["mentions"]["count"], 2);
    assert!(r["mentions"]["tokens"].as_u64().unwrap() > 0);
    let t = user_text(&m);
    assert!(t.contains("<mentioned_file path=\"src/a.rs\" lines=\"2-3\">\nl2\nl3\n"), "{t}");
    assert!(!t.contains("l1") && t.contains("مرحبا"));
    let ev = e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 500})).unwrap();
    assert!(ev["events"].as_array().unwrap().iter().any(|x| x["type"] == "mentions.expanded"));
}

#[test]
fn unsafe_paths_and_missing_files_are_skipped_not_fatal() {
    let (e, id, m) = setup(true);
    let r = send(&e, &id, json!([{"path": "../etc/passwd"}, {"path": "/etc/passwd"}, {"path": "/w/src/a.rs"}, {"path": "nope.txt"}, {"type": "symbol", "path": "x"}]));
    assert_eq!(r["mentions"]["count"], 1);
    assert_eq!(r["mentions"]["skipped"].as_array().unwrap().len(), 4);
    assert!(user_text(&m).contains("l4"));
}

#[test]
fn per_file_cap_truncates_with_note() {
    let (e, id, m) = setup(true);
    let r = send(&e, &id, json!([{"path": "big.txt"}]));
    assert_eq!(r["mentions"]["truncated"], true);
    assert!(user_text(&m).contains("[truncated: 64000 of 100000 characters]"));
}

#[test]
fn no_reader_skips_everything_and_still_sends() {
    let (e, id, m) = setup(false);
    let r = send(&e, &id, json!([{"path": "src/a.rs"}]));
    assert_eq!(r["mentions"]["count"], 0);
    assert!(user_text(&m).contains("راجع"));
}
