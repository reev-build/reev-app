//! `FillHost`: adapts a `reev_workflow::run_host::RunHost` to this crate's [`FillHolePort`] (the fill half of
//! `DynamicWorkflowRunPort` that `FillWorkflowHole` calls). Pure translation: snapshot fields, the request keys the
//! tool sends (`runId`, `holeId`, `body`, `parentSessionId`, `toolCallId`, `trace`), and the structured result
//! (`ok` / refusal reason + diagnostics). No policy lives here; the checks are the host's.
use crate::workflow_fill::{FillDiagnostic, FillHolePort, FillHoleResult, FillRunSnapshot, RunHole};
use reev_workflow::run_host::{FillHoleOutcome, FillHoleRequest, RunHost, RunSnapshot};
use serde_json::Value;
use std::sync::Arc;

pub struct FillHost {
    host: Arc<dyn RunHost>,
}

impl FillHost {
    pub fn new(host: Arc<dyn RunHost>) -> Self {
        Self { host }
    }
}

fn snapshot(s: RunSnapshot) -> FillRunSnapshot {
    FillRunSnapshot {
        name: s.name,
        description: s.description,
        run_status: s.run_status,
        stop_reason: s.stop_reason,
        holes: s.holes.map(|hs| {
            hs.into_iter()
                .map(|h| RunHole { site_id: h.site_id, name: h.name, type_text: h.type_text, line: h.line, before: h.before, after: h.after, state: h.state.as_str().to_string() })
                .collect()
        }),
        parent_session_id: s.parent_session_id,
        script_path: s.script_path,
        model_bindings: s.model_bindings,
    }
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(String::from)
}

impl FillHolePort for FillHost {
    fn get_task(&self, run_id: &str) -> Option<FillRunSnapshot> {
        self.host.get_task(run_id).map(snapshot)
    }
    fn get_script(&self, run_id: &str) -> Option<String> {
        self.host.get_script(run_id)
    }
    fn fill_hole(&self, request: Value) -> FillHoleResult {
        let req = FillHoleRequest {
            run_id: s(&request, "runId").unwrap_or_default(),
            hole_id: s(&request, "holeId").unwrap_or_default(),
            body: s(&request, "body").unwrap_or_default(),
            parent_session_id: s(&request, "parentSessionId").filter(|x| !x.is_empty()),
            tool_call_id: s(&request, "toolCallId").filter(|x| !x.is_empty()),
            trace: request.get("trace").cloned().unwrap_or(Value::Null),
        };
        match self.host.fill_hole(req) {
            FillHoleOutcome::Ok { phases_added, script_path, script_text } => FillHoleResult::Ok { script_text, phases_added, script_path },
            FillHoleOutcome::Refused { reason, message, diagnostics } => FillHoleResult::Refused {
                reason: reason.as_str().to_string(),
                message,
                diagnostics: diagnostics.into_iter().map(|d| FillDiagnostic { code: d.code, line: d.line, column: d.column, message: d.message, in_fill: d.in_fill }).collect(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_workflow::run_host::{FillHoleDiagnostic, HoleState, RefusalReason, RunHoleEntry};
    use serde_json::json;
    use std::sync::Mutex;

    struct Host {
        reqs: Mutex<Vec<FillHoleRequest>>,
        out: Mutex<FillHoleOutcome>,
    }
    impl RunHost for Host {
        fn get_task(&self, run_id: &str) -> Option<RunSnapshot> {
            (run_id == "r").then(|| RunSnapshot {
                name: Some("My Run".into()),
                run_status: Some("running".into()),
                parent_session_id: Some("s1".into()),
                script_path: Some("/w/d.ts".into()),
                holes: Some(vec![RunHoleEntry { site_id: "hole#a".into(), ordinal: 2, name: "pick".into(), type_text: "Verdict".into(), state: HoleState::Waiting, since: Some(5), filled_at: None, filled_by: None, line: Some(7), before: Some("A".into()), after: None }]),
                ..Default::default()
            })
        }
        fn get_script(&self, _: &str) -> Option<String> {
            Some("script".into())
        }
        fn fill_hole(&self, r: FillHoleRequest) -> FillHoleOutcome {
            self.reqs.lock().unwrap().push(r);
            self.out.lock().unwrap().clone()
        }
    }
    fn mk(out: FillHoleOutcome) -> (FillHost, Arc<Host>) {
        let h = Arc::new(Host { reqs: Mutex::new(vec![]), out: Mutex::new(out) });
        (FillHost::new(h.clone()), h)
    }

    #[test]
    fn snapshot_fields_translate() {
        let (f, _) = mk(FillHoleOutcome::Ok { phases_added: vec![], script_path: None, script_text: String::new() });
        let s = f.get_task("r").unwrap();
        let h = &s.holes.as_ref().unwrap()[0];
        assert_eq!((h.site_id.as_str(), h.type_text.as_str(), h.line, h.before.as_deref(), h.after.as_deref(), h.state.as_str()), ("hole#a", "Verdict", Some(7), Some("A"), None, "waiting"));
        assert_eq!((s.parent_session_id.as_deref(), s.script_path.as_deref(), s.run_status.as_deref()), (Some("s1"), Some("/w/d.ts"), Some("running")));
        assert!(f.get_task("zzz").is_none());
        assert_eq!(f.get_script("r").as_deref(), Some("script"));
    }

    #[test]
    fn request_keys_reach_the_host_and_ok_comes_back() {
        let (f, h) = mk(FillHoleOutcome::Ok { phases_added: vec!["A".into()], script_path: Some("/w/d.ts".into()), script_text: "eff".into() });
        let r = f.fill_hole(json!({"runId": "r", "holeId": "hole#a", "body": "return 1;", "parentSessionId": "s1", "toolCallId": "", "trace": {"t": 1}}));
        assert_eq!(r, FillHoleResult::Ok { script_text: "eff".into(), phases_added: vec!["A".into()], script_path: Some("/w/d.ts".into()) });
        let q = h.reqs.lock().unwrap()[0].clone();
        assert_eq!((q.run_id.as_str(), q.hole_id.as_str(), q.body.as_str(), q.parent_session_id.as_deref(), q.tool_call_id.as_deref()), ("r", "hole#a", "return 1;", Some("s1"), None));
        assert_eq!(q.trace, json!({"t": 1}));
    }

    #[test]
    fn refusals_keep_reason_keys_and_required_diagnostic_codes() {
        let (f, _) = mk(FillHoleOutcome::Refused {
            reason: RefusalReason::CompileFailed,
            message: "m".into(),
            diagnostics: vec![FillHoleDiagnostic { line: 2, column: 3, message: "x".into(), code: 9012, in_fill: true }],
        });
        match f.fill_hole(json!({"runId": "r", "holeId": "hole#a", "body": "b"})) {
            FillHoleResult::Refused { reason, diagnostics, .. } => {
                assert_eq!(reason, "compile_failed");
                assert_eq!(diagnostics, vec![FillDiagnostic { code: 9012, line: 2, column: 3, message: "x".into(), in_fill: true }]);
            }
            o => panic!("{o:?}"),
        }
        for (r, k) in [(RefusalReason::RunNotFound, "run_not_found"), (RefusalReason::HoleNotWaiting, "hole_not_waiting"), (RefusalReason::FillIdsUnstable, "fill_ids_unstable")] {
            let (f, _) = mk(FillHoleOutcome::Refused { reason: r, message: "m".into(), diagnostics: vec![] });
            assert!(matches!(f.fill_hole(json!({})), FillHoleResult::Refused { reason, .. } if reason == k));
        }
    }
}
