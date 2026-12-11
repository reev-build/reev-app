//! `ListWorkflowRuns` and `GetWorkflowRun`: the two read tools over this project's dynamic-workflow
//! runs.
//!
//! Both were named by the tree before either existed: the AmendWorkflow schema told the model to get
//! a run id from them, and three messages told it to call GetWorkflowRun for a run's state, its
//! waiting holes and its pending questions (workflow_fill.rs:232, reev-workflow/src/ports.rs:181 and
//! :187). This is the implementation those sentences describe.
//!
//! Where the data comes from, and what that means for honesty: the host serves the app's own reduced
//! run state, which keeps at most `RUN_LIST_CAP` runs (the reducer in
//! `reev-services/src/v4_workflow/reducer.rs` drains the oldest past `WORKFLOW_RUNS_LIMITS.max_runs`).
//! So the list is "the most recent runs this app has tracked", never an archive, and the model-facing
//! description says so - a model that cannot see a run has to be able to say why.

use crate::contract;
use crate::messaging::budget_tokens;
use crate::{Tool, ToolCtx, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

pub const LIST_WORKFLOW_RUNS: &str = "ListWorkflowRuns";
pub const GET_WORKFLOW_RUN: &str = "GetWorkflowRun";

/// Runs the app's reduced state keeps (`WORKFLOW_RUNS_LIMITS.max_runs`,
/// reev-services/src/v4_workflow/limits.rs). The tool cannot see beyond it, the model-facing
/// description names it, and reev-android has a test that the two numbers agree.
pub const RUN_LIST_CAP: usize = 8;

pub const LIST_MIN_LIMIT: usize = 1;
pub const LIST_DEFAULT_LIMIT: usize = 20;
pub const LIST_MAX_LIMIT: usize = 50;

/// One run, as much of it as the read tools need. `holes` are the snapshot's hole entries;
/// `pending_questions` are the ids the run is currently waiting on an answer for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkflowRunDetail {
    pub run_id: String,
    pub name: Option<String>,
    pub status: Option<String>,
    pub stop_reason: Option<String>,
    pub script_path: Option<String>,
    pub parent_session_id: Option<String>,
    pub holes: Vec<Value>,
    pub pending_questions: Vec<Value>,
}

/// The host side of both tools.
pub trait WorkflowRunsPort: Send + Sync {
    /// The app's tracked runs, most recent first. Never more than [`RUN_LIST_CAP`].
    fn list(&self) -> Vec<Value>;
    /// One run, or `None` when this host has never tracked that id.
    fn detail(&self, run_id: &str) -> Option<WorkflowRunDetail>;
}

/// `limit` the way the reference prepares it: clamped into [1, 50] by the contract's own schema
/// (apps/zcode-cli/packages/contracts/src/tools/list-workflow-runs.ts:34 sets the 50, and the same
/// file at :59 records that the schema has already applied it). The reference does this in
/// `preprocess` and its comment says
/// why - a clamp written after the schema check is dead code, because the schema's own min/max
/// refuse the value first. This tool had exactly that shape: validated at the top, clamped below,
/// so `limit: 999` was an error the model had to recover from instead of fifty runs and a line
/// saying how many it left out. A value that is not a finite number is left alone: it is the
/// schema's business, and the reference passes it through untouched too.
fn clamp_limit(input: &Value) -> Value {
    let mut out = input.clone();
    if let Some(n) = out.get("limit").and_then(Value::as_f64) {
        if n.is_finite() {
            let n = n.trunc().max(LIST_MIN_LIMIT as f64).min(LIST_MAX_LIMIT as f64) as u64;
            out["limit"] = json!(n);
        }
    }
    out
}

fn parse(name: &str, input: &Value) -> Result<(), String> {
    let c = contract::get(name).expect("contract entry");
    contract::validate(&c.input_schema, input).map(|_| ()).map_err(|v| {
        let first = v.first().map(|x| x.to_string()).unwrap_or_else(|| "invalid input".into());
        format!("{first}")
    })
}

// ---------------------------------------------------------------------------
// ListWorkflowRuns
// ---------------------------------------------------------------------------

pub struct ListWorkflowRuns {
    pub port: Arc<dyn WorkflowRunsPort>,
}

