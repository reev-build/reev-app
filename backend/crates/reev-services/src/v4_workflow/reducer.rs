//! Port of workflow-runs-reducer.ts: one journal progress event -> new state.
//! Returns None on no semantic change (invalid event or byte-identical replay);
//! callers treat None as "emit no delta, do not bump revision".
use super::actor_session::actors_with_transcript_session;
use super::actor_status::with_derived_workflow_actor_statuses;
use super::artifacts::{count_tagged_report, upsert_bounded_by_artifact_id, workflow_artifact_summary};
use super::artifact::serialize_workflow_artifact;
use super::caps::{count_unlisted_instance, discount_unlisted_instance, evict_for_entry_budget, UnlistedInstanceEvent};
use super::concurrency::{reduce_concurrency_changed, reduce_run_caps_changed, without_cooldown};
use super::delta::{canonical_workflow_run, workflow_run_unchanged};
use super::entries::{bounded_actor_name, bounded_phase_name, workflow_actor_entry, workflow_instance_ref, InstanceRef};
use super::eviction::{absorb_refused_actor, absorb_refused_settled_node, admits_new_entry, seat_workflow_node, Seat};
use super::holes::{reduce_hole_filled, reduce_hole_reached, without_waiting_holes};
use super::limits::*;
use super::node_progress::{carry_node_progress, reduce_node_progress};
use super::phases::{reduce_phase_entered, reduce_run_launched};
use super::started::reduce_run_started;
use super::tables::{upsert_bounded_by_instance, upsert_bounded_by_qid};
use super::unlisted as _unlisted_used;
use serde_json::{json, Map, Value};

pub const STOP_REASONS: [&str; 5] = ["user", "model", "provider", "interrupted", "superseded"];

#[derive(Default)]
pub struct WorkflowRunsState {
    pub revision: i64,
    pub runs: Vec<Value>,
}

#[derive(Default)]
pub struct WorkflowRunProgressEnvelope<'a> {
    pub run_id: Option<&'a str>,
    pub tool_call_id: Option<&'a str>,
    pub sequence: Option<i64>,
    pub event_type: Option<&'a str>,
    pub payload: Option<&'a Map<String, Value>>,
    pub actor_session_id: Option<&'a str>,
}

fn node_event_phase(event_type: &str) -> Option<&'static str> {
    Some(match event_type {
        "node-queued" => "queued",
        "node-dispatched" => "dispatched",
        "node-executing" => "executing",
        "node-waiting" => "waiting",
        "node-repairing" => "repairing",
        "node-nudged" => "nudged",
        "node-settled" => "settled",
        _ => return None,
    })
}

pub fn reduce_workflow_runs_state(
    previous: Option<&WorkflowRunsState>,
    envelope: &WorkflowRunProgressEnvelope,
    limits: &WorkflowRunEntryLimits,
) -> Option<WorkflowRunsState> {
    let run_id = envelope.run_id?;
    let event_type = envelope.event_type?;
    let sequence = envelope.sequence.unwrap_or(0);
    let empty: Map<String, Value> = Map::new();
    let payload: &Map<String, Value> = envelope.payload.unwrap_or(&empty);

    let prior_runs: Vec<Value> = previous.map(|p| p.runs.clone()).unwrap_or_default();
    let prior_revision = previous.map(|p| p.revision).unwrap_or(0);
    let existing_index = prior_runs.iter().position(|r| get_str(r, "runId") == Some(run_id));
    let base: Value = match existing_index {
        Some(i) => prior_runs[i].clone(),
        None => {
            let mut o = Map::new();
            o.insert("runId".into(), json!(run_id));
            if let Some(t) = envelope.tool_call_id { o.insert("toolCallId".into(), json!(t)); }
            o.insert("status".into(), json!("pending"));
            o.insert("usage".into(), json!({"spentTokens": 0, "nodesUsed": 0}));
            o.insert("actors".into(), json!([]));
            o.insert("nodes".into(), json!([]));
            o.insert("lastEventSequence".into(), json!(sequence));
            Value::Object(o)
        }
    };
    let last_seq = get(&base, "lastEventSequence").and_then(as_int).unwrap_or(0);
    let derived = Derived {
        actor_session_id: envelope.actor_session_id,
        tool_call_id: envelope.tool_call_id,
        sequence: sequence.max(last_seq),
        advances_water_mark: sequence > last_seq,
        limits,
    };
    let next = canonical_workflow_run(&apply_workflow_run_event(base, event_type, payload, &derived));
    if let Some(i) = existing_index {
        if workflow_run_unchanged(&prior_runs[i], &next) { return None; }
    }
    let mut runs = prior_runs;
    match existing_index {
        Some(i) => runs[i] = next,
        None => runs.push(next),
    }
    if runs.len() > WORKFLOW_RUNS_LIMITS.max_runs {
        let excess = runs.len() - WORKFLOW_RUNS_LIMITS.max_runs;
        runs.drain(0..excess);
    }
    let runs = evict_for_entry_budget(runs, run_id);
    Some(WorkflowRunsState { revision: prior_revision + 1, runs })
}

