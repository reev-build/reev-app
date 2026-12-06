use reev_extensions::rpc::register_all;
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn call(r: &ServiceRegistry, m: &str, p: Value) -> Value {
    match r.dispatch(&format!("host/subagent-runs/{m}"), p).expect("host method") { Ok(v) => v, Err((c, msg)) => json!({"error": c, "msg": msg}) }
}
fn setup() -> (tempfile::TempDir, ServiceRegistry, Arc<Mutex<Vec<Value>>>) {
    let d = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, d.path().to_path_buf());
    let seen: Arc<Mutex<Vec<Value>>> = Default::default();
    let s2 = seen.clone();
    r.set_event_sink(Arc::new(move |_, _, v| s2.lock().unwrap().push(v)));
    (d, r, seen)
}
fn rep(r: &ServiceRegistry, id: &str, tokens: u64) -> Value {
    call(r, "report", json!({"runId": id, "parentSessionId": "s1", "agentName": "coder", "depth": 1, "tokensUsed": tokens, "contextWindow": 1000, "nowMs": 1}))
}

#[test]
fn defaults_metrics_and_policy_threshold_once_with_rearm() {
    let (_d, r, seen) = setup();
    assert_eq!(call(&r, "policyGet", json!({}))["policy"], json!({"thresholdPct": 40, "action": "compact", "maxDepth": 1, "backstopPct": 80}));
    assert_eq!(rep(&r, "a", 100)["directive"], "none");
    let x = rep(&r, "a", 400);
    assert_eq!(x["directive"], "compact");
    assert_eq!(x["contextPct"], 40.0);
    assert_eq!(rep(&r, "a", 450)["directive"], "none", "fires once per crossing");
    assert_eq!(rep(&r, "a", 380)["directive"], "none", "not re-armed inside the margin");
    assert_eq!(rep(&r, "a", 300)["directive"], "none"); // below 35 -> re-armed
    assert_eq!(rep(&r, "a", 420)["directive"], "compact");
    // A `get` row is the wire row: rpc.rs `wire_row` renames the store's own names on the way out
    // (status->state, tokensUsed->tokens, runId->id, agentName->name, updatedMs->updatedAt), which are
    // the names the app reads (app/lib/shell/subagents_hub.dart:318-336). These assert the wire.
    let run = call(&r, "get", json!({"runId": "a"}))["run"].clone();
    assert_eq!(run["tokens"], 420);
    assert_eq!(run["state"], "running");
    assert_eq!(call(&r, "list", json!({"parentSessionId": "s1"}))["runs"].as_array().unwrap().len(), 1);
    let ev = seen.lock().unwrap();
    assert!(ev.iter().any(|v| v["channel"] == "subagent.progress"));
    assert!(ev.iter().any(|v| v["channel"] == "subagent.directive" && v["payload"]["directive"] == "compact"));
    assert!(ev.iter().any(|v| v["channel"] == "state:subagent-runs"));
}

#[test]
fn backstop_off_and_per_run_threshold() {
    let (_d, r, _) = setup();
    assert!(call(&r, "policySet", json!({"source": "user", "action": "off"})).get("error").is_none());
    assert_eq!(rep(&r, "a", 600)["directive"], "none", "off: no soft action");
    assert_eq!(rep(&r, "a", 800)["directive"], "compact", "hard backstop still compacts");
    assert_eq!(rep(&r, "a", 850)["directive"], "none");
    // perAgent is gone
    assert_eq!(call(&r, "policySet", json!({"source": "user", "perAgent": {}}))["error"], "proto.invalidPayload");
    rep(&r, "b", 10);
    assert_eq!(call(&r, "thresholdSet", json!({"runId": "b", "thresholdPct": 20}))["error"], "fault.service.approvalRequired", "agent source refused");
}

#[test]
fn per_run_threshold_override_applies_to_report_and_list() {
    let (_d, r, _) = setup();
    let big = |id: &str, tokens: u64| call(&r, "report", json!({"runId": id, "parentSessionId": "s1", "agentName": "coder", "depth": 1, "tokensUsed": tokens, "contextWindow": 200000, "nowMs": 1}));
    big("c", 1000);
    assert_eq!(call(&r, "thresholdSet", json!({"source": "user", "runId": "c", "thresholdPct": 5}))["error"], "proto.invalidPayload");
    assert!(call(&r, "thresholdSet", json!({"source": "user", "runId": "c", "thresholdPct": 20})).get("error").is_none());
    assert_eq!(big("c", 39_000)["directive"], "none", "below 20% of 200k");
    assert_eq!(big("c", 41_000)["directive"], "compact");
    let run = &call(&r, "list", json!({}))["runs"][0];
    assert_eq!(run["context"]["thresholdPct"], 20);
    assert_eq!(run["context"]["overridden"], true);
    // clear: back to the 40% global default
    assert!(call(&r, "thresholdSet", json!({"source": "user", "runId": "c"})).get("error").is_none());
    assert_eq!(call(&r, "list", json!({}))["runs"][0]["context"]["thresholdPct"], 40);
    assert_eq!(call(&r, "thresholdSet", json!({"source": "user", "runId": "nope", "thresholdPct": 50}))["error"], "fault.service.notFound");
}

