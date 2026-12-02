//! Port of workflow-runs-node-progress.ts: instructionsHead + turn/toolCalls/lastTool.
use super::entries::InstanceRef;
use super::limits::*;
use serde_json::{json, Map, Value};

fn bounded_text(v: &Value, limit: usize) -> Option<String> {
    let s = v.as_str()?;
    let t = slice_chars(s, limit);
    if t.is_empty() { None } else { Some(t) }
}

/// carryNodeProgress: the four keys' values on lifecycle events. Counts carry
/// forward, cleared on both birth events; instructionsHead arrives on node-queued.
/// Returns (set of keys to write as (key, Option<Value>); None = key absent).
pub fn carry_node_progress(event_type: &str, payload: &Map<String, Value>, previous_node: Option<&Value>) -> Vec<(String, Value)> {
    let requeued = event_type == "node-queued";
    let born = requeued || (event_type == "node-settled" && payload.get("cached") == Some(&Value::Bool(true)));
    let carried = if born { None } else { previous_node };
    let head = payload.get("instructionsHead").and_then(|v| bounded_text(v, WORKFLOW_RUNS_LIMITS.max_instructions_head_length));
    let instructions_head = if requeued { head } else { head.or_else(|| previous_node.and_then(|p| get_str(p, "instructionsHead")).map(str::to_string)) };
    let mut out: Vec<(String, Value)> = vec![];
    if let Some(h) = instructions_head { out.push(("instructionsHead".into(), json!(h))); }
    for k in ["turn", "toolCalls", "lastTool"] {
        if let Some(v) = carried.and_then(|c| get(c, k)).cloned() { out.push((k.into(), v)); }
    }
    out
}

fn read_last_tool(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let name = bounded_text(o.get("name")?, WORKFLOW_RUNS_LIMITS.max_last_tool_name_length)?;
    let mut out = Map::new();
    out.insert("name".into(), json!(name));
    if let Some(t) = o.get("target").and_then(|t| bounded_text(t, WORKFLOW_RUNS_LIMITS.max_last_tool_target_length)) {
        out.insert("target".into(), json!(t));
    }
    Some(Value::Object(out))
}

/// reduceNodeProgress: progress readings onto the already-listed node; unknown
/// instances ignored; unreadable fields keep known values; last write wins.
pub fn reduce_node_progress(run: Value, r: &InstanceRef, payload: &Map<String, Value>) -> Value {
    let nodes = arr(&run, "nodes").cloned().unwrap_or_default();
    let Some(index) = nodes.iter().position(|n| {
        get_str(n, "siteId") == Some(r.site_id.as_str()) && get(n, "ordinal").and_then(as_num) == Some(r.ordinal as f64)
    }) else { return run };
    let node = &nodes[index];
    let turn = payload.get("turn").and_then(as_pos_int).or_else(|| get(node, "turn").and_then(as_int));
    let tool_calls = payload.get("toolCalls").and_then(as_nonneg_int).or_else(|| get(node, "toolCalls").and_then(as_int));
    let last_tool = payload.get("lastTool").and_then(read_last_tool).or_else(|| get(node, "lastTool").cloned());
    let mut new_node = node.clone();
    if let Some(t) = turn { set(&mut new_node, "turn", json!(t)); }
    if let Some(c) = tool_calls { set(&mut new_node, "toolCalls", json!(c)); }
    if let Some(l) = last_tool { set(&mut new_node, "lastTool", l); }
    let mut nodes = nodes;
    nodes[index] = new_node;
    let mut out = run;
    set(&mut out, "nodes", Value::Array(nodes));
    out
}
