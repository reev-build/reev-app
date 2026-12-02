//! `SubagentRunsPort` over `reev_extensions::subagent_runs::Store` (the same `<files_dir>/.zcode/v2/subagent-runs.json`
//! the `host/subagent-runs/*` RPC channel reads, so the UI and the engine see one policy and one run list).
//! Store events (run state/context %, progress, directives) are forwarded through `on_broadcast(channel, payload)`
//! with the same channel names the `host/subagent-runs/*` commands use (`state:subagent-runs`, `subagent.progress`,
//! `subagent.directive`), so the policy runner's own report/handoff/finish calls reach clients live.
use reev_agent_core::engine::subruns::SubagentRunsPort;
use reev_extensions::subagent_runs::{Events, Store};
use serde_json::Value;
use std::path::Path;

pub type Broadcast = std::sync::Arc<dyn Fn(&str, Value) + Send + Sync>;

pub struct StorePort {
    store: Store,
    on_broadcast: Option<Broadcast>,
}

impl StorePort {
    pub fn new(files_dir: &Path) -> Self {
        Self { store: Store::new(&files_dir.join(".zcode").join("v2")), on_broadcast: None }
    }

    pub fn with_broadcast(mut self, f: Broadcast) -> Self {
        self.on_broadcast = Some(f);
        self
    }

    fn flush(&self, ev: Events) {
        let Some(f) = &self.on_broadcast else { return };
        for (id, status, pct) in ev.changed {
            f("state:subagent-runs", serde_json::json!({"runId": id, "status": status, "contextPct": pct}));
        }
        if let Some(p) = ev.progress {
            f("subagent.progress", p);
        }
        if let Some((id, d)) = ev.directive {
            f("subagent.directive", serde_json::json!({"runId": id, "directive": d}));
        }
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl SubagentRunsPort for StorePort {
    fn report(&self, p: &Value) -> Result<Value, String> {
        let mut ev = Events::default();
        let r = self.store.report(p, now_ms(), &mut ev).map_err(|e| match e {
            reev_extensions::subagent_runs::Err::Depth(m) => format!("fault.service.depthExceeded: {m}"),
            other => format!("{other:?}"),
        });
        self.flush(ev);
        r
    }
    fn handoff(&self, run_id: &str, brief: &str) -> Result<Value, String> {
        let mut ev = Events::default();
        let r = self.store.handoff(run_id, brief, "policy", now_ms(), &mut ev).map_err(|e| format!("{e:?}"));
        self.flush(ev);
        r
    }
    fn run_finished(&self, run_id: &str, status: &str) {
        let mut ev = Events::default();
        let _ = self.store.run_finished(run_id, status, &mut ev);
        self.flush(ev);
    }
    fn action_done(&self, run_id: &str) {
        let _ = self.store.action_done(run_id);
    }
    fn max_depth(&self) -> u64 {
        self.store.policy()["maxDepth"].as_u64().unwrap_or(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn report_finish_and_depth_use_the_shared_store() {
        let t = tempfile::tempdir().unwrap();
        let p = StorePort::new(t.path());
        assert_eq!(p.max_depth(), 1);
        let r = p.report(&json!({"runId": "run-1", "parentSessionId": "sess_a", "agentName": "g", "depth": 1, "tokensUsed": 100, "contextWindow": 1000, "turns": 1})).unwrap();
        assert_eq!(r["directive"], "none");
        // 5 of 10 = past the default 40% threshold -> compact directive
        let r = p.report(&json!({"runId": "run-1", "parentSessionId": "sess_a", "agentName": "g", "depth": 1, "tokensUsed": 500, "contextWindow": 1000, "turns": 2})).unwrap();
        assert_eq!(r["directive"], "compact", "{r}");
        p.run_finished("run-1", "done");
        // a second reader of the same dir (the RPC channel) sees the run closed
        let st = Store::new(&t.path().join(".zcode").join("v2"));
        assert_eq!(st.get("run-1").unwrap()["status"], "done");
        let e = p.report(&json!({"runId": "run-2", "depth": 2, "tokensUsed": 1, "contextWindow": 1000})).unwrap_err();
        assert!(e.contains("depthExceeded"), "{e}");
    }

    #[test]
    fn store_events_are_broadcast() {
        let t = tempfile::tempdir().unwrap();
        let seen: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
        let s2 = seen.clone();
        let p = StorePort::new(t.path()).with_broadcast(std::sync::Arc::new(move |c: &str, _v: Value| s2.lock().unwrap().push(c.to_string())));
        p.report(&json!({"runId": "run-9", "parentSessionId": "sess_a", "agentName": "g", "depth": 1, "tokensUsed": 500, "contextWindow": 1000, "turns": 2})).unwrap();
        p.run_finished("run-9", "done");
        assert!(seen.lock().unwrap().iter().any(|c| c == "state:subagent-runs"), "{:?}", seen.lock().unwrap());
    }
}
