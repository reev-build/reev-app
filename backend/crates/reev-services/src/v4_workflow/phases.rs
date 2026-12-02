//! Port of workflow-runs-phases.ts: run-launched (declared phase table) + phase-entered.
use super::holes::read_phase_holes;
use super::limits::*;
use serde_json::{json, Map, Value};

fn read_phase_alongside(raw: Option<&Value>, count: usize) -> Option<Vec<Value>> {
    let raw = raw?.as_array()?;
    let mut out: Vec<Value> = Vec::with_capacity(count);
    let mut any = false;
    for index in 0..count {
        let mut indexes: Vec<i64> = vec![];
        if let Some(entry) = raw.get(index).and_then(Value::as_array) {
            for value in entry {
                let Some(v) = as_int(value) else { continue };
                if v < 0 || v as usize >= count || v as usize == index { continue; }
                if indexes.contains(&v) { continue; }
                indexes.push(v);
                if indexes.len() >= WORKFLOW_RUNS_LIMITS.max_phases { break; }
            }
        }
        if !indexes.is_empty() { any = true; }
        out.push(json!(indexes));
    }
    if any { Some(out) } else { None }
}

pub fn reduce_run_launched(run: Value, payload: &Map<String, Value>) -> Value {
    let Some(names) = payload.get("phaseNames").and_then(Value::as_array) else { return run };
    let mut phase_names: Vec<String> = vec![];
    for raw in names {
        let Some(raw) = raw.as_str() else { continue };
        let name = slice_chars(raw, WORKFLOW_RUNS_LIMITS.max_phase_name_length);
        if name.is_empty() { continue; }
        phase_names.push(name);
        if phase_names.len() >= WORKFLOW_RUNS_LIMITS.max_phases { break; }
    }
    if phase_names.is_empty() { return run; }
    let count = phase_names.len();
    let alongside = read_phase_alongside(payload.get("phaseAlongside"), count);
    let holes = read_phase_holes(payload.get("holes"), count);
    let mut out = run;
    set(&mut out, "phaseNames", json!(phase_names));
    match alongside { Some(a) => set(&mut out, "phaseAlongside", Value::Array(a)), None => remove(&mut out, "phaseAlongside") }
    match holes { Some(h) => set(&mut out, "phaseHoles", json!(h)), None => remove(&mut out, "phaseHoles") }
    out
}

pub fn reduce_phase_entered(run: Value, payload: &Map<String, Value>) -> Value {
    let Some(raw) = payload.get("name").and_then(Value::as_str) else { return run };
    let name = slice_chars(raw, WORKFLOW_RUNS_LIMITS.max_phase_name_length);
    if name.is_empty() { return run; }
    let ordinal = payload.get("ordinal").and_then(as_pos_int).unwrap_or(1);
    let existing = arr(&run, "phases").cloned().unwrap_or_default();
    let mut truncated = get(&run, "truncated") == Some(&Value::Bool(true));
    let phases: Vec<Value>;
    if let Some(i) = existing.iter().position(|p| get_str(p, "name") == Some(name.as_str())) {
        let current_rounds = get(&existing[i], "rounds").and_then(as_int).unwrap_or(0);
        if current_rounds >= ordinal {
            phases = existing;
        } else {
            let mut next = existing;
            set(&mut next[i], "rounds", json!(ordinal));
            phases = next;
        }
    } else if existing.len() >= WORKFLOW_RUNS_LIMITS.max_phases {
        phases = existing;
        truncated = true;
    } else {
        let mut next = existing;
        next.push(json!({"name": name, "rounds": ordinal}));
        phases = next;
    }
    let mut out = run;
    set(&mut out, "phases", Value::Array(phases));
    set(&mut out, "currentPhase", json!(name));
    if truncated { set(&mut out, "truncated", Value::Bool(true)); }
    out
}
