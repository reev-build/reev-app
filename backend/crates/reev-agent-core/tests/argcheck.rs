use reev_agent_core::argcheck::*;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn schema() -> Value {
    json!({"type": "object", "required": ["path", "n"], "properties": {
        "path": {"type": "string"}, "n": {"type": "integer", "minimum": 1},
        "mode": {"type": "string", "enum": ["a", "b"]},
        "tags": {"type": "array", "items": {"type": "string"}},
        "opt": {"anyOf": [{"type": "string"}, {"type": "null"}]}}})
}

#[test]
fn accepts_valid_and_extra_keys_and_reports_each_problem() {
    assert!(check(&schema(), &json!({"path": "/ملف", "n": 2, "extra": true, "opt": null, "tags": ["x"]})).is_empty());
    let p = check(&schema(), &json!({"n": "2", "mode": "c", "tags": ["x", 3], "opt": 5}));
    let j = p.join("\n");
    assert!(j.contains("field `path`: required but missing (type string)"), "{j}");
    assert!(j.contains("field `n`: expected integer, but you sent \"2\" (string). Send the number without quotes: 2"), "{j}");
    assert!(j.contains("field `mode`: must be exactly one of [\"a\",\"b\"] (you sent \"c\")"), "{j}");
    assert!(j.contains("field `tags[1]`: expected string, but you sent 3 (integer). Send it as a string: \"3\""), "{j}");
    assert!(j.contains("field `opt`: 5 does not match any allowed shape"), "{j}");
    assert!(check(&schema(), &json!({"path": "p", "n": 0})).iter().any(|x| x.contains(">= 1")));
    assert!(check(&schema(), &json!("not an object")).iter().any(|x| x.contains("expected object")));
}

struct Strict(Arc<AtomicU32>);
impl ToolRuntime for Strict {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "open".into(), description: "d".into(), input_schema: schema() }]
    }
    fn permission(&self, _: &ToolCall, _: &ToolContext) -> PermissionNeed {
        PermissionNeed::Allow
    }
    fn is_mutating(&self, _: &ToolCall) -> bool {
        false
    }
    fn execute(&self, _: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput {
        self.0.fetch_add(1, Ordering::SeqCst);
        ToolOutput { content: "opened".into(), is_error: false }
    }
}
fn call(id: &str, input: Value) -> Vec<ModelEvent> {
    vec![ModelEvent::ToolCall(ToolCall { id: id.into(), name: "open".into(), input })]
}
fn run(validate: bool, steps: Vec<Vec<ModelEvent>>) -> (Engine, Arc<ScriptedModel>, Arc<AtomicU32>, String) {
    let runs = Arc::new(AtomicU32::new(0));
    let m = Arc::new(ScriptedModel::new(steps));
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(Strict(runs.clone())));
    c.validate_tool_args = validate;
    let e = Engine::new(c);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    (e, m, runs, id)
}
fn result(m: &ScriptedModel, req: usize, id: &str) -> String {
    m.requests.lock().unwrap()[req].messages.iter().flat_map(|x| x.parts.iter()).find_map(|p| match p {
        Part::ToolResult { id: i, output, .. } if i == id => Some(output.clone()),
        _ => None,
    }).unwrap()
}

#[test]
fn invalid_call_is_refused_with_a_corrective_error_and_the_retry_runs() {
    let steps = vec![call("c1", json!({"path": "p", "n": "3"})), call("c2", json!({"path": "p", "n": 3})), vec![ModelEvent::Text("done".into())]];
    let (e, m, runs, id) = run(true, steps);
    let r = result(&m, 1, "c1");
    assert!(r.contains("call to `open` had invalid arguments and was NOT executed") && r.contains("field `n`: expected integer") && r.contains("Send the number without quotes: 3") && r.contains("You sent: {\"path\":\"p\",\"n\":\"3\"}") && r.contains("A valid call looks like: {\"path\":\"text\",\"n\":1}") && r.contains("Full input schema"), "{r}");
    assert!(!r.contains("invalid call #"), "first failure has no escalation");
    assert_eq!(result(&m, 2, "c2"), "opened");
    assert_eq!(runs.load(Ordering::SeqCst), 1, "only the valid call executed");
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().filter(|x| x["type"] == "tool.argsInvalid").count();
    assert_eq!(ev, 1);
    let st = e.handle("session/toolArgStats", json!({"sessionId": id})).unwrap();
    assert_eq!(st["total"], 1);
    assert_eq!(st["tools"]["open"]["total"], 1);
}

#[test]
fn repeated_invalid_calls_escalate_and_are_never_executed() {
    let bad = |i: &str| call(i, json!({"path": 1}));
    let (_e, m, runs, _id) = run(true, vec![bad("a"), bad("b"), bad("c"), vec![ModelEvent::Text("giving up".into())]]);
    assert!(result(&m, 3, "b").contains("invalid call #2"));
    assert!(result(&m, 3, "c").contains("invalid call #3"));
    assert_eq!(runs.load(Ordering::SeqCst), 0);
}

#[test]
fn validation_can_be_switched_off() {
    let (_e, _m, runs, _id) = run(false, vec![call("c1", json!({"n": "x"})), vec![ModelEvent::Text("done".into())]]);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[test]
fn example_is_valid_and_flat_schemas_work() {
    let flat = json!({"type": "object", "required": ["path", "kind", "limit"], "properties": {
        "path": {"type": "string", "description": "file path"}, "kind": {"type": "string", "enum": ["file", "dir"]}, "limit": {"type": "integer", "minimum": 5}, "all": {"type": "boolean"}}});
    let ex = example(&flat);
    assert_eq!(ex, json!({"path": "text", "kind": "file", "limit": 5}));
    assert!(check(&flat, &ex).is_empty());
    let p = check(&flat, &json!({"kind": "x", "limit": "7", "all": "true"})).join("\n");
    assert!(p.contains("file path"), "description shown for a missing field: {p}");
    assert!(p.contains("Send the boolean without quotes: true"), "{p}");
    assert!(example(&schema()).is_object());
    assert!(check(&schema(), &example(&schema())).is_empty());
}
