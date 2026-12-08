use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct ReadTool;
impl ToolRuntime for ReadTool {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "Read".into(), description: "r".into(), input_schema: json!({"type": "object"}) }]
    }
    fn permission(&self, _: &ToolCall, _: &ToolContext) -> PermissionNeed {
        PermissionNeed::Allow
    }
    fn is_mutating(&self, _: &ToolCall) -> bool {
        false
    }
    fn is_parallel_safe(&self, _: &ToolCall) -> bool {
        true
    }
    fn execute(&self, _: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput {
        ToolOutput { content: "file text".into(), is_error: false }
    }
}

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

#[test]
fn block_is_in_the_system_prompt_and_nested_files_arrive_once_after_all_results() {
    let m = Arc::new(ScriptedModel::new(vec![
        vec![tc("r1", "Read", json!({"file_path": "/w/sub/a.rs"})), tc("r2", "Read", json!({"file_path": "/w/sub/b.rs"}))],
        vec![tc("r3", "Read", json!({"file_path": "/w/sub/c.rs"}))],
        vec![ModelEvent::Text("ok".into())],
    ]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(ReadTool));
    cfg.system_prompt = Some("BASE".into());
    cfg.project_instructions = Some(Arc::new(|_| "# Project instructions\nROOT".to_string()));
    let calls = Arc::new(Mutex::new(0));
    let c2 = calls.clone();
    cfg.nested_instructions = Some(Arc::new(move |_cwd, _p, loaded| {
        *c2.lock().unwrap() += 1;
        if loaded.contains("/w/sub/AGENTS.md") { vec![] } else { vec![("/w/sub/AGENTS.md".to_string(), "SUB-RULES".to_string())] }
    }));
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let reqs = m.requests.lock().unwrap();
    assert!(reqs.iter().all(|r| r.system.as_deref().unwrap().starts_with("BASE") && r.system.as_deref().unwrap().contains("ROOT")));
    let last = reqs.last().unwrap();
    let hits: Vec<usize> = last.messages.iter().enumerate().filter(|(_, x)| x.text().contains("SUB-RULES")).map(|(i, _)| i).collect();
    assert_eq!(hits.len(), 1, "injected exactly once");
    // both parallel results sit before the reminder (tool results stay contiguous after the call)
    let first_reminder = hits[0];
    let tool_results_before = last.messages[..first_reminder].iter().filter(|x| x.role == Role::Tool).count();
    assert_eq!(tool_results_before, 2);
}
