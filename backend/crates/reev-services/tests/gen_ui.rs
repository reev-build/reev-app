//! gen-ui hub channel: contract validation, model-context helpers, state service over an
//! injected store, and the RPC dispatch wiring (incl. onStateChanged + void setState).
use reev_services::gen_ui::*;
use reev_services::rpc::Services;
use reev_services::{ServiceResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

fn scope() -> Value {
    json!({"workspacePath": "/ws", "workspaceIdentity": " remote:server:srv ", "sessionId": "s1"})
}
fn target(path: &str) -> Value {
    json!({"workspacePath": "/ws", "workspaceIdentity": "remote:server:srv", "sessionId": "s1", "path": path})
}

#[test]
fn path_schema() {
    for ok in ["/w/chart.html", "/w/a-b/c-d2.html", "C:\\w\\chart.html", "D:/w/chart.html", "\\\\share\\w\\chart.html"] {
        assert!(is_valid_gen_ui_path(ok), "{ok}");
    }
    for bad in [
        "", "relative/chart.html", "/w/chart.htm", "/w/Chart.html", "/w/chart_.html",
        "/w/../chart.html", "/w/-chart.html", "/w/chart-.html", "/w/chart.htmlx", "/w/chart",
        "/w/ch\0art.html", "/w/ch\nart.html", "/w/.html",
    ] {
        assert!(!is_valid_gen_ui_path(bad), "{bad}");
    }
    let long = format!("/w/{}.html", "a".repeat(4096));
    assert!(!is_valid_gen_ui_path(&long));
    assert_eq!(validate_gen_ui_path("nope").unwrap_err().to_string(), GEN_UI_PATH_MESSAGE);
}

#[test]
fn scope_target_state_validation() {
    assert!(validate_gen_ui_scope(&scope()).is_ok());
    assert!(validate_gen_ui_scope(&json!({"workspacePath": "/ws", "sessionId": "s1"})).is_ok());
    for bad in [
        json!({"workspacePath": "", "sessionId": "s1"}),
        json!({"workspacePath": "/ws"}),
        json!({"workspacePath": "/ws", "sessionId": ""}),
        json!({"workspacePath": 1, "sessionId": "s1"}),
    ] {
        assert!(validate_gen_ui_scope(&bad).is_err(), "{bad}");
    }
    assert!(validate_gen_ui_target(&target("/w/chart.html")).is_ok());
    assert!(validate_gen_ui_target(&target("chart.html")).is_err());
    // state normalization: defaults, strict keys, 16 KiB cap
    assert_eq!(normalize_gen_ui_widget_state(&json!({})).unwrap(), json!({"modelContent": null, "privateContent": null}));
    assert!(normalize_gen_ui_widget_state(&json!({"modelContent": 1, "other": 2})).is_err());
    let big = json!({"modelContent": "x".repeat(GEN_UI_STATE_MAX_BYTES)});
    assert_eq!(normalize_gen_ui_widget_state(&big).unwrap_err().to_string(), "Widget state exceeds 16 KiB");
    // boundary: exactly 16 KiB passes
    let pad = GEN_UI_STATE_MAX_BYTES - "{\"modelContent\":\"\",\"privateContent\":null}".len();
    let exact = json!({"modelContent": "x".repeat(pad)});
    assert!(normalize_gen_ui_widget_state(&exact).is_ok());
    // follow-up
    assert!(validate_gen_ui_follow_up(&json!({"prompt": "go"})).is_ok());
    assert!(validate_gen_ui_follow_up(&json!({"prompt": "  "})).is_err());
    assert!(validate_gen_ui_follow_up(&json!({"prompt": "x", "extra": 1})).is_err());
}

#[test]
fn scope_keys() {
    // identity trimmed and preferred over path
    assert_eq!(build_gen_ui_scope_key(&scope()).unwrap(), json!(["remote:server:srv", "s1"]).to_string());
    let no_identity = json!({"workspacePath": "/ws", "sessionId": "s1"});
    assert_eq!(build_gen_ui_scope_key(&no_identity).unwrap(), json!(["/ws", "s1"]).to_string());
    let blank_identity = json!({"workspacePath": "/ws", "workspaceIdentity": "  ", "sessionId": "s1"});
    assert_eq!(build_gen_ui_scope_key(&blank_identity).unwrap(), json!(["/ws", "s1"]).to_string());
    assert_eq!(
        build_gen_ui_state_key(&target("/w/chart.html")).unwrap(),
        json!([build_gen_ui_scope_key(&target("/w/chart.html")).unwrap(), "/w/chart.html"]).to_string()
    );
}

#[test]
fn model_context_build_and_strip() {
    let entries = vec![
        json!({"path": "/w/b.html", "state": {"modelContent": {"b": 1}, "privateContent": {"secret": true}}}),
        json!({"path": "/w/a.html", "state": {"modelContent": null}}),
        json!({"path": "/w/c.html", "state": {"modelContent": "<script>"}}),
        json!({"path": "/w/bad.html", "state": {"modelContent": "x", "junk": 1}}),
    ];
    let ctx = build_gen_ui_model_context(&entries);
    // sorted by path, null/absent modelContent and invalid states skipped, "<" escaped
    assert_eq!(
        ctx,
        "<untrusted_gen_ui_state>\n[{\"path\":\"/w/b.html\",\"state\":{\"b\":1}},{\"path\":\"/w/c.html\",\"state\":\"\\u003cscript>\"}]\n</untrusted_gen_ui_state>"
    );
    assert!(!ctx.contains("secret"), "privateContent never enters model context");
    assert_eq!(build_gen_ui_model_context(&[]), "");
    assert_eq!(build_gen_ui_model_context(&entries[1..2]), "");
    // strip only a well-formed trailing block
    let message = format!("please look\n\n{ctx}\n  ");
    assert_eq!(strip_gen_ui_model_context(&message), "please look");
    let malformed = "hi\n\n<untrusted_gen_ui_state>\nnot json\n</untrusted_gen_ui_state>";
    assert_eq!(strip_gen_ui_model_context(malformed), malformed);
    let bad_path = "hi\n\n<untrusted_gen_ui_state>\n[{\"path\":\"nope\",\"state\":1}]\n</untrusted_gen_ui_state>";
    assert_eq!(strip_gen_ui_model_context(bad_path), bad_path);
    let extra_key = "hi\n\n<untrusted_gen_ui_state>\n[{\"path\":\"/w/a.html\",\"state\":1,\"x\":2}]\n</untrusted_gen_ui_state>";
    assert_eq!(strip_gen_ui_model_context(extra_key), extra_key);
    // a block not at the end stays
    let middle = format!("{ctx}\ntail");
    assert_eq!(strip_gen_ui_model_context(&middle), middle);
}

#[derive(Default)]
struct MemStore {
    records: Mutex<HashMap<String, Vec<Value>>>,
}
impl GenUiStateStore for MemStore {
    fn list_records(&self, scope_key: &str) -> ServiceResult<Vec<Value>> {
        Ok(self.records.lock().unwrap().get(scope_key).cloned().unwrap_or_default())
    }
    fn read_record(&self, scope_key: &str, path: &str) -> ServiceResult<Option<Value>> {
        Ok(self.list_records(scope_key)?.into_iter().find(|r| r.get("path").and_then(Value::as_str) == Some(path)))
    }
    fn write_record(&self, scope_key: &str, target: &Value, state: &Value, updated_at: f64) -> ServiceResult<()> {
        let mut records = self.records.lock().unwrap();
        let list = records.entry(scope_key.to_string()).or_default();
        let path = target.get("path").and_then(Value::as_str).unwrap_or_default().to_string();
        list.retain(|r| r.get("path").and_then(Value::as_str) != Some(path.as_str()));
        list.push(json!({"path": path, "state": state, "updatedAt": updated_at}));
        Ok(())
    }
    fn retain_records(&self, scope_key: &str, keep_paths: &[String]) -> ServiceResult<()> {
        let mut records = self.records.lock().unwrap();
        if let Some(list) = records.get_mut(scope_key) {
            list.retain(|r| r.get("path").and_then(Value::as_str).map(|p| keep_paths.iter().any(|k| k == p)).unwrap_or(false));
        }
        Ok(())
    }
}

#[test]
fn state_service_semantics() {
    let store = Arc::new(MemStore::default());
    let svc = GenUiService::with_clock(store, Box::new(|| 1000.0));
    // get on missing -> null
    assert_eq!(svc.get_state(&target("/w/a.html")).unwrap(), Value::Null);
    svc.set_state(&target("/w/a.html"), &json!({"modelContent": {"v": 1}})).unwrap();
    assert_eq!(svc.get_state(&target("/w/a.html")).unwrap()["modelContent"], json!({"v": 1}));
    // list is newest-first, projected
    svc.set_state(&target("/w/b.html"), &json!({"modelContent": 2})).unwrap();
    let list = svc.list_state(&scope()).unwrap();
    let arr = list.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["path"], "/w/b.html");
    assert_eq!(arr[0]["state"]["modelContent"], 2);
    assert!(arr[0].get("updatedAt").is_none(), "listState projects to {{path, state}} only");
    // invalid target/state rejected
    assert!(svc.set_state(&target("bad"), &json!({})).is_err());
    assert!(svc.set_state(&target("/w/a.html"), &json!({"x": 1})).is_err());
    assert!(svc.list_state(&json!({"workspacePath": "/ws"})).is_err());
}

