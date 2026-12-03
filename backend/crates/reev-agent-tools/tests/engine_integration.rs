//! Real `reev_agent_core::Engine` + `AgentTools`: model asks for Write (permission prompt), Read, Bash.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use reev_agent_tools::runtime::{AgentTools, ToolsConfig};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

#[test]
fn engine_runs_real_tools_with_permission_prompt() {
    let d = tempfile::tempdir().unwrap();
    let cwd = d.path().to_string_lossy().to_string();
    let file = format!("{cwd}/ملاحظات.txt");
    let steps = vec![
        vec![tc("c1", "Write", json!({"file_path": file, "content": "أهلاً\nsecond\n"}))],
        vec![tc("c2", "Read", json!({"file_path": file}))],
        vec![tc("c3", "Bash", json!({"command": "wc -l < ملاحظات.txt"}))],
        vec![ModelEvent::Text("done".into())],
    ];
    let model = Arc::new(ScriptedModel::new(steps));
    let tools = Arc::new(AgentTools::builtin(ToolsConfig { allow: vec!["Bash(wc:*)".into()], ..Default::default() }));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), model.clone(), tools));
    let asked = Arc::new(Mutex::new(vec![]));
    let (a2, e2) = (asked.clone(), e.clone());
    e.set_request_handler(Arc::new(move |id, _method, params| {
        a2.lock().unwrap().push(params["toolName"].as_str().unwrap_or("").to_string());
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
    }));
    let sid = e.handle("session/create", json!({"cwd": cwd})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
    assert!(e.wait_idle(&sid, Duration::from_secs(20)));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "أهلاً\nsecond\n");
    // only the Write needed a prompt: Read is auto-allowed, `wc` matches the allow rule
    assert_eq!(asked.lock().unwrap().as_slice(), ["Write"]);
    let reqs = model.requests.lock().unwrap();
    let results: Vec<String> = reqs
        .last()
        .unwrap()
        .messages
        .iter()
        .flat_map(|m| m.parts.iter())
        .filter_map(|p| match p {
            Part::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .collect();
    assert!(results[1].contains("     1\tأهلاً"), "{}", results[1]);
    assert!(results[2].trim() == "2", "{}", results[2]);
}

#[cfg(feature = "auth")]
#[test]
fn manage_providers_over_real_registry() {
    use reev_agent_auth::catalog::CatalogStore;
    use reev_agent_auth::manage::ProviderTool;
    use reev_agent_auth::manager::AuthManager;
    use reev_agent_auth::registry::*;
    use reev_agent_auth::token::MemoryTokenStore;
    use reev_agent_tools::{admin::ManageProviders, Tool};
    use std::sync::Arc;
    struct NoSecrets;
    impl SecretResolver for NoSecrets {
        fn secret(&self, _: &str) -> Option<String> { None }
    }
    let d = tempfile::tempdir().unwrap();
    let cat = Arc::new(CatalogStore::open("http://127.0.0.1:9/none", d.path().join("cat"), 3600).unwrap());
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let reg = Arc::new(ProviderRegistry::open(d.path().join("providers.json"), cat, auth, Arc::new(NoSecrets)).unwrap());
    let t = ManageProviders { admin: Arc::new(ProviderTool::new(reg)) };
    assert!(t.input_schema()["properties"]["action"]["enum"].as_array().unwrap().iter().any(|x| x == "refresh_models"));
    assert_eq!(t.kind_for(&serde_json::json!({"action":"get"})), reev_agent_tools::ToolKind::Read);
    assert_eq!(t.kind_for(&serde_json::json!({"action":"remove"})), reev_agent_tools::ToolKind::Admin);
}

#[test]
fn bash_cd_does_not_move_write_root() {
    // Device bug (dea841b, pre-overlay-94): a Write landed in the shell's cwd instead of the
    // session workspace root — the Files panel and terminal use the workspace root.
    let d = tempfile::tempdir().unwrap();
    let cwd = d.path().to_string_lossy().to_string();
    std::fs::create_dir_all(d.path().join("subdir")).unwrap();
    let steps = vec![
        vec![tc("c1", "Bash", json!({"command": "cd subdir"}))],
        vec![tc("c2", "Write", json!({"file_path": "a.txt", "content": "x\n"}))],
        vec![ModelEvent::Text("done".into())],
    ];
    let model = Arc::new(ScriptedModel::new(steps));
    let tools = Arc::new(AgentTools::builtin(ToolsConfig::default()));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), model, tools));
    e.set_request_handler(Arc::new(|_, _, _| {}));
    let sid = e.handle("session/create", json!({"cwd": cwd, "mode": "yolo"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
    assert!(e.wait_idle(&sid, Duration::from_secs(20)));
    assert_eq!(std::fs::read_to_string(d.path().join("a.txt")).unwrap(), "x\n", "Write resolves against the session root");
    assert!(!d.path().join("subdir/a.txt").exists(), "Write must not follow the Bash cd");
}
