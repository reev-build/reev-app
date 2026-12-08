//! Plan mode is read-only and fail-closed; leaving it is always the user's decision.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A tool runtime that (wrongly) reports nothing as mutating: the engine must still refuse unknown side effects.
struct Lax;
impl ToolRuntime for Lax {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["Read", "ExitPlanMode", "EnterPlanMode", "mcp__srv__write", "mcp__srv__read", "SendMessage", "Deploy", "Explicit"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
    }
    fn permission(&self, c: &ToolCall, _: &ToolContext) -> PermissionNeed {
        if c.name == "ExitPlanMode" {
            PermissionNeed::Ask { title: "Approve plan".into(), detail: "p".into(), edit: false, dangerous: false }
        } else {
            PermissionNeed::Allow
        }
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool {
        false
    }
    fn plan_safe(&self, c: &ToolCall) -> Option<bool> {
        match c.name.as_str() {
            "mcp__srv__read" => Some(true),
            "Explicit" => Some(false),
            _ => None,
        }
    }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput {
        ToolOutput { content: format!("ran {}", c.name), is_error: false }
    }
}

fn tc(id: &str, name: &str) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input: json!({}) })
}
fn outputs(e: &Engine, id: &str) -> Vec<String> {
    e.handle("session/messages", json!({"sessionId": id})).unwrap()["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| m["parts"][0]["output"].as_str().unwrap().to_string()).collect()
}
fn engine(steps: Vec<Vec<ModelEvent>>) -> Engine {
    Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(Lax)))
}
fn session(e: &Engine, mode: &str, overlay: bool) -> String {
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/setMode", json!({"sessionId": id, "mode": mode, "planEnabled": overlay})).unwrap();
    id
}
fn run(e: &Engine, id: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
}

#[test]
fn unknown_side_effect_tools_are_refused_in_plan_mode_in_every_mode() {
    for (mode, overlay) in [("plan", false), ("yolo", true), ("auto", true), ("edit", true)] {
        let steps = vec![vec![tc("1", "Read"), tc("2", "mcp__srv__write"), tc("3", "mcp__srv__read"), tc("4", "SendMessage"), tc("5", "Explicit")], vec![ModelEvent::Text("ok".into())]];
        let e = engine(steps);
        let id = session(&e, mode, overlay);
        run(&e, &id);
        let o = outputs(&e, &id);
        assert_eq!(o[0], "ran Read", "{mode}");
        assert!(o[1].contains("plan mode is read-only"), "unannotated MCP tool refused ({mode}): {}", o[1]);
        assert!(o[2].contains("ran mcp__srv__read") && o[2].starts_with("<untrusted"), "annotated read-only MCP tool allowed ({mode})");
        assert!(o[3].contains("plan mode is read-only"), "send-class refused ({mode})");
        assert!(o[4].contains("plan mode is read-only"), "explicit refusal wins ({mode})");
    }
}

#[test]
fn outside_plan_mode_nothing_changes() {
    let e = engine(vec![vec![tc("1", "mcp__srv__write"), tc("2", "SendMessage")], vec![ModelEvent::Text("ok".into())]]);
    let id = session(&e, "yolo", false);
    run(&e, &id);
    let o = outputs(&e, &id);
    assert!(o[0].contains("ran mcp__srv__write") && o[1] == "ran SendMessage");
}

fn answer(e: &Engine, decision: &'static str, asked: Arc<Mutex<u32>>) {
    let e2 = e.clone();
    e.set_request_handler(Arc::new(move |id, _m, _p: Value| {
        *asked.lock().unwrap() += 1;
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": decision})));
    }));
}

#[test]
fn exit_plan_mode_always_asks_even_in_yolo_with_overlay_and_after_allow_always() {
    for decision in ["deny", "allowAlways"] {
        let e = engine(vec![vec![tc("1", "ExitPlanMode")], vec![tc("2", "ExitPlanMode")], vec![ModelEvent::Text("ok".into())]]);
        let asked = Arc::new(Mutex::new(0));
        answer(&e, if decision == "deny" { "deny" } else { "allowAlways" }, asked.clone());
        let id = session(&e, "yolo", true);
        run(&e, &id);
        if decision == "deny" {
            assert_eq!(*asked.lock().unwrap(), 1, "asked once, yolo does not skip it; the identical same-turn retry is blocked without a new card");
            assert!(outputs(&e, &id).iter().all(|o| o.contains("denied by user")));
            let info = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
            assert_eq!(info["settings"]["mode"]["planEnabled"], true, "denied: still read-only");
        } else {
            // allowAlways is not remembered for plan exit: the first approval ended plan mode, the second call is not plan
            assert!(*asked.lock().unwrap() >= 1);
        }
    }
}

#[test]
fn approved_exit_drops_the_overlay_and_mode_plan_goes_to_edit() {
    let e = engine(vec![vec![tc("1", "ExitPlanMode")], vec![tc("2", "mcp__srv__write")], vec![ModelEvent::Text("ok".into())]]);
    answer(&e, "allow", Arc::new(Mutex::new(0)));
    let id = session(&e, "yolo", true);
    run(&e, &id);
    let o = outputs(&e, &id);
    assert_eq!(o[0], "ran ExitPlanMode");
    assert!(o[1].contains("ran mcp__srv__write"), "writes are allowed after the approved exit");
    let s = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["settings"]["mode"]["planEnabled"], false);

    // plain plan mode: after an approved exit the same session may write
    let e = engine(vec![vec![tc("1", "ExitPlanMode")], vec![ModelEvent::Text("ok".into())], vec![tc("2", "mcp__srv__write")], vec![ModelEvent::Text("ok".into())]]);
    answer(&e, "allow", Arc::new(Mutex::new(0)));
    let id = session(&e, "plan", false);
    run(&e, &id);
    run(&e, &id);
    let o = outputs(&e, &id);
    assert!(o[0] == "ran ExitPlanMode" && o[1].contains("ran mcp__srv__write"));
}

#[test]
fn exit_plan_without_a_host_is_denied_not_approved() {
    let e = engine(vec![vec![tc("1", "ExitPlanMode")], vec![ModelEvent::Text("ok".into())]]);
    let id = session(&e, "yolo", true);
    run(&e, &id);
    assert!(outputs(&e, &id)[0].contains("no host available"), "{:?}", outputs(&e, &id));
}
