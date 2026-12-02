//! Port of workflow-runs-actor-session.ts: which session holds a subagent transcript.
use super::entries::{bounded_session_id, InstanceRef};
use super::limits::*;
use serde_json::Value;

pub fn actors_with_transcript_session(
    actors: Vec<Value>,
    event_type: &str,
    payload: &serde_json::Map<String, Value>,
    actor_ref: Option<&InstanceRef>,
    envelope_session_id: Option<&str>,
) -> Vec<Value> {
    let Some(actor_ref) = actor_ref else { return actors };
    let session_id: Option<String> = if event_type == "node-settled" && payload.get("cached") == Some(&Value::Bool(true)) {
        payload.get("sourceSessionId").and_then(bounded_session_id)
            .or_else(|| envelope_session_id.and_then(|s| bounded_session_id(&Value::from(s))))
    } else if event_type == "node-dispatched" {
        envelope_session_id.and_then(|s| bounded_session_id(&Value::from(s)))
    } else { None };
    let Some(session_id) = session_id else { return actors };
    let Some(index) = actors.iter().position(|a| {
        get_str(a, "siteId") == Some(actor_ref.site_id.as_str())
            && get(a, "ordinal").and_then(as_num) == Some(actor_ref.ordinal as f64)
    }) else { return actors };
    if get_str(&actors[index], "sessionId") == Some(session_id.as_str()) { return actors; }
    let mut next = actors;
    set(&mut next[index], "sessionId", Value::from(session_id));
    next
}
