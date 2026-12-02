//! Property/fuzz pass over the hub RPC surface: random and mutated params must never panic —
//! every call returns Ok or a ServiceError (which the registry maps to an error code).
//! Base params mirror the conformance fixtures; mutations flip types, inject hostile strings,
//! deep nesting and wrong arities. A panic anywhere fails the test with the repro.
use reev_services::cipher::Cipher;
use reev_services::host_stores::ReevDataGenUiStore;
use reev_services::project::ProjectService;
use reev_services::remote_projects::RemoteProjectsService;
use reev_services::rpc::Services;
use reev_services::ServiceError;
use serde_json::{json, Value};
use std::sync::Arc;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

const HOSTILE: &[&str] = &[
    "",
    "\u{0}",
    "\r\n",
    "../..",
    "/",
    "\\\\",
    "\u{e200}visualize\u{e202}",
    "../../../../etc/passwd",
    "🙂\u{202e}reversed",
    "'; DROP TABLE hosts;--",
];

fn random_string(rng: &mut Rng) -> String {
    if rng.below(3) == 0 {
        return HOSTILE[rng.below(HOSTILE.len() as u64) as usize].to_string();
    }
    let len = rng.below(64) as usize;
    (0..len).map(|_| char::from_u32(32 + (rng.below(90) as u32)).unwrap_or('x')).collect()
}

/// Random JSON value, depth-capped; occasionally a huge (but bounded) string.
fn random_value(rng: &mut Rng, depth: u32) -> Value {
    match rng.below(8) {
        0 => Value::Null,
        1 => Value::Bool(rng.below(2) == 0),
        2 => json!(rng.next() as f64 / 7.0),
        3 => Value::String(random_string(rng)),
        4 => Value::String("y".repeat(1024 + rng.below(9_000) as usize)),
        5 if depth > 0 => Value::Array((0..rng.below(5)).map(|_| random_value(rng, depth - 1)).collect()),
        6 if depth > 0 => {
            let mut m = serde_json::Map::new();
            for _ in 0..rng.below(5) {
                m.insert(random_string(rng), random_value(rng, depth - 1));
            }
            Value::Object(m)
        }
        _ => Value::Null,
    }
}

/// Mutate a fixture-derived base value: swap in a random value, shuffle array items, or
/// corrupt one object key.
fn mutate(rng: &mut Rng, base: &Value) -> Value {
    match rng.below(4) {
        0 => random_value(rng, 4),
        1 => match base {
            Value::Array(items) if !items.is_empty() => {
                let mut v = items.clone();
                let i = rng.below(v.len() as u64) as usize;
                v[i] = random_value(rng, 4);
                Value::Array(v)
            }
            _ => random_value(rng, 3),
        },
        2 => match base {
            Value::Object(m) if !m.is_empty() => {
                let mut m = m.clone();
                let k = m.keys().nth(rng.below(m.len() as u64) as usize).unwrap().clone();
                m.insert(k, random_value(rng, 4));
                Value::Object(m)
            }
            _ => random_value(rng, 3),
        },
        _ => base.clone(),
    }
}

/// Base params per (channel, method), mirroring the conformance fixtures.
fn base_cases() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("setting", "get", json!([])),
        ("setting", "update", json!([{"general": {"theme": "dark"}}])),
        ("credential", "save", json!(["fixture/demo", "demo-secret"])),
        ("credential", "load", json!(["fixture/demo"])),
        ("credential", "delete", json!(["fixture/demo"])),
        ("provider-settings", "getView", json!([])),
        ("provider-settings", "createPersonalProvider", json!([{"initialConfig": {}}])),
        ("provider-settings", "reorderPersonalProviders", json!([[]])),
        ("model-selection", "getView", json!([])),
        ("model-selection", "setDefault", json!([null])),
        ("oauth", "getProviders", json!([])),
        ("oauth", "startOAuth", json!(["unknown-provider"])),
        ("oauth", "logoutAll", json!([])),
        ("gen-ui", "listState", json!([{"workspacePath": "/ws/demo", "sessionId": "s1"}])),
        ("gen-ui", "setState", json!([{"target": {"workspacePath": "/ws/demo", "sessionId": "s1", "path": "/ws/demo/.zcode/gen-ui/c.html"}, "state": {"modelContent": 1}}])),
        ("gen-ui", "getState", json!([{"workspacePath": "/ws/demo", "sessionId": "s1", "path": "/ws/demo/.zcode/gen-ui/c.html"}])),
    ]
}

#[test]
fn random_params_never_panic_across_channels() {
    let t = tempfile::tempdir().unwrap();
    let mut svcs = Services::open(&t.path().join("hub-state"), Cipher::from_secret("fuzz secret"), vec![]);
    svcs.enable_gen_ui(Arc::new(ReevDataGenUiStore::open(&t.path().join("gen-ui.sqlite")).unwrap()));
    let proj = ProjectService::open(&t.path().join("project.sqlite"), t.path().join("workspace"), None).unwrap();
    let rp = RemoteProjectsService::open(&t.path().join("remote.sqlite"), false).unwrap();
    let mut rng = Rng(0x5EED_F00D_1234_5678);
    let cases = base_cases();
    let project_methods = ["readProjects", "readTree", "readDirectory", "saveProject", "prepareSession", "moveTask", "deleteProject", "reorderProjects", "resolveSessionDirectories"];
    let rp_methods = ["readDirectory", "saveHost", "connectHost", "addEntry", "refreshEntry", "removeEntry", "removeHost", "bindHost"];

    for round in 0..4_000u32 {
        let pick = rng.below(3);
        let (label, call): (String, Box<dyn FnOnce() -> Result<Value, ServiceError> + '_>) = if pick == 0 {
            let (ch, m, base) = &cases[rng.below(cases.len() as u64) as usize];
            let (ch, m) = (*ch, *m);
            let params = mutate(&mut rng, base);
            let args = params.as_array().cloned().unwrap_or_else(|| vec![params.clone()]);
            let svcs_ref = &svcs;
            (format!("{ch}.{m} params={params}"), Box::new(move || svcs_ref.call(ch, m, &args)))
        } else if pick == 1 {
            let m = project_methods[rng.below(project_methods.len() as u64) as usize];
            let params = random_value(&mut rng, 3);
            let args = params.as_array().cloned().unwrap_or_else(|| vec![params.clone()]);
            let proj_ref = &proj;
            (format!("project.{m} params={params}"), Box::new(move || proj_ref.call(m, &args)))
        } else {
            let m = rp_methods[rng.below(rp_methods.len() as u64) as usize];
            let params = random_value(&mut rng, 3);
            let args = params.as_array().cloned().unwrap_or_else(|| vec![params.clone()]);
            let rp_ref = &rp;
            (format!("remote-projects.{m} params={params}"), Box::new(move || rp_ref.call(m, &args, &|| {})))
        };
        // The call must run inside catch_unwind: a panic anywhere fails with the repro.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(call));
        assert!(outcome.is_ok(), "PANIC on round {round}: {label}");
        // Ok or ServiceError are both fine: the registry maps every ServiceError to a code.
        let _ = outcome.unwrap();
    }
}
