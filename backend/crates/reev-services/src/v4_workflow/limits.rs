//! Port of workflow-runs.ts WORKFLOW_RUNS_LIMITS (+ the reducer-injected entry limits
//! from workflow-runs-eviction.ts).
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug)]
pub struct WorkflowRunEntryLimits {
    pub max_actors: usize,
    pub max_nodes: usize,
    pub max_phases: usize,
}

pub struct Limits {
    pub max_runs: usize,
    pub max_actors: usize,
    pub max_nodes: usize,
    pub max_total_entries: usize,
    pub max_reports: usize,
    pub max_report_preview_length: usize,
    pub max_error_length: usize,
    pub max_pending_questions: usize,
    pub max_question_length: usize,
    pub max_concurrency_key_length: usize,
    pub max_subagent_model_length: usize,
    pub max_session_id_length: usize,
    pub max_concurrency_ceiling: i64,
    pub max_actor_name_length: usize,
    pub max_artifacts: usize,
    pub max_phases: usize,
    pub max_phase_name_length: usize,
    pub max_holes: usize,
    pub max_hole_type_length: usize,
    pub max_hole_prompt_length: usize,
    pub max_instructions_head_length: usize,
    pub max_last_tool_name_length: usize,
    pub max_last_tool_target_length: usize,
}

pub const WORKFLOW_RUNS_LIMITS: Limits = Limits {
    max_runs: 8,
    max_actors: 1024,
    max_nodes: 1024,
    max_total_entries: 6144,
    max_reports: 64,
    max_report_preview_length: 2048,
    max_error_length: 2048,
    max_pending_questions: 32,
    max_question_length: 2048,
    max_concurrency_key_length: 256,
    max_subagent_model_length: 256,
    max_session_id_length: 256,
    max_concurrency_ceiling: 1024,
    max_actor_name_length: 128,
    max_artifacts: 32,
    max_phases: 32,
    max_phase_name_length: 128,
    max_holes: 32,
    max_hole_type_length: 128,
    max_hole_prompt_length: 500,
    max_instructions_head_length: 240,
    max_last_tool_name_length: 64,
    max_last_tool_target_length: 120,
};

pub const ENTRY_LIMITS: WorkflowRunEntryLimits = WorkflowRunEntryLimits {
    max_actors: WORKFLOW_RUNS_LIMITS.max_actors,
    max_nodes: WORKFLOW_RUNS_LIMITS.max_nodes,
    max_phases: WORKFLOW_RUNS_LIMITS.max_phases,
};

// ── shared Value helpers (JS semantic mirrors) ─────────────────────────────

/// JS `typeof value === "string" && value.length > 0`.
pub fn non_empty_str(v: &Value) -> Option<&str> {
    match v { Value::String(s) if !s.is_empty() => Some(s), _ => None }
}

/// JS `typeof value === "number"` (any finite JSON number).
pub fn as_num(v: &Value) -> Option<f64> {
    v.as_f64()
}

/// JS integer check on a number.
pub fn as_int(v: &Value) -> Option<i64> {
    let n = v.as_f64()?;
    if n.fract() == 0.0 && n.abs() <= 9.0e15 { Some(n as i64) } else { None }
}

pub fn as_pos_int(v: &Value) -> Option<i64> {
    match as_int(v) { Some(n) if n > 0 => Some(n), _ => None }
}

pub fn as_nonneg_int(v: &Value) -> Option<i64> {
    match as_int(v) { Some(n) if n >= 0 => Some(n), _ => None }
}

/// JS `isPlainRecord`.
pub fn as_obj(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object()
}

pub fn get<'a>(o: &'a Value, k: &str) -> Option<&'a Value> {
    o.as_object().and_then(|m| m.get(k))
}

pub fn get_str<'a>(o: &'a Value, k: &str) -> Option<&'a str> {
    get(o, k).and_then(Value::as_str)
}

/// Set or remove a key: Value::Null is never used as "absent"; absence = remove.
pub fn set(o: &mut Value, k: &str, v: Value) {
    o.as_object_mut().expect("run object").insert(k.to_string(), v);
}

pub fn remove(o: &mut Value, k: &str) {
    o.as_object_mut().expect("run object").shift_remove(k);
}

pub fn arr<'a>(o: &'a Value, k: &str) -> Option<&'a Vec<Value>> {
    get(o, k).and_then(Value::as_array)
}

/// JS slice by char count: TS String.length is UTF-16 units, but the bounded
/// fields are display labels; we bound by chars which never exceeds the TS bound.
pub fn slice_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
