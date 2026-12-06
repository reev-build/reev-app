//! The liveness probe behind the subagent run rows, over the engine that owns the child sessions.
//!
//! `reev_extensions::subagent_runs` holds the rows; it cannot answer whether a child is still
//! running, because it holds rows and not processes. The engine can. This module is the one place
//! the two are joined, and `install` is called once by the host that built the engine, after the
//! handle exists and before anything can read a run row.
//!
//! With a probe installed, `subagent-runs.list` derives `blocked` for a child parked on a
//! permission and writes `lost` for one nothing is running. With none installed the store makes no
//! claim and stamps nothing, which is why a build that never installs leaves a crashed subagent on
//! screen as `running` forever.

use std::sync::Arc;

use reev_extensions::subagent_runs::{self, Liveness, RunLiveness};

struct LiveFromEngine(Arc<reev_agent_core::Engine>);

impl RunLiveness for LiveFromEngine {
    fn probe(&self, child: &str) -> Liveness {
        match self.0.live_status(child) {
            // The live map is the only source of truth for a running child, so absence from it is
            // not "unknown, assume fine": nothing is running that child and nothing will ever
            // report a terminal state for it. Softening this to a waiting state, or to `Live`, is
            // what leaves a dead subagent on screen as running.
            None => Liveness::Gone,
            Some(reev_agent_core::Status::WaitingPermission) => Liveness::WaitingPermission,
            // Catch-all on purpose: a `Status` variant added later must default to alive-and-
            // visible. An explicit arm above this line would pin the new state instead, silently.
            Some(_) => Liveness::Live,
        }
    }
}

/// Install the probe over `engine`.
///
/// This overwrites: a second install in the same process replaces the first and the previous probe
/// is gone with no way back. So a test that installs its own probe owns this process static until it
/// calls `clear_liveness`, and a test that installs without clearing answers from whichever probe
/// went in last - a passing test reading the wrong engine rather than a crash.
///
/// Returns whether a probe was already installed, so a boot path can assert it replaced nothing.
pub fn install(engine: reev_agent_core::Engine) -> bool {
    let replaced = subagent_runs::liveness().is_some();
    subagent_runs::set_liveness(Arc::new(LiveFromEngine(Arc::new(engine))));
    replaced
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::store::MemStore;
    use reev_agent_core::testing::{FakeTools, ScriptedModel};
    use reev_agent_core::{Engine, EngineConfig, ModelEvent, Status, ToolCall};
    use serde_json::json;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// `install` writes one process-wide static, so the tests that write it take turns: without this
    /// one test's `clear_liveness` lands inside another's install, and the replace assertion below
    /// would be a coin flip.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn engine(steps: Vec<Vec<ModelEvent>>) -> Engine {
        Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(FakeTools)))
    }

    fn session(eng: &Engine) -> String {
        eng.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string()
    }

    /// The whole point of the probe: a child the engine is not holding reads `Gone`, and the same
    /// child reads `Live` while it is held. The derivation follows live state, not the row.
    #[test]
    fn the_probe_follows_the_engines_live_map() {
        let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        subagent_runs::clear_liveness();
        let eng = engine(vec![]);
        assert!(!install(eng.clone()), "the first install replaces nothing");
        assert!(install(eng.clone()), "a second install replaces the first, and says so");
        let probe = subagent_runs::liveness().expect("install must leave a probe in place");

        assert_eq!(probe.probe("ses_never_started"), Liveness::Gone, "a child the engine does not hold is gone, not unknown");

        let sid = session(&eng);
        assert_eq!(probe.probe(&sid), Liveness::Live, "a held child's row keeps its own state");

        eng.close_session(&sid).unwrap();
        assert_eq!(probe.probe(&sid), Liveness::Gone, "a closed child stops being live without any row being written");

        subagent_runs::clear_liveness();
    }

    /// A permission wait is derived on every read and never stored: the probe answers it while the
    /// child is parked, and the state drops by itself once the permission is granted.
    #[test]
    fn a_child_parked_on_a_permission_reads_waiting_and_then_live_again() {
        let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        subagent_runs::clear_liveness();
        let eng = engine(vec![
            vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "write".into(), input: json!({"path": "x"}) })],
            vec![ModelEvent::Text("ok".into())],
        ]);
        install(eng.clone());
        let probe = subagent_runs::liveness().expect("install must leave a probe in place");
        let sid = session(&eng);
        // The host is told and does not answer: the child stays parked on the permission.
        let asked: Arc<Mutex<Option<serde_json::Value>>> = Arc::new(Mutex::new(None));
        let cell = asked.clone();
        eng.set_request_handler(Arc::new(move |id, _m, _p| {
            *cell.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
        }));
        eng.send(&sid, "go").unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while eng.live_status(&sid) != Some(Status::WaitingPermission) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(probe.probe(&sid), Liveness::WaitingPermission, "a parked child reads waiting, and the store wrote nothing");

        let rid = asked.lock().unwrap_or_else(|e| e.into_inner()).clone().expect("the engine asked the host");
        eng.respond(&rid, json!({"decision": "allow"}));
        assert!(eng.wait_idle(&sid, Duration::from_secs(10)));
        assert_eq!(probe.probe(&sid), Liveness::Live, "granting the permission drops the derived state by itself");

        eng.close_session(&sid).unwrap();
        assert_eq!(probe.probe(&sid), Liveness::Gone);
        subagent_runs::clear_liveness();
    }
}