impl Tool for ListWorkflowRuns {
    fn name(&self) -> &str {
        LIST_WORKFLOW_RUNS
    }
    /// The model-facing surface (simple.rs) carries the bounded text - "the 8 most recent", with the
    /// cap named. Returning the contract's reference description here instead would be a second
    /// source for the same claim, and the contract's is about a journal that keeps every run.
    fn description(&self) -> String {
        crate::simple::find(LIST_WORKFLOW_RUNS)
            .map(|st| st.description.to_string())
            .unwrap_or_else(|| contract::get(LIST_WORKFLOW_RUNS).unwrap().provider_description())
    }
    fn input_schema(&self) -> Value {
        contract::get(LIST_WORKFLOW_RUNS).unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get(LIST_WORKFLOW_RUNS).unwrap())
    }

    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        // Clamp first, then check: the other order makes the clamp unreachable (see clamp_limit).
        let input = clamp_limit(&input);
        parse(LIST_WORKFLOW_RUNS, &input).map_err(crate::ToolError::Failed)?;
        // Canonical input carries `statuses` (an array; the simple layer's single `status` is
        // adapted to it before the tool runs). Omitted = every run.
        let wanted: Option<Vec<String>> = input["statuses"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str()).map(|s| s.to_ascii_lowercase()).filter(|s| s != "all").collect())
            .filter(|v: &Vec<String>| !v.is_empty());
        // Inside [1, 50] already (clamp_limit) or absent, which is the default: this is a default
        // read, not a second clamp that could never fire.
        let limit = input["limit"].as_u64().map(|n| n as usize).unwrap_or(LIST_DEFAULT_LIMIT);

        let all = self.port.list();
        let matched: Vec<Value> = all
            .iter()
            .filter(|r| match &wanted {
                None => true,
                Some(want) => r["status"].as_str().map(|s| want.iter().any(|w| s.eq_ignore_ascii_case(w))).unwrap_or(false),
            })
            .cloned()
            .collect();
        let shown: Vec<Value> = matched.iter().take(limit).cloned().collect();

        // A run row that names nothing is still a run: the id is the one field the model needs.
        let mut lines: Vec<String> = shown
            .iter()
            .map(|r| {
                let id = r["runId"].as_str().unwrap_or("?");
                let st = r["status"].as_str().unwrap_or("unknown");
                match r["name"].as_str().filter(|n| !n.is_empty()) {
                    Some(n) => format!("{id}  {st}  {n}"),
                    None => format!("{id}  {st}"),
                }
            })
            .collect();
        if lines.is_empty() {
            lines.push(match &wanted {
                Some(w) => format!("no {} runs among the {} this app is tracking", w.join("/"), all.len()),
                None => "no workflow runs are being tracked by this app".to_string(),
            });
        }
        if matched.len() > shown.len() {
            lines.push(format!("… {} more match; raise `limit` to see them", matched.len() - shown.len()));
        }
        let output = json!({
            "runs": shown,
            "matched": matched.len(),
            "tracked": all.len(),
            "cap": RUN_LIST_CAP,
        });
        Ok(ToolOutput::ok(lines.join("\n")).with_meta(output))
    }
}

// ---------------------------------------------------------------------------
// GetWorkflowRun
// ---------------------------------------------------------------------------

/// What GetWorkflowRun actually answers, in this port's words. The reference contract's text for
/// this tool promises token usage, a log tail and the final result; this host serves the app's
/// reduced run state and the live run, which hold none of those, so that text would describe a tool
/// that does not exist here. What it does answer is named, and nothing more.
const GET_DESCRIPTION: &str = "Read one dynamic-workflow run this app is tracking: its status and stop reason, the holes it is waiting at (id, name, type, state), the questions it asked that nobody has answered yet, and the path of its script. The state comes from the run itself, so a run that is waiting at a hole says so. An id this app no longer tracks answers run_not_found: ListWorkflowRuns shows the runs it does keep. Do not poll this tool while waiting for a run - a completion notification arrives on its own.";

pub struct GetWorkflowRun {
    pub port: Arc<dyn WorkflowRunsPort>,
}

