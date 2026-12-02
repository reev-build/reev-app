//! Port of workflow-runs-caps.ts: rejected-instance counters, entry budget, step counts.
use super::limits::*;
use serde_json::Value;

pub struct UnlistedInstanceEvent<'a> {
    pub rejected: bool,
    pub advances_water_mark: bool,
    pub event_type: &'a str,
    pub cached: bool,
}

/// countUnlistedInstance: only events that advanced the water mark count.
pub fn count_unlisted_instance(usage: &Value, event: &UnlistedInstanceEvent) -> Value {
    if !event.rejected || !event.advances_water_mark { return usage.clone(); }
    let settled = event.event_type == "node-settled";
    let born = event.event_type == "node-queued" || (settled && event.cached);
    if !born && !settled { return usage.clone(); }
    let unlisted = get(usage, "nodesUnlisted").and_then(as_int).unwrap_or(0) + i64::from(born);
    let unlisted_settled = get(usage, "nodesUnlistedSettled").and_then(as_int).unwrap_or(0) + i64::from(settled);
    let mut out = usage.clone();
    if unlisted > 0 { set(&mut out, "nodesUnlisted", Value::from(unlisted)); } else { remove(&mut out, "nodesUnlisted"); }
    if unlisted_settled > 0 { set(&mut out, "nodesUnlistedSettled", Value::from(unlisted_settled)); } else { remove(&mut out, "nodesUnlistedSettled"); }
    out
}

/// discountUnlistedInstance: an unlisted instance returned to the node table.
pub fn discount_unlisted_instance(usage: &Value) -> Value {
    let current = get(usage, "nodesUnlisted").and_then(as_int).unwrap_or(0);
    if current == 0 { return usage.clone(); }
    let mut out = usage.clone();
    if current > 1 { set(&mut out, "nodesUnlisted", Value::from(current - 1)); } else { remove(&mut out, "nodesUnlisted"); }
    out
}

/// evictForEntryBudget: evict oldest TERMINAL runs until within budget; never the
/// event's own run, never a live run, never partial entries.
pub fn evict_for_entry_budget(mut runs: Vec<Value>, event_run_id: &str) -> Vec<Value> {
    let count = |rs: &[Value]| -> usize {
        rs.iter().map(|r| arr(r, "nodes").map_or(0, |n| n.len()) + arr(r, "actors").map_or(0, |a| a.len())).sum()
    };
    let mut total = count(&runs);
    if total <= WORKFLOW_RUNS_LIMITS.max_total_entries { return runs; }
    while total > WORKFLOW_RUNS_LIMITS.max_total_entries {
        let index = runs.iter().position(|run| {
            get_str(run, "runId") != Some(event_run_id)
                && !matches!(get_str(run, "status"), Some("pending") | Some("running"))
        });
        let Some(index) = index else { break };
        let removed = runs.remove(index);
        total -= arr(&removed, "nodes").map_or(0, |n| n.len()) + arr(&removed, "actors").map_or(0, |a| a.len());
    }
    runs
}

/// workflowRunStepCounts: in-table + unlisted.
pub fn workflow_run_step_counts(run: &Value) -> (i64, i64) {
    let nodes = arr(run, "nodes").cloned().unwrap_or_default();
    let settled_in_list = nodes.iter().filter(|n| get_str(n, "phase") == Some("settled")).count() as i64;
    let unlisted = get(run, "usage").and_then(|u| get(u, "nodesUnlisted")).and_then(as_int).unwrap_or(0);
    let unlisted_settled = get(run, "usage").and_then(|u| get(u, "nodesUnlistedSettled")).and_then(as_int).unwrap_or(0);
    (nodes.len() as i64 + unlisted, settled_in_list + unlisted_settled)
}