#[test]
fn user_only_controls_stop_compact_handoff() {
    let (_d, r, _) = setup();
    rep(&r, "a", 100);
    for (m, p) in [("stop", json!({"runId": "a"})), ("compact", json!({"runId": "a"})), ("handoff", json!({"runId": "a", "brief": "x"})), ("policySet", json!({"action": "handoff"}))] {
        assert_eq!(call(&r, m, p)["error"], "fault.service.approvalRequired", "{m}");
        let mut p2 = json!({"runId": "a", "brief": "x", "source": "agent"}); p2["source"] = json!("agent");
        assert_eq!(call(&r, m, p2)["error"], "fault.service.approvalRequired", "{m} agent");
    }
    // manual compact and stop as the user
    assert!(call(&r, "compact", json!({"source": "user", "runId": "a"})).get("error").is_none());
    assert_eq!(rep(&r, "a", 110)["directive"], "compact");
    assert_eq!(rep(&r, "a", 120)["directive"], "none");
    call(&r, "stop", json!({"source": "user", "runId": "a"}));
    assert_eq!(call(&r, "get", json!({"runId": "a"}))["run"]["state"], "stopping");
    assert_eq!(rep(&r, "a", 130)["directive"], "stop");
    let f = call(&r, "runFinished", json!({"runId": "a", "status": "done"}));
    assert_eq!(f["run"]["state"], "stopped", "a requested stop ends as stopped");
    assert_eq!(rep(&r, "a", 999)["reason"], "closed");
    assert!(call(&r, "stop", json!({"source": "user", "runId": "a"})).get("error").is_some());
}

#[test]
fn handoff_creates_successor_and_policy_handoff_needs_open_directive() {
    let (_d, r, _) = setup();
    call(&r, "policySet", json!({"source": "user", "action": "handoff"}));
    // no open directive yet: policy source refused
    rep(&r, "a", 100);
    assert_eq!(call(&r, "handoff", json!({"source": "policy", "runId": "a", "brief": "b"}))["error"], "fault.service.approvalRequired");
    assert_eq!(rep(&r, "a", 410)["directive"], "handoff");
    let h = call(&r, "handoff", json!({"source": "policy", "runId": "a", "brief": "  continue with X  "}));
    assert_eq!(h["newRunId"], "a-h1", "{h}");
    assert_eq!(h["brief"], "continue with X");
    assert_eq!(h["briefUntrusted"], true);
    let old = call(&r, "get", json!({"runId": "a"}))["run"].clone();
    assert_eq!((old["state"].as_str(), old["handoffTo"].as_str()), (Some("handedOff"), Some("a-h1")));
    let new = call(&r, "get", json!({"runId": "a-h1"}))["run"].clone();
    assert_eq!((new["state"].as_str(), new["handoffOf"].as_str(), new["tokens"].as_u64()), (Some("pending"), Some("a"), Some(0)));
    // successor starts running on its first report with fresh metrics; the old run is closed
    let x = rep(&r, "a-h1", 50);
    assert_eq!(x["directive"], "none");
    assert_eq!(call(&r, "get", json!({"runId": "a-h1"}))["run"]["state"], "running");
    assert_eq!(rep(&r, "a", 500)["reason"], "closed");
    // second handoff of a closed run, empty and oversized briefs are rejected
    assert!(call(&r, "handoff", json!({"source": "user", "runId": "a", "brief": "x"})).get("error").is_some());
    assert!(call(&r, "handoff", json!({"source": "user", "runId": "a-h1", "brief": " "})).get("error").is_some());
    assert!(call(&r, "handoff", json!({"source": "user", "runId": "a-h1", "brief": "x".repeat(20_001)})).get("error").is_some());
}

#[test]
fn depth_limit_and_policy_validation() {
    let (_d, r, _) = setup();
    let deep = |id: &str, depth: u64| call(&r, "report", json!({"runId": id, "agentName": "c", "depth": depth, "tokensUsed": 1, "contextWindow": 100}));
    assert_eq!(deep("d2", 2)["error"], "fault.service.depthExceeded");
    assert!(call(&r, "get", json!({"runId": "d2"}))["run"].is_null(), "refused run is not recorded");
    assert!(call(&r, "policySet", json!({"source": "user", "maxDepth": 3})).get("error").is_none());
    assert!(deep("d2", 2).get("error").is_none());
    assert_eq!(deep("d4", 4)["error"], "fault.service.depthExceeded");
    for bad in [json!({"maxDepth": 0}), json!({"maxDepth": 6}), json!({"thresholdPct": 1}), json!({"thresholdPct": 99}), json!({"action": "kill"}), json!({"backstopPct": 10}), json!({"thresholdPct": 85, "backstopPct": 80})] {
        let mut p = bad.clone(); p["source"] = json!("user");
        assert_eq!(call(&r, "policySet", p)["error"], "proto.invalidPayload", "{bad}");
    }
    assert_eq!(call(&r, "policyGet", json!({}))["policy"]["maxDepth"], 3);
}

#[test]
fn handoff_policy_degrades_to_compact_after_five_handoffs_and_pending_blocks_stacking() {
    use reev_extensions::subagent_runs::{Events, Store};
    let d = tempfile_dir();
    let st = Store::new(&d);
    st.set_policy(&json!({"action": "handoff"}), "user").unwrap();
    let rp = |id: &str, tok: u64| json!({"runId": id, "parentSessionId": "s", "agentName": "g", "depth": 1, "tokensUsed": tok, "contextWindow": 1000});
    let mut id = "r".to_string();
    for n in 1..=5 {
        let out = st.report(&rp(&id, 500), 1, &mut Events::default()).unwrap();
        assert_eq!(out["directive"], "handoff", "handoff #{n}");
        let h = st.handoff(&id, "brief", "policy", 2, &mut Events::default()).unwrap();
        id = h["newRunId"].as_str().unwrap().to_string();
    }
    let out = st.report(&rp(&id, 500), 3, &mut Events::default()).unwrap();
    assert_eq!(out["directive"], "compact", "limit reached: compact instead");
    assert!(out["reason"].as_str().unwrap().contains("handoff limit"));
    st.action_done(&id).unwrap();
}

fn tempfile_dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("sr-chain-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
