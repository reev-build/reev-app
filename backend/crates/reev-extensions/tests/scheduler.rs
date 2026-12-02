use reev_extensions::rpc::register_all;
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};

fn setup() -> (tempfile::TempDir, ServiceRegistry) {
    let d = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, d.path().to_path_buf());
    (d, r)
}
fn call(r: &ServiceRegistry, m: &str, p: Value) -> Value {
    match r.dispatch(m, p).expect("host method") { Ok(v) => v, Err((c, msg)) => json!({"error": c, "msg": msg}) }
}
fn auto(extra: Value) -> Value {
    let mut a = json!({"name":"Daily","prompt":"summarize","workspace":"/w","schedule":{"cron":"0 * * * *"},"budget":{"maxTurns":10,"maxTokens":1000,"maxUsd":1.0}});
    for (k, v) in extra.as_object().unwrap() { a[k] = v.clone(); }
    a
}
const H: i64 = 3_600_000;

#[test]
fn validation_and_agent_cannot_edit() {
    let (_d, r) = setup();
    let mut bad = auto(json!({}));
    bad.as_object_mut().unwrap().remove("budget");
    assert_eq!(call(&r, "host/scheduler/save", json!({"automation": bad}))["error"], "proto.invalidPayload");
    assert_eq!(call(&r, "host/scheduler/save", json!({"automation": auto(json!({"budget": {"maxTurns":0,"maxTokens":1,"maxUsd":1}}))}))["error"], "proto.invalidPayload");
    assert_eq!(call(&r, "host/scheduler/save", json!({"automation": auto(json!({"permissionProfile":"bypassPermissions"}))}))["error"], "proto.invalidPayload");
    assert_eq!(call(&r, "host/scheduler/save", json!({"automation": auto(json!({"schedule":{"cron":"bad"}}))}))["error"], "proto.invalidPayload");
    // agent-originated writes need user approval
    assert_eq!(call(&r, "host/scheduler/save", json!({"automation": auto(json!({})), "source": "agent"}))["error"], "fault.service.approvalRequired");
    let ok = call(&r, "host/scheduler/save", json!({"automation": auto(json!({}))}));
    assert_eq!(ok["automation"]["id"], "daily");
    assert_eq!(ok["automation"]["permissionProfile"], "readonly", "restrictive default");
    assert_eq!(call(&r, "host/scheduler/delete", json!({"id":"daily","source":"agent"}))["error"], "fault.service.approvalRequired");
    assert_eq!(call(&r, "host/scheduler/setEnabled", json!({"id":"daily","enabled":false,"source":"agent"}))["error"], "fault.service.approvalRequired");
    assert_eq!(call(&r, "host/scheduler/list", json!({"nowMs": 0}))["automations"].as_array().unwrap().len(), 1);
}

#[test]
fn tick_runs_overlap_and_records() {
    let (_d, r) = setup();
    call(&r, "host/scheduler/save", json!({"automation": auto(json!({"jitterSec": 0}))}));
    assert_eq!(call(&r, "host/scheduler/tick", json!({"nowMs": 10 * H}))["start"].as_array().unwrap().len(), 0, "first tick only stamps creation");
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 11 * H + 5}));
    let d = &t["start"][0];
    assert_eq!(d["automationId"], "daily");
    assert_eq!(d["unattended"], true);
    assert_eq!(d["permissionProfile"], "readonly");
    let run = d["runId"].as_str().unwrap().to_string();
    call(&r, "host/scheduler/runStarted", json!({"runId": run, "sessionId": "s1"}));
    // next hour: previous run still active -> overlap skip recorded as missed, nothing started
    let t2 = call(&r, "host/scheduler/tick", json!({"nowMs": 12 * H + 5}));
    assert_eq!(t2["start"].as_array().unwrap().len(), 0);
    let runs = call(&r, "host/scheduler/runs", json!({}));
    assert!(runs["runs"].as_array().unwrap().iter().any(|x| x["status"] == "missed" && x["summary"] == "previous run still active"));
    let long = "x".repeat(5000);
    let f = call(&r, "host/scheduler/runFinished", json!({"runId": run, "status":"ok","summary": long,"changedFiles":["a.rs"],"costUsd":0.12,"durationMs":900,"nowMs": 12 * H + 10}));
    assert_eq!(f["push"]["kind"], "finished");
    assert_eq!(f["push"]["body"], "Automation finished: Daily");
    let runs = call(&r, "host/scheduler/runs", json!({"automationId":"daily"}));
    let rr = runs["runs"].as_array().unwrap().iter().find(|x| x["runId"] == run.as_str()).unwrap();
    assert_eq!(rr["summary"].as_str().unwrap().len(), 2000);
    assert_eq!(rr["sessionId"], "s1");
    assert!(runs["unread"].as_u64().unwrap() >= 2);
    call(&r, "host/scheduler/markRead", json!({}));
    assert_eq!(call(&r, "host/scheduler/unread", json!({}))["unread"], 0);
}