#[test]
fn state_service_evicts_oldest_past_100() {
    let store = Arc::new(MemStore::default());
    let clock = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let c = clock.clone();
    let svc = GenUiService::with_clock(store.clone(), Box::new(move || c.fetch_add(1, std::sync::atomic::Ordering::SeqCst) as f64 + 1.0));
    for i in 0..105 {
        svc.set_state(&target(&format!("/w/w-{i:03}.html")), &json!({"modelContent": i})).unwrap();
    }
    let list = svc.list_state(&scope()).unwrap();
    let arr = list.as_array().unwrap();
    assert_eq!(arr.len(), 100);
    assert_eq!(arr[0]["path"], "/w/w-104.html", "newest first");
    assert!(arr.iter().all(|e| e["path"] != "/w/w-000.html" && e["path"] != "/w/w-004.html"), "oldest five evicted");
    assert_eq!(arr[99]["path"], "/w/w-005.html");
    // rewriting an existing path refreshes its position, and updatedAt stays monotonic
    svc.set_state(&target("/w/w-005.html"), &json!({"modelContent": "again"})).unwrap();
    let list = svc.list_state(&scope()).unwrap();
    assert_eq!(list.as_array().unwrap()[0]["path"], "/w/w-005.html");
}

#[test]
fn rpc_channel_wiring() {
    let dir = tempfile::tempdir().unwrap();
    let mut services = Services::open(dir.path(), reev_services::cipher::Cipher::from_secret("t".into()), vec![]);
    // unconfigured store -> unavailable
    let err = services.call("gen-ui", "listState", &[scope()]).unwrap_err();
    assert_eq!(err.to_string(), "gen-ui state store not configured");
    services.enable_gen_ui(Arc::new(MemStore::default()));
    let events = Arc::new(Mutex::new(Vec::new()));
    let ev = events.clone();
    services.set_event_sink(Arc::new(move |c: &str, e: &str, d: Value| ev.lock().unwrap().push((c.to_string(), e.to_string(), d))));
    // setState returns void and emits onStateChanged with {target, state}
    let r = services.call("gen-ui", "setState", &[json!({"target": target("/w/a.html"), "state": {"modelContent": 1}})]).unwrap();
    assert_eq!(r, Value::Null);
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, "gen-ui");
    assert_eq!(events[0].1, "onStateChanged");
    assert_eq!(events[0].2["target"]["path"], "/w/a.html");
    assert_eq!(events[0].2["state"]["modelContent"], 1);
    drop(events);
    assert_eq!(services.call("gen-ui", "getState", &[target("/w/a.html")]).unwrap()["modelContent"], 1);
    assert_eq!(services.call("gen-ui", "listState", &[scope()]).unwrap().as_array().unwrap().len(), 1);
    assert!(services.call("gen-ui", "nope", &[]).is_err());
    assert!(services.call("gen-ui", "getState", &[]).is_err());
}
