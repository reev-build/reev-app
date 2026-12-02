use reev_extensions::rpc::register_all;
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};

fn call(r: &ServiceRegistry, m: &str, p: Value) -> Value {
    match r.dispatch(m, p).expect("host method") { Ok(v) => v, Err((c, msg)) => json!({"error": c, "msg": msg}) }
}
fn mk_registry_for_runtime(home: &std::path::Path) -> ServiceRegistry {
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.to_path_buf());
    r
}

#[test]
fn agent_runtime_restart_broadcast_and_command_catalog() {
    use std::sync::{Arc, Mutex};
    let d = tempfile::tempdir().unwrap();
    let r = mk_registry_for_runtime(d.path());
    let seen: Arc<Mutex<Vec<(String, String, Value)>>> = Default::default();
    let s2 = seen.clone();
    r.set_event_sink(Arc::new(move |c, e, v| s2.lock().unwrap().push((c.into(), e.into(), v))));
    let c = call(&r, "host/agent-runtime/setCommandCatalog", json!({"commands": [
        {"name": "/review-pr", "description": "Review a PR", "argumentHint": "<n>"},
        {"name": "clear", "description": "shadowed by builtin"},
        {"name": "bad name"}, {"name": ""}, {"name": "Review-PR"}]}));
    assert_eq!(c["count"], 2, "{c}");
    let l = call(&r, "host/commands/listAll", json!({}));
    let names: Vec<&str> = l["commands"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"/review-pr"));
    let clear = l["commands"].as_array().unwrap().iter().find(|c| c["name"] == "/clear").unwrap();
    assert_eq!(clear["source"], "builtin");
    assert_eq!(clear["shadows"][0]["source"], "runtime");
    let rp = l["commands"].as_array().unwrap().iter().find(|c| c["name"] == "/review-pr").unwrap();
    assert_eq!(rp["source"], "runtime");
    assert_eq!(rp["argumentHint"], "<n>");
    let off = call(&r, "host/commands/listAll", json!({"includeRuntime": false}));
    assert!(off["commands"].as_array().unwrap().iter().all(|c| c["source"] != "runtime"));
    // restart: generation bumps, stale catalog dropped, broadcast emitted on the state:* pattern
    let n = call(&r, "host/agent-runtime/notifyRestarted", json!({"nowMs": 1234}));
    assert_eq!(n["generation"], 1);
    assert_eq!(call(&r, "host/agent-runtime/status", json!({}))["commandCount"], 0);
    let l = call(&r, "host/commands/listAll", json!({}));
    assert!(l["commands"].as_array().unwrap().iter().all(|c| c["source"] != "runtime"));
    let ev = seen.lock().unwrap();
    assert!(ev.iter().any(|(c, e, v)| c == "broadcast" && e == "onMessage" && v["channel"] == "state:agent-runtime-restarted" && v["payload"]["generation"] == 1 && v["payload"]["restartedAt"] == 1234));
    assert!(ev.iter().any(|(_, _, v)| v["channel"] == "state:runtime-commands" && v["payload"]["count"] == 2));
}
