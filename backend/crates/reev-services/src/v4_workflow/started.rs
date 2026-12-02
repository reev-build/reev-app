//! Port of workflow-runs-started.ts: run-started (resume's heavy-arm semantics).
use super::concurrency::reduce_run_started_concurrency;
use super::eviction::workflow_run_tables_for_new_life;
use super::holes::without_waiting_holes;
use super::limits::*;
use serde_json::{json, Map, Value};

fn read_subagent_model(v: &Value) -> Option<String> {
    let t = v.as_str()?.trim();
    if !t.is_empty() && t.chars().count() <= WORKFLOW_RUNS_LIMITS.max_subagent_model_length { Some(t.to_string()) } else { None }
}

pub fn reduce_run_started(run: Value, payload: &Map<String, Value>) -> Value {
    let mut rebased = run;
    for k in ["error", "resultPreview", "pendingQuestions", "resumable", "stopReason", "unlistedByPhase"] {
        remove(&mut rebased, k);
    }
    let resumed_from = payload.get("resumedFrom").and_then(|v| non_empty_str(v)).map(str::to_string)
        .or_else(|| get_str(&rebased, "resumedFrom").map(str::to_string));
    let subagent_model = payload.get("subagentModel").and_then(read_subagent_model)
        .or_else(|| get_str(&rebased, "subagentModel").map(str::to_string));
    let mut next = without_waiting_holes(rebased);
    if let Some(r) = resumed_from { set(&mut next, "resumedFrom", json!(r)); } else { remove(&mut next, "resumedFrom"); }
    // NOTE: TS keeps a previously-known resumedFrom (spread `rebased`); the remove above only
    // fires when neither payload nor prior state has it, which the spread already guarantees.
    if let Some(m) = subagent_model { set(&mut next, "subagentModel", json!(m)); } else { remove(&mut next, "subagentModel"); }
    set(&mut next, "status", json!("running"));
    set(&mut next, "usage", json!({"spentTokens": 0, "nodesUsed": 0}));
    let (actors, nodes) = workflow_run_tables_for_new_life(&next);
    set(&mut next, "actors", Value::Array(actors));
    set(&mut next, "nodes", Value::Array(nodes));
    reduce_run_started_concurrency(next, payload)
}
