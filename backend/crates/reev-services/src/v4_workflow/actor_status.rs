//! Port of workflow-runs-actor-status.ts: derived actor tri-state.
use super::entries::instance_key;
use super::limits::*;
use serde_json::Value;
use std::collections::HashSet;

pub fn with_derived_workflow_actor_statuses(run: Value) -> Value {
    let nodes = arr(&run, "nodes").cloned().unwrap_or_default();
    let mut executing: HashSet<String> = HashSet::new();
    let mut live: HashSet<String> = HashSet::new();
    let mut owned: HashSet<String> = HashSet::new();
    for node in &nodes {
        let (Some(a_site), Some(a_ord)) = (get_str(node, "actorSiteId"), get(node, "actorOrdinal").and_then(as_num)) else { continue };
        let key = format!("{a_site}\0{a_ord}");
        owned.insert(key.clone());
        match get_str(node, "phase") {
            Some("executing") | Some("repairing") | Some("nudged") => { executing.insert(key); }
            Some("queued") | Some("dispatched") | Some("waiting") => { live.insert(key); }
            _ => {}
        }
    }
    let run_live = matches!(get_str(&run, "status"), Some("pending") | Some("running"));
    let actors = arr(&run, "actors").cloned().unwrap_or_default();
    let mut out_actors = Vec::with_capacity(actors.len());
    for actor in actors {
        let site = get_str(&actor, "siteId").unwrap_or("");
        let ord = get(&actor, "ordinal").and_then(as_num).unwrap_or(0.0);
        let key = format!("{site}\0{ord}");
        let status = if !run_live { "completed" }
            else if executing.contains(&key) { "running" }
            else if live.contains(&key) || !owned.contains(&key) { "waiting" }
            else { "completed" };
        if get_str(&actor, "status") == Some(status) { out_actors.push(actor); }
        else {
            let mut a = actor;
            set(&mut a, "status", Value::from(status));
            out_actors.push(a);
        }
    }
    let mut out = run;
    set(&mut out, "actors", Value::Array(out_actors));
    // instance_key used by sibling modules; keep the helper referenced.
    let _ = instance_key;
    out
}
