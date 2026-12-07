//! The one run-state case that asserts the ABSENCE of a liveness probe.
//!
//! It lives in its own test binary on purpose. `subagent_runs::set_liveness` installs a probe
//! PROCESS-GLOBAL, and cargo runs the tests inside a binary concurrently on separate threads, so in
//! `subagent_run_states.rs` this case could read the probe a sibling test had installed: a run whose
//! child is gone then projects as `lost` instead of the `running` this case asserts. It failed exactly
//! that way on gate run 47721363491 (left "lost", right "running", in 0.00s) after passing in the
//! previous run purely on scheduling luck.
//!
//! The global is the product's shape and stays: the host installs one probe for the process. The
//! serialisation here is the test's accommodation, not evidence that the global is fine. A separate
//! binary is the smallest accommodation that adds no dependency; `serial_test` would have meant a new
//! crate in the workspace and a regenerated Cargo.lock.
use reev_extensions::rpc::{Env, SubagentRunsSvc};
use reev_protocol::services::Service;
use serde_json::{json, Value};

fn svc() -> (SubagentRunsSvc, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!(
        "reev-ext-runs-noprobe-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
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

/// No probe installed means no claim: the store's own state stands, and nothing is written.
#[test]
fn without_a_probe_nothing_is_stamped() {
    let (s, _d) = svc();
    feed(&s, "run-1", "ses_gone");
    assert_eq!(rows(&s)[0]["state"], json!("running"));
    assert_eq!(rows(&s)[0]["state"], json!("running"), "and it stays that way on the next read");
}
