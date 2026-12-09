//! The run row as the client reads it, and the two states only the host can know.
//!
//! The store answers what it holds. Whether a run's child is still there is not something it can answer: it
//! holds rows, not processes. So the wire row is projected to the names the app reads, and a liveness probe -
//! when the host installs one - fills in the two states the store cannot derive: `blocked` (the child waits
//! on a permission) and `lost` (no running session holds the child, and nothing will ever report an end).
use reev_extensions::rpc::{Env, SubagentRunsSvc};
use reev_extensions::subagent_runs::{self, Liveness, RunLiveness};
use reev_protocol::services::Service;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

struct Probe;
impl RunLiveness for Probe {
    fn probe(&self, child: &str) -> Liveness {
        match child {
            "ses_waiting" => Liveness::WaitingPermission,
            "ses_gone" => Liveness::Gone,
            _ => Liveness::Live,
        }
    }
}

/// A fixture directory this call owns, and the only one it ever touches.
///
/// The name used to be pid plus nanoseconds, which is a name the next test can compute too: on a machine whose
/// realtime clock ticks at a millisecond (a virtualised clocksource, a container), all three tests in this binary
/// got the same directory, and the `remove_dir_all` that followed deleted the directory another test was writing
/// into. That is linux-gates 48370600837: `proto.invalidPayload` / "No such file or directory" out of the store's
/// atomic write, at the `feed` unwrap in this file. A per-process counter cannot repeat, and creating with `create_dir`
/// instead of removing first means a name that is somehow already taken is skipped rather than deleted.
fn owned_temp_dir(prefix: &str) -> std::path::PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    loop {
        let d = std::env::temp_dir().join(format!("{prefix}-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
        match std::fs::create_dir(&d) {
            Ok(()) => return d,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("the fixture cannot create {}: {e}", d.display()),
        }
    }
}

fn svc() -> (SubagentRunsSvc, std::path::PathBuf) {
    let d = owned_temp_dir("reev-ext-runs");
    (SubagentRunsSvc(Env { home: d.clone() }, Default::default()), d)
}

fn feed(s: &SubagentRunsSvc, run: &str, child: &str) {
    s.call("report", json!({"runId": run, "childSessionId": child, "parentSessionId": "ses_p",
        "agentName": "Explore", "title": "Look at the parser", "depth": 1,
        "tokensUsed": 10, "contextWindow": 200000, "turns": 1})).unwrap();
}

fn rows(s: &SubagentRunsSvc) -> Vec<Value> {
    s.call("list", json!({})).unwrap()["runs"].as_array().cloned().unwrap_or_default()
}

/// The client reads id, name, state, tokens, updatedAt. The store holds runId, agentName, status, tokensUsed,
/// updatedMs. This asserts the emitted key set, not only the values: a key that disappears or gains a twin
/// later is exactly the drift that made every row read as running.
#[test]
fn a_run_row_carries_the_names_the_client_reads_and_no_twins() {
    let (s, _d) = svc();
    feed(&s, "run-1", "ses_live");
    let r = &rows(&s)[0];
    let keys: Vec<&str> = r.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    for want in ["id", "name", "state", "tokens", "updatedAt"] {
        assert!(keys.contains(&want), "the row has no {want}: {keys:?}");
    }
    for gone in ["runId", "agentName", "status", "tokensUsed", "updatedMs"] {
        assert!(!keys.contains(&gone), "the store's own name {gone} is still on the wire: {keys:?}");
    }
    assert_eq!(r["id"], json!("run-1"));
    assert_eq!(r["name"], json!("Explore"));
    assert_eq!(r["state"], json!("running"));
    assert_eq!(r["tokens"], json!(10));
    assert_eq!(r["childSessionId"], json!("ses_live"));
    assert_eq!(r["parentSessionId"], json!("ses_p"));
    assert_eq!(r["title"], json!("Look at the parser"));
    assert!(r.get("context").is_some(), "the policy view the row has always carried");
}

#[test]
fn the_probe_fills_in_blocked_and_lost_and_only_once() {
    let (s, _d) = svc();
    feed(&s, "run-live", "ses_live");
    feed(&s, "run-waiting", "ses_waiting");
    feed(&s, "run-gone", "ses_gone");
    subagent_runs::set_liveness(Arc::new(Probe));
    let by = |id: &str, rs: &[Value]| rs.iter().find(|r| r["id"] == json!(id)).cloned().unwrap();
    let rs = rows(&s);
    assert_eq!(by("run-live", &rs)["state"], json!("running"));
    assert_eq!(by("run-waiting", &rs)["state"], json!("blocked"));
    assert_eq!(by("run-gone", &rs)["state"], json!("lost"));
    subagent_runs::clear_liveness();
    let after = rows(&s);
    assert_eq!(by("run-gone", &after)["state"], json!("lost"), "lost survives the probe going away");
    assert_eq!(by("run-waiting", &after)["state"], json!("running"), "blocked does not, and that is right");
}

/// A terminal row is never re-stamped, whatever the probe says: an ending that was reported is the truth.
#[test]
fn a_terminal_row_is_never_restamped() {
    let (s, _d) = svc();
    feed(&s, "run-1", "ses_gone");
    s.call("runFinished", json!({"runId": "run-1", "status": "done"})).unwrap();
    subagent_runs::set_liveness(Arc::new(Probe));
    assert_eq!(rows(&s)[0]["state"], json!("done"));
    subagent_runs::clear_liveness();
}