impl Tool for GetWorkflowRun {
    fn name(&self) -> &str {
        GET_WORKFLOW_RUN
    }
    fn description(&self) -> String {
        GET_DESCRIPTION.to_string()
    }
    fn input_schema(&self) -> Value {
        contract::get(GET_WORKFLOW_RUN).unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get(GET_WORKFLOW_RUN).unwrap())
    }

    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        parse(GET_WORKFLOW_RUN, &input).map_err(crate::ToolError::Failed)?;
        let run_id = input["run_id"].as_str().unwrap_or_default().trim().to_string();
        let Some(d) = self.port.detail(&run_id) else {
            return Err(crate::ToolError::Failed(format!(
                "run_not_found: no workflow run with ID {run_id} is being tracked by this app. Use ListWorkflowRuns to see the runs it has."
            )));
        };

        let mut lines = vec![format!("run {}", d.run_id)];
        if let Some(n) = d.name.as_deref().filter(|n| !n.is_empty()) {
            lines.push(format!("name: {n}"));
        }
        lines.push(format!("status: {}", d.status.as_deref().unwrap_or("unknown")));
        if let Some(r) = d.stop_reason.as_deref() {
            lines.push(format!("stopped: {r}"));
        }
        if let Some(p) = d.script_path.as_deref() {
            lines.push(format!("script: {p}"));
        }
        if let Some(s) = d.parent_session_id.as_deref() {
            lines.push(format!("session: {s}"));
        }
        let waiting: Vec<String> = d
            .holes
            .iter()
            .filter(|h| h["state"].as_str().map(|s| s == "waiting").unwrap_or(true))
            .map(|h| {
                let id = h["site_id"].as_str().or(h["id"].as_str()).unwrap_or("?");
                match h["name"].as_str() {
                    Some(n) => format!("{id} ({n})"),
                    None => id.to_string(),
                }
            })
            .collect();
        lines.push(if waiting.is_empty() {
            "waiting at holes: none".to_string()
        } else {
            format!("waiting at holes: {}", waiting.join(", "))
        });
        let qs: Vec<String> = d.pending_questions.iter().map(|q| q["id"].as_str().unwrap_or("?").to_string()).collect();
        lines.push(if qs.is_empty() {
            "pending questions: none".to_string()
        } else {
            format!("pending questions: {}", qs.join(", "))
        });

        // `label` and `labelSource`, not `name`: the reference's run summary names the display
        // string that way and says where it came from (list-workflow-runs.ts:67-69), and the
        // Flutter client already reads both (packages/reev_tool_cards/lib/src/workflow_runs.dart:42-43).
        // `name` was the only field here the client and the reference both lacked.
        let (label, label_source) = match d.name.as_deref().filter(|n| !n.is_empty()) {
            Some(n) => (n.to_string(), "name"),
            None => (d.run_id.clone(), "script"),
        };
        let output = json!({
            "runId": d.run_id,
            "label": label,
            "labelSource": label_source,
            "status": d.status,
            "stopReason": d.stop_reason,
            "scriptPath": d.script_path,
            "parentSessionId": d.parent_session_id,
            "holes": d.holes,
            "pendingQuestions": d.pending_questions,
        });
        Ok(ToolOutput::ok(lines.join("\n")).with_meta(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tool;

    struct Fake {
        rows: Vec<Value>,
        detail: Option<WorkflowRunDetail>,
    }

    impl WorkflowRunsPort for Fake {
        fn list(&self) -> Vec<Value> {
            self.rows.clone()
        }
        fn detail(&self, run_id: &str) -> Option<WorkflowRunDetail> {
            self.detail.clone().filter(|d| d.run_id == run_id)
        }
    }

    fn ctx() -> ToolCtx {
        ToolCtx::new("/tmp", crate::perm::Permissions::new(crate::perm::Mode::Yolo, vec![]), Arc::new(crate::perm::DenyAsker))
    }

    fn row(id: &str, status: &str, name: Option<&str>) -> Value {
        match name {
            Some(n) => json!({"runId": id, "status": status, "name": n}),
            None => json!({"runId": id, "status": status}),
        }
    }

    #[test]
    fn list_shows_newest_first_and_filters_by_status() {
        let port = Arc::new(Fake {
            rows: vec![row("r3", "running", None), row("r2", "completed", Some("nightly")), row("r1", "errored", None)],
            detail: None,
        });
        let t = ListWorkflowRuns { port };
        let out = t.call(&ctx(), json!({})).unwrap();
        assert!(!out.is_error);
        assert_eq!(out.text.lines().count(), 3, "{}", out.text);
        assert!(out.text.lines().next().unwrap().starts_with("r3"), "{}", out.text);

        let out = t.call(&ctx(), json!({"statuses": ["completed"]})).unwrap();
        assert!(out.text.contains("r2"), "{}", out.text);
        assert!(!out.text.contains("r1"), "{}", out.text);

        let out = t.call(&ctx(), json!({"statuses": ["completed", "errored"]})).unwrap();
        assert_eq!(out.text.lines().count(), 2, "two statuses match two runs: {}", out.text);
    }

    #[test]
    fn list_says_so_when_it_has_nothing_and_names_the_cap() {
        let t = ListWorkflowRuns { port: Arc::new(Fake { rows: vec![], detail: None }) };
        let out = t.call(&ctx(), json!({})).unwrap();
        assert!(out.text.contains("no workflow runs"), "{}", out.text);
        assert_eq!(out.meta["cap"], json!(RUN_LIST_CAP));
    }

    #[test]
    fn list_truncates_at_limit_and_says_how_many_are_left() {
        let rows: Vec<Value> = (0..12).map(|i| row(&format!("r{i}"), "running", None)).collect();
        let t = ListWorkflowRuns { port: Arc::new(Fake { rows, detail: None }) };
        let out = t.call(&ctx(), json!({"limit": 5})).unwrap();
        assert_eq!(out.meta["matched"], json!(12));
        assert_eq!(out.meta["runs"].as_array().unwrap().len(), 5);
        assert!(out.text.contains("7 more match"), "{}", out.text);
    }

    #[test]
    fn get_reports_state_holes_and_pending_questions() {
        let port = Arc::new(Fake {
            rows: vec![],
            detail: Some(WorkflowRunDetail {
                run_id: "r1".into(),
                name: Some("nightly".into()),
                status: Some("stopped".into()),
                stop_reason: Some("user".into()),
                script_path: Some("/w/nightly.ts".into()),
                parent_session_id: None,
                holes: vec![
                    json!({"site_id": "hole#a", "name": "verdict", "state": "waiting"}),
                    json!({"site_id": "hole#b", "name": "old", "state": "filled"}),
                ],
                pending_questions: vec![json!({"id": "q1"})],
            }),
        });
        let t = GetWorkflowRun { port };
        let out = t.call(&ctx(), json!({"run_id": "r1"})).unwrap();
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("status: stopped"), "{}", out.text);
        assert!(out.text.contains("stopped: user"), "{}", out.text);
        assert!(out.text.contains("hole#a"), "{}", out.text);
        assert!(!out.text.contains("hole#b"), "a filled hole is not where the run waits: {}", out.text);
        assert!(out.text.contains("pending questions: q1"), "{}", out.text);
        assert_eq!(out.meta["pendingQuestions"][0]["id"], json!("q1"));
    }

    /// The message workflow_fill.rs:199 already promises: an unknown id names itself and points at
    /// the list tool.
    #[test]
    fn get_on_an_unknown_run_names_the_id_and_points_at_the_list() {
        let t = GetWorkflowRun { port: Arc::new(Fake { rows: vec![], detail: None }) };
        let err = t.call(&ctx(), json!({"run_id": "nope"})).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("run_not_found"), "{msg}");
        assert!(msg.contains("nope"), "{msg}");
        assert!(msg.contains("ListWorkflowRuns"), "{msg}");
    }

    /// The description must not claim more than the source holds: the app keeps `RUN_LIST_CAP`
    /// runs, and the model-facing text says that number.
    #[test]
    fn the_list_description_names_the_cap() {
        let t = ListWorkflowRuns { port: Arc::new(Fake { rows: vec![], detail: None }) };
        let d = crate::simple::find(LIST_WORKFLOW_RUNS).map(|s| s.description).unwrap_or_default();
        assert!(
            d.contains(&RUN_LIST_CAP.to_string()),
            "the model-facing description has to name the {RUN_LIST_CAP}-run cap, else it promises an archive: {d}"
        );
        let _ = t;
    }

    /// The reference clamps `limit` in `preprocess`, by the input schema, and pins that in its
    /// tests (apps/zcode-cli/packages/contracts/src/tools/list-workflow-runs.ts:34, and the same
    /// file at :59). This tool used to
    /// validate first and clamp second, which
    /// made the clamp unreachable and turned an out-of-range ask into an error the model had to
    /// recover from. The clamp is only honest if it can be reached, so this is the test that says
    /// it is.
    #[test]
    fn an_out_of_range_limit_is_clamped_and_said_not_refused() {
        let rows: Vec<Value> = (0..120).map(|i| row(&format!("r{i}"), "running", None)).collect();
        let t = ListWorkflowRuns { port: Arc::new(Fake { rows, detail: None }) };
        // over the ceiling: fifty shown, and the line says how many were left out
        let out = t.call(&ctx(), json!({"limit": 999})).unwrap();
        assert_eq!(out.meta["runs"].as_array().unwrap().len(), 50);
        assert_eq!(out.meta["matched"], json!(120));
        assert!(out.text.contains("70 more match"), "{}", out.text);
        // under the floor: one run, not an error
        let out = t.call(&ctx(), json!({"limit": 0})).unwrap();
        assert_eq!(out.meta["runs"].as_array().unwrap().len(), 1);
        // a fraction truncates, as the reference's Math.trunc does
        let out = t.call(&ctx(), json!({"limit": 2.9})).unwrap();
        assert_eq!(out.meta["runs"].as_array().unwrap().len(), 2);
        // a non-number is still the schema's business: the clamp passes it through untouched
        let e = t.call(&ctx(), json!({"limit": "many"})).unwrap_err().to_string();
        assert!(e.contains("limit"), "{e}");
    }
}
