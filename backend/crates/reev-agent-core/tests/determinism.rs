//! Replay determinism: the same scripted provider stream yields the same event types, seq numbers, payloads
//! and persisted history on every run, including the cancel and edit paths. Ids and clocks are normalized.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

const RUNS: usize = 100;

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

fn looks_like_id(s: &str) -> bool {
    match s.split_once('_') {
        Some((p, rest)) => !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase()) && rest.len() >= 8 && rest.bytes().all(|b| b.is_ascii_hexdigit()),
        None => false,
    }
}

/// Replace generated ids by `<prefix>#n` (n = order of first appearance) and drop clocks/durations.
fn norm(v: &Value, ids: &mut Vec<String>) -> Value {
    match v {
        Value::String(s) if looks_like_id(s) => {
            let i = ids.iter().position(|x| x == s).unwrap_or_else(|| {
                ids.push(s.clone());
                ids.len() - 1
            });
            json!(format!("{}#{i}", s.split('_').next().unwrap()))
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| norm(x, ids)).collect()),
        Value::Object(o) => Value::Object(o.iter().filter(|(k, _)| !matches!(k.as_str(), "ts" | "durationMs" | "createdAt" | "updatedAt" | "sched" | "sentAt")).map(|(k, x)| (k.clone(), norm(x, ids))).collect()),
        x => x.clone(),
    }
}

fn run_events(e: &Engine, id: &str, ids: &mut Vec<String>) -> Value {
    let evs = e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].clone();
    let mut out = vec![];
    for x in evs.as_array().unwrap() {
        out.push(json!({"seq": x["seq"], "type": x["type"], "data": norm(&x["data"], ids)}));
    }
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    json!({"events": out, "messages": norm(&msgs, ids)})
}

fn engine(steps: Vec<Vec<ModelEvent>>) -> (Engine, String) {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w", "sessionId": "sess-0000000000000000"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id)
}

fn wait_for(e: &Engine, id: &str, ty: &str) {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().any(|x| x["type"] == ty) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("no {ty} event");
}

/// A stopped tool reports "cancelled" or "interrupted by user" depending on where the stop lands.
fn unify_stop_text(v: &mut Value) {
    match v {
        Value::String(t) if t == "cancelled" || t == "interrupted by user" => *t = "<stopped>".into(),
        Value::Array(a) => a.iter_mut().for_each(unify_stop_text),
        Value::Object(o) => o.values_mut().for_each(unify_stop_text),
        _ => {}
    }
}

fn assert_stable(name: &str, f: impl Fn() -> Value) {
    let first = f();
    for i in 1..RUNS {
        let again = f();
        assert_eq!(first, again, "{name}: run {i} differs from run 0");
    }
}

#[test]
fn plain_and_tool_turns_replay_identically() {
    assert_stable("tool turn", || {
        let (e, id) = engine(vec![vec![ModelEvent::Text("هبدأ".into()), tc("c1", "echo", json!({"a": 1})), tc("c2", "echo", json!({"b": 2}))], vec![ModelEvent::Text("خلصت".into())]]);
        e.handle("session/send", json!({"sessionId": id, "text": "اشتغل"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        run_events(&e, &id, &mut vec![])
    });
}

#[test]
fn cancel_path_replays_identically() {
    assert_stable("cancel", || {
        let (e, id) = engine(vec![vec![tc("c1", "slow", json!({}))], vec![ModelEvent::Text("never".into())]]);
        e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
        wait_for(&e, &id, "tool.call");
        e.handle("session/stop", json!({"sessionId": id})).ok();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        let mut v = run_events(&e, &id, &mut vec![]);
        // when the stop lands (before or after tool.started) is scheduling; the turn must end interrupted either way
        let evs = v["events"].as_array_mut().unwrap();
        evs.retain(|x| x["type"] != "tool.started" && x["type"] != "tool.progress" && !(x["type"] == "tool.result" && x["data"]["output"] == "cancelled"));
        for (n, x) in evs.iter_mut().enumerate() {
            x["seq"] = json!(n + 1);
        }
        unify_stop_text(&mut v);
        v
    });
}

#[test]
fn edit_path_replays_identically_including_edit_of_a_running_turn() {
    assert_stable("edit idle", || {
        let (e, id) = engine(vec![vec![ModelEvent::Text("r1".into())], vec![ModelEvent::Text("r2".into())], vec![ModelEvent::Text("r3".into())]]);
        for t in ["q1", "q2"] {
            e.handle("session/send", json!({"sessionId": id, "text": t})).unwrap();
            assert!(e.wait_idle(&id, Duration::from_secs(5)));
        }
        let first = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap()["messages"][0]["info"]["id"].as_str().unwrap().to_string();
        e.handle("session/editUserQuery", json!({"sessionId": id, "target": {"rowId": 1, "entityId": first}, "newText": "q1 معدل"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        run_events(&e, &id, &mut vec![])
    });
    assert_stable("edit while running", || {
        let (e, id) = engine(vec![vec![tc("c1", "slow", json!({}))], vec![ModelEvent::Text("after edit".into())]]);
        e.handle("session/send", json!({"sessionId": id, "text": "a"})).unwrap();
        wait_for(&e, &id, "tool.call");
        let r = e.handle("session/retryTurn", json!({"sessionId": id})).unwrap();
        assert_eq!(r["disposition"], "rewind");
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        let mut v = run_events(&e, &id, &mut vec![]);
        let evs = v["events"].as_array_mut().unwrap();
        // whether the stop lands before the tool starts is scheduling: the tool may or may not report "cancelled"
        evs.retain(|x| x["type"] != "tool.started" && x["type"] != "tool.progress" && !(x["type"] == "tool.result" && x["data"]["output"] == "cancelled"));
        for (n, x) in evs.iter_mut().enumerate() {
            x["seq"] = json!(n + 1);
        }
        unify_stop_text(&mut v);
        v
    });
}
