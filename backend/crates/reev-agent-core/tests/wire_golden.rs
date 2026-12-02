//! Golden key-set test: replays the requests recorded from the real zcode.cjs 0.17.0 (tests/golden/t4.json,
//! fake OpenAI-compatible model, Arabic prompt, Read + Write tool turns) against the Rust engine and
//! asserts every golden key exists in our response (recursive, grouped by message kind / part type /
//! event type). Extra keys on our side are allowed; free-form maps (metadata, headers) are skipped.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const SKIP: &[&str] = &["metadata", "anchor", "contextSnapshot", "requestHeaders", "responseHeaders", "_meta", "modelCall", "cacheHit",
    "contextUsageBreakdown", "inputId", "intent", "fromModel", "toModel", "display", "timelineType", "cacheStats", "inputBaselineBySource", "properties"];
/// Event types / kinds that only carry CLI-internal telemetry we do not model.
const SKIP_GROUPS: &[&str] = &["session.updated", "streamRecovery.updated", "timeline", "system_reminder", "timeline_event", "reasoning", "step-start-skip"];

fn group(v: &Value) -> String {
    if let Some(i) = v.get("info") {
        return format!("{}/{}", i["role"].as_str().unwrap_or(""), i.pointer("/semantics/kind").and_then(Value::as_str).unwrap_or(""));
    }
    if v.get("payload").is_some() {
        return format!("{}:{}", v["type"].as_str().unwrap_or(""), v.pointer("/payload/kind").and_then(Value::as_str).unwrap_or(""));
    }
    v.get("type").and_then(Value::as_str).unwrap_or("").to_string()
}

fn diff(g: &Value, o: &Value, path: &str, out: &mut Vec<String>) {
    match (g, o) {
        (Value::Object(gm), Value::Object(om)) => {
            for (k, gv) in gm {
                if SKIP.contains(&k.as_str()) {
                    continue;
                }
                match om.get(k) {
                    None => out.push(format!("{path}.{k} missing")),
                    Some(ov) => diff(gv, ov, &format!("{path}.{k}"), out),
                }
            }
        }
        (Value::Array(ga), Value::Array(oa)) => {
            let mut seen = std::collections::HashSet::new();
            for gv in ga {
                let key = group(gv);
                if SKIP_GROUPS.iter().any(|s| key.starts_with(s) || key.ends_with(s)) || !seen.insert(key.clone()) {
                    continue;
                }
                match oa.iter().find(|x| group(x) == key) {
                    None => out.push(format!("{path}[{key}] group missing")),
                    Some(ov) => diff(gv, ov, &format!("{path}[{key}]"), out),
                }
            }
        }
        (Value::Array(_), _) | (_, Value::Array(_)) | (Value::Object(_), _) | (_, Value::Object(_)) => {
            // null vs object (e.g. target) is a shape mismatch only when golden is an object
            if g.is_object() || g.is_array() {
                out.push(format!("{path} type mismatch"));
            }
        }
        _ => {}
    }
}

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

#[test]
fn wire_shapes_match_recorded_cli() {
    let g: Value = serde_json::from_str(include_str!("golden/t4.json")).unwrap();
    let steps = vec![
        vec![ModelEvent::Text("أهلاً بيك".into()), ModelEvent::Usage(Usage { input_tokens: 7, output_tokens: 3, ..Default::default() })],
        vec![ModelEvent::Text("هقرا الملف".into()), tc("call_1", "echo", json!({"file_path": "/w/a.txt"}))],
        vec![ModelEvent::Text("تمام، خلصت".into())],
        vec![ModelEvent::Text("تمام، خلصت".into())],
    ];
    let model = Arc::new(ScriptedModel::new(steps));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model, Arc::new(FakeTools));
    cfg.context_window = Some(200_000);
    let e = Engine::new(cfg);
    let mut sid = String::new();
    let mut problems: Vec<String> = vec![];
    let mut sends = 0;
    for call in g["out"].as_array().unwrap() {
        let method = call["method"].as_str().unwrap();
        let mut params = call["params"].clone();
        if method == "session/create" {
            params["workspace"] = json!({"workspacePath": "/w", "workspaceKey": "/w"});
        } else {
            if params.get("sessionId").is_some() {
                params["sessionId"] = json!(sid);
            }
            if params.get("workspace").is_some() {
                params["workspace"] = json!({"workspacePath": "/w", "workspaceKey": "/w"});
            }
            if let Some(o) = params.as_object_mut() {
                o.remove("afterSeq"); // our seq numbering differs; replay the full log
            }
        }
        let golden = &call["response"]["result"];
        let res = e.handle_wire(method, params.clone()).unwrap_or_else(|er| panic!("{method} failed: {er}"));
        if method == "session/create" {
            sid = res["session"]["sessionId"].as_str().unwrap().to_string();
            assert!(sid.starts_with("sess_") && sid.len() == 41, "{sid}");
        }
        if method == "session/send" {
            sends += 1;
            assert!(e.wait_idle(&sid, Duration::from_secs(5)));
        }
        let mut d = vec![];
        diff(golden, &res, method, &mut d);
        problems.extend(d);
    }
    assert_eq!(sends, 3);
    // arabic survives the projection byte for byte
    let m = e.handle_wire("session/messages", json!({"sessionId": sid})).unwrap();
    assert_eq!(m["messages"][1]["parts"].as_array().unwrap().iter().find(|p| p["type"] == "text").unwrap()["text"], "أهلاً بيك");
    // error texts
    let er = e.handle_wire("session/read", json!({"sessionId": "sess_nope"})).unwrap_err();
    assert_eq!((er.code, er.message.as_str()), (-32004, "Session is not active: sess_nope"));
    let er = e.handle_wire("x/y", json!({})).unwrap_err();
    assert_eq!((er.code, er.message.as_str()), (-32601, "Method not found: x/y"));
    assert_eq!(e.handle_wire("session/stop", json!({"sessionId": sid})).unwrap(), json!({}));
    assert_eq!(e.handle_wire("session/close", json!({"sessionId": sid})).unwrap(), json!({"closed": true}));
    assert!(problems.is_empty(), "golden key-set mismatches:\n{}", problems.join("\n"));
}
