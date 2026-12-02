//! Port of workflow-runs-holes.ts: hole-reached / hole-filled + phase hole indexes.
use super::entries::{bounded_phase_name, non_empty_string};
use super::limits::*;
use serde_json::{json, Map, Value};

fn read_epoch(v: &Value) -> Option<i64> {
    let n = v.as_f64()?;
    if n.is_finite() && n >= 0.0 { Some(n.floor() as i64) } else { None }
}

pub fn read_phase_holes(raw: Option<&Value>, count: usize) -> Option<Vec<i64>> {
    let raw = raw?.as_array()?;
    let mut out: Vec<i64> = vec![];
    for value in raw {
        let Some(v) = as_int(value) else { continue };
        if v < 0 || v as usize >= count || out.contains(&v) { continue; }
        out.push(v);
        if out.len() >= WORKFLOW_RUNS_LIMITS.max_phases { break; }
    }
    if out.is_empty() { None } else { Some(out) }
}

pub fn read_phase_names(raw: Option<&Value>) -> Option<Vec<String>> {
    let raw = raw?.as_array()?;
    let mut names: Vec<String> = vec![];
    for value in raw {
        let Some(v) = value.as_str() else { continue };
        let name = slice_chars(v, WORKFLOW_RUNS_LIMITS.max_phase_name_length);
        if name.is_empty() { continue; }
        names.push(name);
        if names.len() >= WORKFLOW_RUNS_LIMITS.max_phases { break; }
    }
    if names.is_empty() { None } else { Some(names) }
}

fn bounded_hole_prompt(raw: Option<String>) -> Option<String> {
    let raw = raw?;
    let max = WORKFLOW_RUNS_LIMITS.max_hole_prompt_length;
    if raw.chars().count() <= max { Some(raw) }
    else {
        let mut s = slice_chars(&raw, max - 1);
        s.push('…');
        Some(s)
    }
}

pub fn reduce_hole_reached(run: Value, payload: &Map<String, Value>) -> Value {
    let Some(instance) = payload.get("instance").and_then(|i| i.as_object()) else { return run };
    let Some(site_id) = instance.get("siteId").and_then(|v| non_empty_str(v)).map(str::to_string) else { return run };
    let ordinal = instance.get("ordinal").and_then(as_int).unwrap_or(0);
    let Some(name) = bounded_phase_name(payload.get("name").and_then(|v| non_empty_str(v))) else { return run };
    let hole_type = payload.get("type").and_then(non_empty_string).map(|t| slice_chars(&t, WORKFLOW_RUNS_LIMITS.max_hole_type_length));
    let prompt = bounded_hole_prompt(payload.get("prompt").and_then(non_empty_string));
    let since = payload.get("reachedAt").and_then(read_epoch).or_else(|| payload.get("since").and_then(read_epoch));
    let mut entry = Map::new();
    entry.insert("siteId".into(), json!(site_id));
    entry.insert("ordinal".into(), json!(ordinal));
    entry.insert("name".into(), json!(name));
    if let Some(t) = &hole_type { entry.insert("type".into(), json!(t)); }
    if let Some(p) = &prompt { entry.insert("prompt".into(), json!(p)); }
    entry.insert("state".into(), json!("waiting"));
    if let Some(s) = since { entry.insert("since".into(), json!(s)); }
    let entry = Value::Object(entry);
    let existing = arr(&run, "holes").cloned().unwrap_or_default();
    let mut out = run;
    if let Some(i) = existing.iter().position(|h| get_str(h, "siteId") == get_str(&entry, "siteId")) {
        let previous = &existing[i];
        let mut merged = entry;
        if hole_type.is_none() {
            if let Some(t) = get(previous, "type").cloned() { set(&mut merged, "type", t); }
        }
        if prompt.is_none() {
            if let Some(p) = get(previous, "prompt").cloned() { set(&mut merged, "prompt", p); }
        }
        let mut next = existing;
        next[i] = merged;
        set(&mut out, "holes", Value::Array(next));
        return out;
    }
    if existing.len() >= WORKFLOW_RUNS_LIMITS.max_holes {
        set(&mut out, "truncated", Value::Bool(true));
        return out;
    }
    let mut next = existing;
    next.push(entry);
    set(&mut out, "holes", Value::Array(next));
    out
}