#[test]
fn missed_runs_collapse_and_restart_recovery() {
    let (_d, r) = setup();
    call(&r, "host/scheduler/save", json!({"automation": auto(json!({"jitterSec": 0}))}));
    call(&r, "host/scheduler/tick", json!({"nowMs": 10 * H}));
    // hub was off for 5 hours
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 15 * H + 1000}));
    assert_eq!(t["start"].as_array().unwrap().len(), 1, "one catch-up run, not five");
    let runs = call(&r, "host/scheduler/runs", json!({}));
    assert!(runs["runs"].as_array().unwrap().iter().any(|x| x["status"] == "missed" && x["summary"].as_str().unwrap().contains("4 runs missed")));
    // restart: the running run is marked failed
    assert_eq!(call(&r, "host/scheduler/recover", json!({"nowMs": 15 * H + 2000}))["interrupted"], 1);
    assert!(call(&r, "host/scheduler/runs", json!({}))["runs"].as_array().unwrap().iter().any(|x| x["summary"] == "interrupted by restart"));
}

#[test]
fn approval_pause_timeout_and_concurrency_cap() {
    let (_d, r) = setup();
    call(&r, "host/scheduler/save", json!({"automation": auto(json!({"jitterSec": 0}))}));
    call(&r, "host/scheduler/save", json!({"automation": auto(json!({"name":"Other","jitterSec":0}))}));
    call(&r, "host/scheduler/tick", json!({"nowMs": 10 * H}));
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 11 * H + 1}));
    assert_eq!(t["start"].as_array().unwrap().len(), 1, "default concurrency cap is 1");
    let run = t["start"][0]["runId"].as_str().unwrap().to_string();
    let aid = t["start"][0]["automationId"].as_str().unwrap().to_string();
    let p = call(&r, "host/scheduler/needsApproval", json!({"runId": run, "what": "Bash: rm -rf build", "nowMs": 11 * H + 2}));
    assert_eq!(p["push"]["kind"], "approval");
    assert!(!p["push"]["body"].as_str().unwrap().contains("rm"), "push body is generic");
    // deferred automation starts on a later tick once the slot is free? still blocked while paused run holds the slot count? paused run is not 'running'
    let t2 = call(&r, "host/scheduler/tick", json!({"nowMs": 11 * H + 3}));
    assert_eq!(t2["start"].as_array().unwrap().len(), 1);
    assert_ne!(t2["start"][0]["automationId"], aid.as_str());
    // 24h later the paused run is cancelled
    call(&r, "host/scheduler/tick", json!({"nowMs": 11 * H + 2 + 24 * H + 1}));
    let runs = call(&r, "host/scheduler/runs", json!({"automationId": aid}));
    assert!(runs["runs"].as_array().unwrap().iter().any(|x| x["runId"] == run.as_str() && x["status"] == "cancelled" && x["summary"] == "approval timed out"));
}

#[test]
fn push_rules_and_templates() {
    let (_d, r) = setup();
    call(&r, "host/scheduler/save", json!({"automation": auto(json!({"jitterSec": 0}))}));
    call(&r, "host/scheduler/settings", json!({"muted": true}));
    call(&r, "host/scheduler/tick", json!({"nowMs": 10 * H}));
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 11 * H + 1}));
    let run = t["start"][0]["runId"].as_str().unwrap().to_string();
    assert!(call(&r, "host/scheduler/runFinished", json!({"runId": run, "status":"failed","nowMs": 11 * H + 9}))["push"].is_null(), "muted");
    call(&r, "host/scheduler/settings", json!({"quietHours": {"startHour": 22, "endHour": 7}}));
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 12 * H + 1}));
    let run = t["start"][0]["runId"].as_str().unwrap().to_string();
    // 12:00 UTC is outside 22-07, so failure pushes
    assert_eq!(call(&r, "host/scheduler/runFinished", json!({"runId": run, "status":"failed","nowMs": 12 * H + 9}))["push"]["kind"], "failed");
    let tpl = call(&r, "host/scheduler/templates", json!({"workspace": "/w"}))["templates"].clone();
    assert_eq!(tpl.as_array().unwrap().len(), 4);
    for t in tpl.as_array().unwrap() {
        assert!(call(&r, "host/scheduler/save", json!({"automation": t}))["automation"]["enabled"] == false);
    }
}

