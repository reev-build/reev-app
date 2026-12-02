//! Port of workflow-runs-entries.ts: birth facts -> actor entry, bounded strings.
use super::limits::*;
use serde_json::Value;

pub fn bounded_actor_name(name: Option<&str>) -> Option<String> {
    name.map(|n| slice_chars(n, WORKFLOW_RUNS_LIMITS.max_actor_name_length))
}

pub fn bounded_phase_name(name: Option<&str>) -> Option<String> {
    name.map(|n| slice_chars(n, WORKFLOW_RUNS_LIMITS.max_phase_name_length))
}

pub fn bounded_session_id(v: &Value) -> Option<String> {
    let t = non_empty_str(v)?;
    if t.chars().count() <= WORKFLOW_RUNS_LIMITS.max_session_id_length { Some(t.to_string()) } else { None }
}

fn bounded_actor_model(model: Option<&str>) -> Option<String> {
    match model {
        Some(m) if m.chars().count() <= WORKFLOW_RUNS_LIMITS.max_subagent_model_length => Some(m.to_string()),
        _ => None,
    }
}

pub fn non_empty_string(v: &Value) -> Option<String> {
    non_empty_str(v).map(str::to_string)
}

#[derive(Clone, Debug, PartialEq)]
pub struct InstanceRef { pub site_id: String, pub ordinal: i64 }

pub fn instance_key(r: &InstanceRef) -> String {
    format!("{}\0{}", r.site_id, r.ordinal)
}

/// Engine InstanceRef / ActorRef: {siteId, ordinal}. Missing either -> None.
pub fn workflow_instance_ref(v: &Value) -> Option<InstanceRef> {
    let o = v.as_object()?;
    let site_id = non_empty_str(o.get("siteId")?)?.to_string();
    let ordinal = as_num(o.get("ordinal")?)? as i64;
    Some(InstanceRef { site_id, ordinal })
}

/// workflowActorEntry: identical shape for `actor-created` and activation dispatches.
/// `status` is a placeholder recomputed by with_derived_workflow_actor_statuses.
pub fn workflow_actor_entry(
    r: &InstanceRef,
    name: &Value,
    phase_name: Option<&str>,
    session_id: Option<&str>,
    model: &Value,
) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("siteId".into(), Value::from(r.site_id.clone()));
    o.insert("ordinal".into(), Value::from(r.ordinal));
    if let Some(n) = bounded_actor_name(non_empty_str(name)) { o.insert("name".into(), Value::from(n)); }
    if let Some(s) = session_id { o.insert("sessionId".into(), Value::from(s)); }
    if let Some(p) = phase_name { o.insert("phaseName".into(), Value::from(p)); }
    if let Some(m) = bounded_actor_model(non_empty_str(model)) { o.insert("model".into(), Value::from(m)); }
    o.insert("status".into(), Value::from("waiting"));
    Value::Object(o)
}