/// shiftPhaseAlongside: old table + "insert k phases after position h" -> new alongside indexes.
fn shift_phase_alongside(run: &Value, names: &[String]) -> Option<Vec<Value>> {
    let old = arr(run, "phaseNames")?;
    let alongside = arr(run, "phaseAlongside")?;
    let inserted = names.len() as i64 - old.len() as i64;
    if inserted < 0 { return None; }
    let inserted = inserted as usize;
    let mut h: i64 = -1;
    for (i, o) in old.iter().enumerate() {
        if o.as_str() != names.get(i).map(String::as_str) { break; }
        h = i as i64;
    }
    if h < 0 { return None; }
    let h = h as usize;
    for (i, o) in old.iter().enumerate().skip(h + 1) {
        if o.as_str() != names.get(i + inserted).map(String::as_str) { return None; }
    }
    let shift = |i: i64| -> i64 { if i <= h as i64 { i } else { i + inserted as i64 } };
    let mut out: Vec<Value> = Vec::with_capacity(names.len());
    for i in 0..names.len() {
        let entry: Vec<Value> = if i > h && i <= h + inserted {
            vec![]
        } else {
            let source = if i <= h { i } else { i - inserted };
            alongside.get(source).and_then(Value::as_array).cloned().unwrap_or_default()
                .into_iter().filter_map(|v| as_int(&v)).map(shift).map(Value::from).collect()
        };
        out.push(Value::Array(entry));
    }
    if out.iter().any(|e| e.as_array().is_some_and(|a| !a.is_empty())) { Some(out) } else { None }
}

pub fn reduce_hole_filled(run: Value, payload: &Map<String, Value>) -> Value {
    let Some(site_id) = payload.get("siteId").and_then(|v| non_empty_str(v)).map(str::to_string) else { return run };
    let filled_at = payload.get("filledAt").and_then(read_epoch);
    let filled_by = payload.get("filledBy").and_then(non_empty_string).map(|s| slice_chars(&s, 128));
    let mut next = run.clone();
    let existing = arr(&run, "holes").cloned().unwrap_or_default();
    if let Some(i) = existing.iter().position(|h| get_str(h, "siteId") == Some(site_id.as_str())) {
        let mut filled = existing[i].clone();
        remove(&mut filled, "prompt");
        set(&mut filled, "state", json!("filled"));
        if let Some(t) = filled_at { set(&mut filled, "filledAt", json!(t)); }
        if let Some(b) = &filled_by { set(&mut filled, "filledBy", json!(b)); }
        let mut holes = existing;
        holes[i] = filled;
        set(&mut next, "holes", Value::Array(holes));
    }
    let Some(phase_names) = read_phase_names(payload.get("phaseNames")) else { return next };
    let phase_holes = read_phase_holes(payload.get("holes"), phase_names.len());
    let alongside = shift_phase_alongside(&run, &phase_names);
    remove(&mut next, "phaseAlongside");
    remove(&mut next, "phaseHoles");
    set(&mut next, "phaseNames", json!(phase_names));
    if let Some(a) = alongside { set(&mut next, "phaseAlongside", Value::Array(a)); }
    if let Some(h) = phase_holes { set(&mut next, "phaseHoles", json!(h)); }
    next
}

/// withoutWaitingHoles: strip waiting records (new life / terminal); filled persist.
pub fn without_waiting_holes(mut run: Value) -> Value {
    let Some(holes) = arr(&run, "holes").cloned() else { return run };
    let kept: Vec<Value> = holes.into_iter().filter(|h| get_str(h, "state") == Some("filled")).collect();
    if kept.is_empty() { remove(&mut run, "holes"); } else { set(&mut run, "holes", Value::Array(kept)); }
    run
}