#[test]
fn rule_oneshot_and_named_cron_schedules() {
    let (_d, r) = setup();
    // one-shot at a fixed time fires once
    call(&r, "host/scheduler/save", json!({"source":"user","automation": auto(json!({"id":"once","schedule":{"runAt":10_000_000_000i64}}))}));
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 9_999_999_000i64}));
    assert!(t["start"].as_array().map(|a| a.is_empty()).unwrap_or(true), "{t}");
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 10_000_100_000i64}));
    let s = t["start"].as_array().unwrap();
    assert_eq!(s.len(), 1, "{t}");
    let rid = s[0]["runId"].as_str().unwrap().to_string();
    call(&r, "host/scheduler/runFinished", json!({"runId": rid, "status":"ok","summary":"x","nowMs": 10_000_200_000i64}));
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 10_100_000_000i64}));
    assert!(t["start"].as_array().map(|a| a.is_empty()).unwrap_or(true), "{t}");
    // weekday cron name + L (last day) accepted; garbage rejected; bad rule rejected
    for c in ["0 9 * * MON-FRI", "0 0 L * *", "0 9 * * 1#2"] {
        let v = call(&r, "host/scheduler/save", json!({"source":"user","automation": auto(json!({"id":"c","schedule":{"cron":c}}))}));
        assert!(v.get("error").is_none(), "{c}: {v}");
    }
    assert_eq!(call(&r, "host/scheduler/save", json!({"source":"user","automation": auto(json!({"schedule":{"rule":{"unit":"daily","interval":0,"hour":99,"minute":0,"anchorAt":0}}}))}))["error"], "proto.invalidPayload");
    // daily rule
    let v = call(&r, "host/scheduler/save", json!({"source":"user","automation": auto(json!({"id":"d","schedule":{"rule":{"unit":"daily","interval":1,"hour":9,"minute":30,"anchorAt":0}}}))}));
    assert!(v.get("error").is_none(), "{v}");
}

#[test]
fn off_peak_deferral_and_budget_enforcement() {
    let (_d, r) = setup();
    call(&r, "host/scheduler/save", json!({"source":"user","automation": auto(json!({"jitterSec": 0, "offPeakOnly": true}))}));
    call(&r, "host/scheduler/tick", json!({"nowMs": 10 * H}));
    // due, but off-peak closed: nothing starts and nothing is recorded
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 11 * H + 5, "offPeak": false}));
    assert_eq!(t["start"].as_array().unwrap().len(), 0);
    assert_eq!(call(&r, "host/scheduler/runs", json!({}))["runs"].as_array().unwrap().len(), 0);
    // window opens: it fires
    let t = call(&r, "host/scheduler/tick", json!({"nowMs": 11 * H + 10, "offPeak": true}));
    let run = t["start"][0]["runId"].as_str().unwrap().to_string();
    assert_eq!(t["start"][0]["budget"]["maxTurns"], 10.0);
    // budget caps: maxTurns 10, maxTokens 1000, maxUsd 1.0
    let chk = |turns: u64, tokens: u64, usd: f64| call(&r, "host/scheduler/budgetCheck", json!({"runId": run, "turns": turns, "tokens": tokens, "usd": usd}));
    assert_eq!(chk(3, 100, 0.1)["exceeded"], false);
    assert_eq!(chk(10, 100, 0.1)["cap"], "maxTurns");
    assert_eq!(chk(3, 1000, 0.1)["cap"], "maxTokens");
    assert_eq!(chk(3, 100, 1.0)["cap"], "maxUsd");
    // finished runs and unknown runs are never reported as exceeded
    call(&r, "host/scheduler/runFinished", json!({"runId": run, "status":"failed","summary":"budget","nowMs": 11 * H + 20}));
    assert_eq!(chk(99, 99999, 99.0)["exceeded"], false);
    assert_eq!(call(&r, "host/scheduler/budgetCheck", json!({"runId":"nope","turns":99}))["exceeded"], false);
}
