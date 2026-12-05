//! The `gen-ui` channel end to end through the hub registry, with the store attached the way the
//! Android bootstrap attaches it (`crates/reev-android/src/lib.rs`), and against the file layout the
//! engine itself reads (`crates/reev-android/src/inproc.rs` `FileGenUiState`).
//!
//! Before the store was attached every call answered GEN_UI_STORE_NOT_CONFIGURED even once the
//! channel was registered. This is the test that says gen-ui actually works, and that the channel
//! and the engine are looking at one file set: a state file written by hand in the engine's layout
//! is what `getState` answers, and what `setState` writes is a file the engine's walk finds.
use reev_hub::{build_registry_shared, Bootstrap};
use reev_services::cipher::Cipher;
use reev_services::host_stores::EngineGenUiStateStore;
use reev_services::rpc::Services;
use serde_json::{json, Value};
use std::sync::Arc;

fn boot(t: &tempfile::TempDir) -> reev_protocol::services::ServiceRegistry {
    let data = t.path().join("data");
    let mut services = Services::open(&data, Cipher::from_secret("s"), vec![]);
    let gen_ui_root = data.join("gen-ui");
    services.enable_gen_ui(Arc::new(EngineGenUiStateStore::open(gen_ui_root.join("state"))));
    services.enable_gen_ui_documents(gen_ui_root.join("widgets"));
    build_registry_shared(
        Bootstrap {
            home: t.path().join("home"),
            data_dir: data,
            cipher: Cipher::from_secret("s"),
            oauth_adapters: vec![],
            runtime: None,
            agent: None,
            search: None,
        },
        Some(Arc::new(services)),
    )
}

fn target(ws: &str) -> Value {
    json!({"workspacePath": ws, "sessionId": "s1", "path": format!("{ws}/.zcode/gen-ui/counter.html")})
}

/// The engine's reader, as `FileGenUiState::entries` does it: every `*.json` in the session
/// directory that carries a `path`, yielding `(path, state)`.
fn engine_entries(root: &std::path::Path, session: &str) -> Vec<(String, Value)> {
    let mut out = vec![];
    for e in std::fs::read_dir(root.join(session)).unwrap().flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        if let Some(path) = v["path"].as_str() {
            out.push((path.to_string(), v["state"].clone()));
        }
    }
    out
}

#[test]
fn gen_ui_state_and_documents_work_through_the_hub() {
    let t = tempfile::tempdir().unwrap();
    let r = boot(&t);
    let ws = t.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let tg = target(ws.to_str().unwrap());
    let state_root = t.path().join("data").join("gen-ui").join("state");

    // An unwritten widget answers null, not an error.
    let v = r.dispatch("host/gen-ui/getState", json!([tg.clone()])).unwrap().unwrap();
    assert!(v.is_null(), "fresh widget state must be null: {v}");

    // setState -> getState round-trip through the hub.
    r.dispatch("host/gen-ui/setState", json!([{"target": tg.clone(), "state": {"modelContent": {"count": 1}}}])).unwrap().unwrap();
    let v = r.dispatch("host/gen-ui/getState", json!([tg.clone()])).unwrap().unwrap();
    assert_eq!(v, json!({"modelContent": {"count": 1}, "privateContent": null}));

    // ...and the engine's own walk over the same directory sees that write, at the same path.
    let entries = engine_entries(&state_root, "s1");
    let hit = entries.iter().find(|(p, _)| p == &format!("{}/.zcode/gen-ui/counter.html", ws.to_str().unwrap()));
    let (_, state) = hit.unwrap_or_else(|| panic!("engine must see the channel's write: {entries:?}"));
    assert_eq!(state["modelContent"]["count"], 1);

    // The other direction: a state file in the engine's layout is what getState answers.
    let chart = format!("{}/.zcode/gen-ui/chart.html", ws.to_str().unwrap());
    std::fs::write(
        state_root.join("s1").join("chart.json"),
        serde_json::to_vec(&json!({"path": chart, "state": {"modelContent": {"from": "engine"}}})).unwrap(),
    )
    .unwrap();
    let v = r
        .dispatch("host/gen-ui/getState", json!([{"workspacePath": ws.to_str().unwrap(), "sessionId": "s1", "path": chart}]))
        .unwrap()
        .unwrap();
    assert_eq!(v["modelContent"]["from"], "engine", "{v}");

    // Writing that same widget through the channel reuses the engine's file instead of adding a
    // second record for one path: one widget, one file, whichever side wrote it first.
    r.dispatch("host/gen-ui/setState", json!([{"target": {"workspacePath": ws.to_str().unwrap(), "sessionId": "s1", "path": chart}, "state": {"modelContent": {"from": "channel"}}}])).unwrap().unwrap();
    let entries = engine_entries(&state_root, "s1");
    assert_eq!(entries.iter().filter(|(p, _)| p == &chart).count(), 1, "one record per widget path: {entries:?}");
    let chart_state = entries.iter().find(|(p, _)| p == &chart).map(|(_, s)| s.clone()).unwrap();
    assert_eq!(chart_state["modelContent"]["from"], "channel");

    // listState returns the records for the scope.
    let v = r.dispatch("host/gen-ui/listState", json!([{"workspacePath": ws.to_str().unwrap(), "sessionId": "s1"}])).unwrap().unwrap();
    assert_eq!(v.as_array().map(|a| a.len()), Some(2), "listState: {v}");

    // readDocument serves a file inside the host output root.
    let doc = t.path().join("data").join("gen-ui").join("widgets").join("counter.html");
    std::fs::create_dir_all(doc.parent().unwrap()).unwrap();
    std::fs::write(&doc, "<div>counter</div>").unwrap();
    let v = r
        .dispatch("host/gen-ui/readDocument", json!([{"workspacePath": ws.to_str().unwrap(), "sessionId": "s1", "path": doc.to_str().unwrap()}]))
        .unwrap()
        .unwrap();
    assert_eq!(v["html"], "<div>counter</div>", "{v}");

    // and refuses one outside it.
    let outside = t.path().join("outside.html");
    std::fs::write(&outside, "<div>nope</div>").unwrap();
    let e = r
        .dispatch("host/gen-ui/readDocument", json!([{"workspacePath": ws.to_str().unwrap(), "sessionId": "s1", "path": outside.to_str().unwrap()}]))
        .unwrap()
        .unwrap_err();
    assert!(e.1.contains("outside the host output directory"), "{e:?}");
}

#[test]
fn gen_ui_session_id_cannot_leave_the_state_root() {
    let t = tempfile::tempdir().unwrap();
    let r = boot(&t);
    let ws = t.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let e = r
        .dispatch(
            "host/gen-ui/setState",
            json!([{"target": {"workspacePath": ws.to_str().unwrap(), "sessionId": "../escape", "path": format!("{}/w.html", ws.to_str().unwrap())}, "state": {"modelContent": 1}}]),
        )
        .unwrap()
        .unwrap_err();
    assert!(e.1.contains("not a path segment"), "{e:?}");
    assert!(!t.path().join("data").join("gen-ui").join("escape").exists());
}