struct Derived<'a> {
    actor_session_id: Option<&'a str>,
    tool_call_id: Option<&'a str>,
    sequence: i64,
    advances_water_mark: bool,
    limits: &'a WorkflowRunEntryLimits,
}

fn apply_workflow_run_event(base: Value, event_type: &str, payload: &Map<String, Value>, derived: &Derived) -> Value {
    let mut run = base;
    if let Some(t) = derived.tool_call_id {
        if get(&run, "toolCallId").is_none() { set(&mut run, "toolCallId", json!(t)); }
    }
    set(&mut run, "lastEventSequence", json!(derived.sequence));

    match event_type {
        "run-started" => reduce_run_started(run, payload),
        "actor-created" => {
            let Some(r) = payload.get("actor").and_then(workflow_instance_ref) else { return run };
            let phase_name = bounded_phase_name(payload.get("phaseName").and_then(|v| non_empty_str(v)));
            let actor = workflow_actor_entry(
                &r,
                payload.get("name").unwrap_or(&Value::Null),
                phase_name.as_deref(),
                derived.actor_session_id,
                payload.get("model").unwrap_or(&Value::Null),
            );
            let seated = if derived.advances_water_mark {
                super::eviction::with_room_for_actor(run, &r, derived.limits)
            } else { run };
            let actors = arr(&seated, "actors").cloned().unwrap_or_default();
            let upserted = upsert_bounded_by_instance(&actors, actor, derived.limits.max_actors,
                admits_new_entry(&seated, derived.advances_water_mark));
            let absorbed = if upserted.truncated && derived.advances_water_mark {
                absorb_refused_actor(seated, phase_name.as_deref(), derived.limits)
            } else { seated };
            let mut out = absorbed;
            set(&mut out, "actors", Value::Array(upserted.list));
            if upserted.truncated || get(&out, "truncated") == Some(&Value::Bool(true)) {
                if upserted.truncated { set(&mut out, "truncated", Value::Bool(true)); }
            }
            with_derived_workflow_actor_statuses(out)
        }
        "node-queued" | "node-dispatched" | "node-executing" | "node-waiting"
        | "node-repairing" | "node-nudged" | "node-settled" => {
            let Some(r) = payload.get("instance").and_then(workflow_instance_ref) else { return run };
            let phase = node_event_phase(event_type).expect("node event");
            let born = event_type == "node-queued"
                || (event_type == "node-settled" && payload.get("cached") == Some(&Value::Bool(true)));
            let actor_ref = payload.get("actor").and_then(|a| workflow_instance_ref(a));
            let dispatch_actor = if event_type == "node-dispatched" && actor_ref.is_some() {
                Some(workflow_actor_entry(
                    actor_ref.as_ref().expect("actor_ref"),
                    payload.get("actorName").unwrap_or(&Value::Null),
                    bounded_phase_name(payload.get("actorPhaseName").and_then(|v| non_empty_str(v))).as_deref(),
                    derived.actor_session_id,
                    payload.get("actorModel").unwrap_or(&Value::Null),
                ))
            } else { None };
            let seating = seat_workflow_node(run, &Seat {
                event_type,
                r: &r,
                actor_ref: actor_ref.as_ref(),
                actor: dispatch_actor.as_ref(),
                born,
                advances_water_mark: derived.advances_water_mark,
            }, derived.limits);
            let seated = seating.run;
            let nodes = arr(&seated, "nodes").cloned().unwrap_or_default();
            let previous_node = nodes.iter().find(|n| {
                get_str(n, "siteId") == Some(r.site_id.as_str()) && get(n, "ordinal").and_then(as_num) == Some(r.ordinal as f64)
            }).cloned();
            let kind = match payload.get("kind").and_then(Value::as_str) {
                Some("ask") => Some("ask"),
                Some("world-read") => Some("world-read"),
                _ => previous_node.as_ref().and_then(|p| get_str(p, "kind")),
            };
            let phase_name = bounded_phase_name(payload.get("phaseName").and_then(|v| non_empty_str(v)))
                .or_else(|| previous_node.as_ref().and_then(|p| get_str(p, "phaseName")).map(str::to_string));
            let mut node = Map::new();
            node.insert("siteId".into(), json!(r.site_id));
            node.insert("ordinal".into(), json!(r.ordinal));
            if let Some(k) = kind { node.insert("kind".into(), json!(k)); }
            node.insert("phase".into(), json!(phase));
            if let Some(o) = payload.get("outcome").and_then(Value::as_str).filter(|o| matches!(*o, "ok" | "failed" | "cancelled")) {
                node.insert("outcome".into(), json!(o));
            }
            if payload.get("cached") == Some(&Value::Bool(true)) { node.insert("cached".into(), Value::Bool(true)); }
            if let Some(a) = &actor_ref {
                node.insert("actorSiteId".into(), json!(a.site_id));
                node.insert("actorOrdinal".into(), json!(a.ordinal));
            } else if let Some(p) = &previous_node {
                if let Some(s) = get_str(p, "actorSiteId") {
                    node.insert("actorSiteId".into(), json!(s));
                    if let Some(o) = get(p, "actorOrdinal").cloned() { node.insert("actorOrdinal".into(), o); }
                }
            }
            if let Some(p) = phase_name { node.insert("phaseName".into(), json!(p)); }
            for (k, v) in carry_node_progress(event_type, payload, previous_node.as_ref()) {
                node.insert(k, v);
            }
            let upserted = upsert_bounded_by_instance(&nodes, Value::Object(node.clone()), derived.limits.max_nodes, seating.admit_new);
            let first_dispatch = event_type == "node-dispatched"
                && admits_new_entry(&seated, derived.advances_water_mark)
                && previous_node.as_ref().map_or(true, |p| get_str(p, "phase") == Some("queued"));
            let restored = if seating.activated {
                discount_unlisted_instance(&get(&seated, "usage").cloned().unwrap_or_else(|| json!({})))
            } else { get(&seated, "usage").cloned().unwrap_or_else(|| json!({})) };
            let usage_base = if first_dispatch {
                let mut u = restored;
                let n = get(&u, "nodesUsed").and_then(as_int).unwrap_or(0) + 1;
                set(&mut u, "nodesUsed", json!(n));
                u
            } else { restored };
            let usage = count_unlisted_instance(&usage_base, &UnlistedInstanceEvent {
                rejected: upserted.truncated,
                advances_water_mark: derived.advances_water_mark,
                event_type,
                cached: payload.get("cached") == Some(&Value::Bool(true)),
            });
            let absorbed = if upserted.truncated && derived.advances_water_mark && born && phase == "settled" {
                absorb_refused_settled_node(seated, &Value::Object(node), derived.limits)
            } else { seated };
            let mut out = absorbed;
            let actors = arr(&out, "actors").cloned().unwrap_or_default();
            let actors = actors_with_transcript_session(actors, event_type, payload, actor_ref.as_ref(), derived.actor_session_id);
            set(&mut out, "actors", Value::Array(actors));
            if usage != get(&out, "usage").cloned().unwrap_or(Value::Null) {
                set(&mut out, "usage", usage);
            }
            set(&mut out, "nodes", Value::Array(upserted.list));
            if upserted.truncated { set(&mut out, "truncated", Value::Bool(true)); }
            with_derived_workflow_actor_statuses(out)
        }
        "node-progress" => {
            let Some(r) = payload.get("instance").and_then(workflow_instance_ref) else { return run };
            reduce_node_progress(run, &r, payload)
        }
        "report" => {
            let Some(r) = payload.get("instance").and_then(workflow_instance_ref) else { return run };
            let artifact_id = payload.get("artifactId").and_then(|v| non_empty_str(v)).map(str::to_string);
            let preview = workflow_report_preview(payload.get("item").unwrap_or(&Value::Null));
            let mut report = Map::new();
            report.insert("siteId".into(), json!(r.site_id));
            report.insert("ordinal".into(), json!(r.ordinal));
            report.insert("preview".into(), json!(preview));
            if let Some(a) = &artifact_id { report.insert("artifactId".into(), json!(a)); }
            let existing = arr(&run, "reports").cloned().unwrap_or_default();
            let first_sighting = !existing.iter().any(|item| {
                get_str(item, "siteId") == Some(r.site_id.as_str()) && get(item, "ordinal").and_then(as_num) == Some(r.ordinal as f64)
            });
            let upserted = upsert_bounded_by_instance(&existing, Value::Object(report), WORKFLOW_RUNS_LIMITS.max_reports, true);
            let counted = match (&artifact_id, first_sighting) {
                (Some(a), true) => count_tagged_report(arr(&run, "artifacts").cloned().as_ref(), a),
                _ => arr(&run, "artifacts").cloned(),
            };
            let mut out = run;
            set(&mut out, "reports", Value::Array(upserted.list));
            match counted {
                Some(c) => set(&mut out, "artifacts", Value::Array(c)),
                None => {}
            }
            if upserted.truncated { set(&mut out, "truncated", Value::Bool(true)); }
            out
        }
        "artifact-published" => {
            let Some(summary) = workflow_artifact_summary(payload.get("artifact").unwrap_or(&Value::Null)) else { return run };
            let list = arr(&run, "artifacts").cloned().unwrap_or_default();
            let (list, truncated) = upsert_bounded_by_artifact_id(&list, summary, WORKFLOW_RUNS_LIMITS.max_artifacts);
            let mut out = run;
            set(&mut out, "artifacts", Value::Array(list));
            if truncated { set(&mut out, "truncated", Value::Bool(true)); }
            out
        }
        "artifact-failed" => run,
        "usage-updated" => {
            // Carry the payload number verbatim (never float-rewrite an integer).
            let Some(spent) = payload.get("spentTokens").filter(|v| v.is_number()).cloned() else { return run };
            let mut usage = get(&run, "usage").cloned().unwrap_or_else(|| json!({}));
            set(&mut usage, "spentTokens", spent);
            let mut out = run;
            set(&mut out, "usage", usage);
            out
        }
        "escalation-raised" => {
            let (Some(qid), Some(question)) = (
                payload.get("qid").and_then(|v| non_empty_str(v)),
                payload.get("question").and_then(|v| non_empty_str(v)),
            ) else { return run };
            let actor_ref = payload.get("actor").and_then(|a| workflow_instance_ref(a));
            let actor_name = bounded_actor_name(payload.get("actorName").and_then(|v| non_empty_str(v)));
            let context = payload.get("context").and_then(|v| non_empty_str(v));
            let asked_at = payload.get("askedAt").and_then(|v| v.as_f64()).filter(|n| n.is_finite()).map(|n| n as i64);
            let mut pending = Map::new();
            pending.insert("qid".into(), json!(qid));
            if let Some(a) = &actor_ref {
                pending.insert("actorSiteId".into(), json!(a.site_id));
                pending.insert("actorOrdinal".into(), json!(a.ordinal));
            }
            if let Some(n) = actor_name { pending.insert("actorName".into(), json!(n)); }
            pending.insert("question".into(), json!(bounded_question_text(question)));
            if let Some(c) = context { pending.insert("context".into(), json!(bounded_question_text(c))); }
            if let Some(t) = asked_at { pending.insert("askedAt".into(), json!(t)); }
            let existing = arr(&run, "pendingQuestions").cloned().unwrap_or_default();
            let upserted = upsert_bounded_by_qid(&existing, Value::Object(pending), WORKFLOW_RUNS_LIMITS.max_pending_questions);
            let mut out = run;
            set(&mut out, "pendingQuestions", Value::Array(upserted.list));
            if upserted.truncated { set(&mut out, "truncated", Value::Bool(true)); }
            out
        }
        "escalation-resolved" => {
            let Some(qid) = payload.get("qid").and_then(|v| non_empty_str(v)) else { return run };
            without_pending_questions(run, &|p| get_str(p, "qid") != Some(qid))
        }
        "concurrency-changed" => reduce_concurrency_changed(run, payload),
        "run-caps-changed" => reduce_run_caps_changed(run, payload),
        "phase-entered" => reduce_phase_entered(run, payload),
        "run-launched" => reduce_run_launched(run, payload),
        "hole-reached" => reduce_hole_reached(run, payload),
        "hole-filled" => reduce_hole_filled(run, payload),
        "run-settled" => {
            let status = payload.get("status").and_then(Value::as_str);
            let message = payload.get("error").and_then(|e| as_obj(e)).and_then(|e| e.get("message")).and_then(Value::as_str);
            let cleared = without_waiting_holes(without_cooldown(without_pending_questions(run, &|_| false)));
            let stop_reason = if status == Some("stopped") {
                payload.get("stopReason").and_then(Value::as_str).filter(|s| STOP_REASONS.contains(s))
            } else { None };
            let superseded_by = if stop_reason == Some("superseded") {
                payload.get("supersededBy").and_then(|v| non_empty_str(v))
            } else { None };
            let terminal = matches!(status, Some("completed") | Some("errored") | Some("stopped"));
            let settled_message: Option<String> = if terminal {
                message.map(str::to_string)
            } else {
                Some(message.map(str::to_string)
                    .unwrap_or_else(|| format!("run settled with an unrecognized status: {}", status.map(Value::from).map(|v| v.to_string()).unwrap_or_else(|| "null".into()))))
            };
            let mut out = cleared;
            set(&mut out, "status", json!(if terminal { status.expect("terminal") } else { "errored" }));
            if let Some(s) = stop_reason { set(&mut out, "stopReason", json!(s)); } else { remove(&mut out, "stopReason"); }
            if let Some(s) = superseded_by { set(&mut out, "supersededBy", json!(s)); }
            if let Some(m) = settled_message {
                set(&mut out, "error", json!(slice_chars(&m, WORKFLOW_RUNS_LIMITS.max_error_length)));
            } else { remove(&mut out, "error"); }
            if payload.get("resumable") == Some(&Value::Bool(true)) { set(&mut out, "resumable", Value::Bool(true)); } else { remove(&mut out, "resumable"); }
            with_derived_workflow_actor_statuses(out)
        }
        _ => run, // log / compaction: water mark only
    }
}

fn bounded_question_text(text: &str) -> String {
    let limit = WORKFLOW_RUNS_LIMITS.max_question_length;
    if text.chars().count() <= limit { return text.to_string(); }
    let mut s = slice_chars(text, limit - 1);
    s.push('…');
    s
}

fn workflow_report_preview(item: &Value) -> String {
    let text = serialize_workflow_artifact(item).unwrap_or_default();
    let limit = WORKFLOW_RUNS_LIMITS.max_report_preview_length;
    if text.chars().count() <= limit { return text; }
    let mut s = slice_chars(&text, limit - 1);
    s.push('…');
    s
}

/// withoutPendingQuestions: keep by predicate; drop the whole key when empty.
fn without_pending_questions(run: Value, keep: &dyn Fn(&Value) -> bool) -> Value {
    let Some(current) = arr(&run, "pendingQuestions").cloned() else { return run };
    let remaining: Vec<Value> = current.iter().cloned().filter(|p| keep(p)).collect();
    if remaining.len() == current.len() { return run; }
    let mut out = run;
    if remaining.is_empty() { remove(&mut out, "pendingQuestions"); } else { set(&mut out, "pendingQuestions", Value::Array(remaining)); }
    out
}

