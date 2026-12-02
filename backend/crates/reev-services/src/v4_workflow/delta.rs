//! Partial port of workflow-runs-delta.ts: canonical key order + structural equality.
//! The key-level diff/apply for subscription frames is NOT ported (no consumer in the
//! hub; deviation flagged in the report).
use serde_json::{Map, Value};

/// workflowRunSchema declaration order.
pub const WORKFLOW_RUN_KEYS: [&str; 27] = [
    "runId", "toolCallId", "status", "stopReason", "resumedFrom", "supersededBy",
    "usage", "error", "resumable", "resultPreview", "actors", "nodes", "reports",
    "pendingQuestions", "concurrency", "concurrencyCeiling", "subagentModel",
    "artifacts", "phases", "currentPhase", "phaseNames", "phaseAlongside",
    "phaseHoles", "holes", "unlistedByPhase", "truncated",
    "lastEventSequence", // schema declaration order: last
];

/// canonicalWorkflowRun: rebuild with schema key order; unknown keys appended in
/// their original order (we do not drop other people's data).
pub fn canonical_workflow_run(run: &Value) -> Value {
    let Some(source) = run.as_object() else { return run.clone() };
    let mut canonical = Map::new();
    for key in WORKFLOW_RUN_KEYS {
        if let Some(v) = source.get(key) { canonical.insert(key.to_string(), v.clone()); }
    }
    for (key, v) in source {
        if WORKFLOW_RUN_KEYS.contains(&key.as_str()) { continue; }
        canonical.insert(key.clone(), v.clone());
    }
    Value::Object(canonical)
}

/// workflowRunUnchanged: structural equality. serde_json::Value == is already
/// key-order-insensitive for objects and exact for arrays/scalars — the same
/// semantics as TS jsonValueEqual (no `undefined` exists on the Rust side).
pub fn workflow_run_unchanged(previous: &Value, next: &Value) -> bool {
    previous == next
}
