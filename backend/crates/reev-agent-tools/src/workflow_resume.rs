//! ResumeWorkflowRun — continue a stopped workflow run from its journal.
//!
//! The capability has existed in the run host (`RunHost::resume`: the same script replays, journaled
//! sites settle from the journal, only unfinished work reruns) while the contract at
//! `contract/tools.json` promised this tool and nothing registered it. Declared and unregistered is
//! the worst of both: the contract tells the model what resuming means, and the registry never gives
//! it the tool. This file is the model's way in.

use crate::contract;
use crate::messaging::{budget_tokens, parse_input};
use crate::ports::ResumeWorkflowPort;
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

pub struct ResumeWorkflowRun {
    pub port: Arc<dyn ResumeWorkflowPort>,
}

impl Tool for ResumeWorkflowRun {
    fn name(&self) -> &str {
        "ResumeWorkflowRun"
    }
    fn description(&self) -> String {
        contract::get("ResumeWorkflowRun").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("ResumeWorkflowRun").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("ResumeWorkflowRun").unwrap())
    }

    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("ResumeWorkflowRun").unwrap();
        parse_input(c, &input)?;
        let run_id = input.get("run_id").and_then(Value::as_str).unwrap_or_default();
        // The host's refusal (already live, already settled, no journal, changed script hash) is the
        // useful half of a failure here: it is what tells the model to amend or to start fresh.
        let id = self.port.resume(run_id).map_err(ToolError::Failed)?;
        Ok(ToolOutput::ok(format!(
            "Run {id} resumed from its journal. It continues in the background: you will be notified when it settles. Do not wait for it or poll it with TaskOutput."
        ))
        .with_meta(json!({"ok": true, "runId": id, "status": "resumed"})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{AgentTools, ToolsConfig};
    use reev_agent_core::traits::{ToolContext, ToolRuntime};
    use reev_agent_core::types::{Cancel, ToolCall};
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeResume {
        seen: Mutex<Vec<String>>,
        fail: Option<String>,
    }

    impl ResumeWorkflowPort for FakeResume {
        fn resume(&self, run_id: &str) -> Result<String, String> {
            self.seen.lock().unwrap().push(run_id.to_string());
            match &self.fail {
                Some(e) => Err(e.clone()),
                None => Ok(run_id.to_string()),
            }
        }
    }

    fn ctx() -> ToolContext {
        ToolContext {
            turn_id: String::new(),
            session_id: "s1".into(),
            cwd: "/tmp".into(),
            mode: reev_agent_core::types::Mode::Build,
            todos: Default::default(),
            input: None,
            subagents: None,
            session_kind: Default::default(),
        }
    }

    fn call(input: Value) -> ToolCall {
        ToolCall { id: "c1".into(), name: "ResumeWorkflowRun".into(), input }
    }

    /// Registered under the name the contract declares, through the production builder, and a call
    /// reaches the port. A registered tool nobody can execute would be the same defect one layer up.
    #[test]
    fn the_builder_registers_it_under_its_contract_name_and_a_call_reaches_the_port() {
        let port = Arc::new(FakeResume::default());
        // Deferral off: the question here is whether the builder registered the tool under its
        // contract name, not which tools the deferred catalog chose to hide behind ToolSearch.
        let cfg = ToolsConfig { tool_search: crate::tool_search_host::ToolSearchConfig::off(), ..Default::default() };
        let rt = AgentTools::builtin(cfg).with_resume_workflow_run(port.clone());
        let names: Vec<String> = rt.specs(reev_agent_core::types::Mode::Build).into_iter().map(|s| s.name).collect();
        assert!(names.iter().any(|n| n == "ResumeWorkflowRun"), "{names:?}");
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let out = rt.execute(&call(json!({"run_id": "run-1"})), &ctx(), &cancel);
        assert!(!out.is_error, "{}", out.content);
        assert!(out.content.contains("run-1"), "{}", out.content);
        assert_eq!(port.seen.lock().unwrap().as_slice(), ["run-1".to_string()]);
    }

    /// The run host's own reason reaches the model unchanged; a generic "failed" would hide the one
    /// sentence that tells it what to do next.
    #[test]
    fn the_hosts_reason_reaches_the_model_verbatim() {
        let port = Arc::new(FakeResume {
            seen: Mutex::new(vec![]),
            fail: Some("Run run-9 already settled.".into()),
        });
        let rt = AgentTools::builtin(ToolsConfig::default()).with_resume_workflow_run(port);
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let out = rt.execute(&call(json!({"run_id": "run-9"})), &ctx(), &cancel);
        assert!(out.is_error);
        assert!(out.content.contains("already settled"), "{}", out.content);
    }
}
