//! Ported contract tests for the workflowRuns reducer (mirrors
//! packages/shared/test/zcodeProtocolV4WorkflowRuns{,Caps,Eviction,Holes,CachedSettle}.test.ts).
use reev_services::v4_workflow::{
    reduce_workflow_runs_state, WorkflowRunProgressEnvelope, WorkflowRunsState,
};
use reev_services::v4_workflow::limits::{WorkflowRunEntryLimits, ENTRY_LIMITS, WORKFLOW_RUNS_LIMITS};
use serde_json::{json, Map, Value};

const RUN_ID: &str = "dwfrun-1";

fn payload(v: Value) -> Map<String, Value> { v.as_object().unwrap().clone() }

struct Log { seq: i64 }
impl Log {
    fn new() -> Self { Self { seq: -1 } }
    fn progress(&mut self, event_type: &str, p: Value) -> (WorkflowRunProgressEnvelope<'static>, Map<String, Value>) {
        self.seq += 1;
        let map = payload(p);
        (WorkflowRunProgressEnvelope {
            run_id: Some(RUN_ID), tool_call_id: Some("tc-1"),
            sequence: Some(self.seq), event_type: Some(Box::leak(event_type.to_string().into_boxed_str())),
            payload: None, actor_session_id: None,
        }, map)
    }
}

fn reduce_all(events: &[(WorkflowRunProgressEnvelope, Map<String, Value>)], limits: &WorkflowRunEntryLimits) -> WorkflowRunsState {
    let mut state: Option<WorkflowRunsState> = None;
    for (env, p) in events {
        let env = WorkflowRunProgressEnvelope {
            run_id: env.run_id, tool_call_id: env.tool_call_id, sequence: env.sequence,
            event_type: env.event_type, payload: Some(p), actor_session_id: env.actor_session_id,
        };
        if let Some(next) = reduce_workflow_runs_state(state.as_ref(), &env, limits) { state = Some(next); }
    }
    state.expect("state")
}

fn started() -> Value { json!({"caps": {"maxConcurrency": 4}, "runId": RUN_ID}) }

#[test]
fn run_started_creates_running_entry() {
    let mut log = Log::new();
    let events = vec![log.progress("run-started", started())];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.revision, 1);
    assert_eq!(state.runs[0], json!({
        "runId": RUN_ID, "toolCallId": "tc-1", "status": "running",
        "usage": {"spentTokens": 0, "nodesUsed": 0}, "actors": [], "nodes": [],
        "lastEventSequence": 0,
    }));
}

#[test]
fn node_phases_upsert_by_instance() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "kind": "ask", "actor": {"siteId": "actor#1", "ordinal": 1}})),
        log.progress("node-dispatched", json!({"instance": {"siteId": "ask#1", "ordinal": 1}})),
        log.progress("node-repairing", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "attempt": 1})),
        log.progress("node-settled", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "outcome": "ok"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["nodes"], json!([{
        "siteId": "ask#1", "ordinal": 1, "kind": "ask", "phase": "settled",
        "outcome": "ok", "actorSiteId": "actor#1", "actorOrdinal": 1,
    }]));
}

#[test]
fn cached_settle_without_queued() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("node-settled", json!({"instance": {"siteId": "world-read#1", "ordinal": 1}, "outcome": "ok", "cached": true})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["nodes"], json!([{
        "siteId": "world-read#1", "ordinal": 1, "phase": "settled", "outcome": "ok", "cached": true,
    }]));
}

#[test]
fn usage_spent_tokens_and_step_counting() {
    let mut log = Log::new();
    let dispatched = |log: &mut Log, site: &str| vec![
        log.progress("node-queued", json!({"instance": {"siteId": site, "ordinal": 1}, "kind": "ask", "actor": {"siteId": "actor#1", "ordinal": 1}})),
        log.progress("node-dispatched", json!({"instance": {"siteId": site, "ordinal": 1}})),
    ];
    let mut events = vec![
        log.progress("run-started", started()),
        log.progress("actor-created", json!({"actor": {"siteId": "actor#1", "ordinal": 1}})),
    ];
    events.extend(dispatched(&mut log, "ask#1"));
    events.push(log.progress("usage-updated", json!({"spentTokens": 1234})));
    events.extend(dispatched(&mut log, "ask#2"));
    events.extend(dispatched(&mut log, "ask#3"));
    events.push(log.progress("usage-updated", json!({"spentTokens": 2000})));
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["usage"], json!({"spentTokens": 2000, "nodesUsed": 3}));
}

#[test]
fn step_count_idempotent_on_dispatched_replay() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "kind": "ask"})),
        log.progress("node-dispatched", json!({"instance": {"siteId": "ask#1", "ordinal": 1}})),
        log.progress("node-dispatched", json!({"instance": {"siteId": "ask#1", "ordinal": 1}})),
        log.progress("node-executing", json!({"instance": {"siteId": "ask#1", "ordinal": 1}})),
        log.progress("usage-updated", json!({"spentTokens": 9})),
        log.progress("usage-updated", json!({})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["usage"], json!({"spentTokens": 9, "nodesUsed": 1}));
}

#[test]
fn run_settled_error_truncated_to_limit() {
    let mut log = Log::new();
    let long = "长".repeat(WORKFLOW_RUNS_LIMITS.max_error_length + 50);
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-settled", json!({"status": "errored", "error": {"code": "ReportCapExceeded", "message": long}})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["status"], json!("errored"));
    assert_eq!(state.runs[0]["error"].as_str().unwrap().chars().count(), WORKFLOW_RUNS_LIMITS.max_error_length);
}

#[test]
fn run_settled_unknown_status_becomes_errored() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-settled", json!({"status": "exploded"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["status"], json!("errored"));
    assert!(state.runs[0]["error"].as_str().unwrap().contains("exploded"));
    assert!(state.runs[0].get("resumable").is_none());
}

#[test]
fn run_settled_legacy_words_keep_message() {
    for status in ["cancelled", "failed"] {
        let mut log = Log::new();
        let events = vec![
            log.progress("run-started", started()),
            log.progress("run-settled", json!({"status": status, "error": {"code": "DriverError", "message": "old words"}})),
        ];
        let state = reduce_all(&events, &ENTRY_LIMITS);
        assert_eq!(state.runs[0]["status"], json!("errored"));
        assert_eq!(state.runs[0]["error"], json!("old words"));
    }
}

#[test]
fn second_run_started_clears_settlement_ghosts() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-settled", json!({"status": "stopped", "stopReason": "interrupted", "error": {"code": "Interrupted", "message": "owner exited"}})),
        log.progress("run-started", started()),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs.len(), 1);
    assert_eq!(state.runs[0]["status"], json!("running"));
    assert!(state.runs[0].get("error").is_none());
    assert!(state.runs[0].get("stopReason").is_none());
    assert_eq!(state.runs[0]["usage"], json!({"spentTokens": 0, "nodesUsed": 0}));
}

#[test]
fn log_event_only_advances_water_mark() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("log", json!({"message": "开始"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["nodes"], json!([]));
    assert_eq!(state.runs[0]["lastEventSequence"], json!(1));
}

#[test]
fn invalid_envelopes_return_none() {
    let p = payload(json!({}));
    let env = WorkflowRunProgressEnvelope { event_type: Some("run-started"), sequence: Some(0), payload: Some(&p), ..Default::default() };
    assert!(reduce_workflow_runs_state(None, &env, &ENTRY_LIMITS).is_none());
    let env = WorkflowRunProgressEnvelope { run_id: Some(RUN_ID), sequence: Some(0), payload: Some(&p), ..Default::default() };
    assert!(reduce_workflow_runs_state(None, &env, &ENTRY_LIMITS).is_none());
}

#[test]
fn unlocatable_instances_build_nothing_but_advance_water_mark() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#1"}, "kind": "ask"})),
        log.progress("actor-created", json!({"actor": {"ordinal": 1}, "name": "planner"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["nodes"], json!([]));
    assert_eq!(state.runs[0]["actors"], json!([]));
    assert_eq!(state.runs[0]["lastEventSequence"], json!(2));
}

#[test]
fn overlong_actor_name_is_bounded() {
    let mut log = Log::new();
    let long_name = format!("reader-{}", "sections-x.tex+".repeat(12));
    assert!(long_name.chars().count() > WORKFLOW_RUNS_LIMITS.max_actor_name_length);
    let expected: String = long_name.chars().take(WORKFLOW_RUNS_LIMITS.max_actor_name_length).collect();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("actor-created", json!({"actor": {"siteId": "actor#1", "ordinal": 6}, "name": long_name})),
        log.progress("escalation-raised", json!({"qid": "q-1", "question": "路径读不到", "actor": {"siteId": "actor#1", "ordinal": 6}, "actorName": long_name})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["actors"][0]["name"], json!(expected));
    assert_eq!(state.runs[0]["pendingQuestions"][0]["actorName"], json!(expected));
}

#[test]
fn mid_stream_first_event_lands_pending() {
    let p = payload(json!({"message": "中途接入"}));
    let env = WorkflowRunProgressEnvelope { run_id: Some(RUN_ID), sequence: Some(7), event_type: Some("log"), payload: Some(&p), ..Default::default() };
    let state = reduce_workflow_runs_state(None, &env, &ENTRY_LIMITS).expect("state");
    assert_eq!(state.runs[0]["status"], json!("pending"));
    assert_eq!(state.runs[0]["lastEventSequence"], json!(7));
    assert!(state.runs[0].get("toolCallId").is_none());
}

#[test]
fn tool_call_id_filled_once_then_never_rewritten() {
    let p0 = payload(started());
    let env0 = WorkflowRunProgressEnvelope { run_id: Some(RUN_ID), sequence: Some(0), event_type: Some("run-started"), payload: Some(&p0), ..Default::default() };
    let first = reduce_workflow_runs_state(None, &env0, &ENTRY_LIMITS).expect("first");
    assert!(first.runs[0].get("toolCallId").is_none());
    let p1 = payload(json!({}));
    let env1 = WorkflowRunProgressEnvelope { run_id: Some(RUN_ID), tool_call_id: Some("tc-late"), sequence: Some(1), event_type: Some("log"), payload: Some(&p1), ..Default::default() };
    let with_tool = reduce_workflow_runs_state(Some(&first), &env1, &ENTRY_LIMITS).expect("with");
    assert_eq!(with_tool.runs[0]["toolCallId"], json!("tc-late"));
    let env2 = WorkflowRunProgressEnvelope { run_id: Some(RUN_ID), tool_call_id: Some("tc-other"), sequence: Some(2), event_type: Some("log"), payload: Some(&p1), ..Default::default() };
    let relabeled = reduce_workflow_runs_state(Some(&with_tool), &env2, &ENTRY_LIMITS).expect("relabel");
    assert_eq!(relabeled.runs[0]["toolCallId"], json!("tc-late"));
}

#[test]
fn lineage_both_ends_carried() {
    let mut log = Log::new();
    let mut s = started();
    s["resumedFrom"] = json!("dwfrun-prev");
    let events = vec![
        log.progress("run-started", s),
        log.progress("run-settled", json!({"status": "stopped", "stopReason": "superseded", "supersededBy": "dwfrun-next"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["status"], json!("stopped"));
    assert_eq!(state.runs[0]["stopReason"], json!("superseded"));
    assert_eq!(state.runs[0]["resumedFrom"], json!("dwfrun-prev"));
    assert_eq!(state.runs[0]["supersededBy"], json!("dwfrun-next"));
    assert!(state.runs[0].get("resumable").is_none());
}

#[test]
fn superseded_by_only_with_superseded_reason() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-settled", json!({"status": "stopped", "stopReason": "user", "supersededBy": "dwfrun-x"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert!(state.runs[0].get("supersededBy").is_none());
    assert!(state.runs[0].get("resumedFrom").is_none());
}

#[test]
fn resumable_only_when_true() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-settled", json!({"status": "stopped", "stopReason": "interrupted", "resumable": true})),
    ];
    assert_eq!(reduce_all(&events, &ENTRY_LIMITS).runs[0]["resumable"], json!(true));
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-settled", json!({"status": "errored", "resumable": false})),
    ];
    assert!(reduce_all(&events, &ENTRY_LIMITS).runs[0].get("resumable").is_none());
}

#[test]
fn stop_reason_closed_set_and_only_when_stopped() {
    for reason in ["user", "model", "provider", "interrupted"] {
        let mut log = Log::new();
        let events = vec![
            log.progress("run-started", started()),
            log.progress("run-settled", json!({"status": "stopped", "stopReason": reason, "resumable": true})),
        ];
        assert_eq!(reduce_all(&events, &ENTRY_LIMITS).runs[0]["stopReason"], json!(reason));
    }
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-settled", json!({"status": "stopped", "stopReason": "crash"})),
    ];
    assert!(reduce_all(&events, &ENTRY_LIMITS).runs[0].get("stopReason").is_none());
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-settled", json!({"status": "errored", "stopReason": "user"})),
    ];
    assert!(reduce_all(&events, &ENTRY_LIMITS).runs[0].get("stopReason").is_none());
}

#[test]
fn replay_of_same_event_returns_none() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("actor-created", json!({"actor": {"siteId": "actor#1", "ordinal": 1}, "name": "a"})),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "kind": "ask", "actor": {"siteId": "actor#1", "ordinal": 1}})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    // Re-reduce the last event (same sequence): no semantic change -> None.
    let (env, p) = &events[2];
    let env = WorkflowRunProgressEnvelope {
        run_id: env.run_id, tool_call_id: env.tool_call_id, sequence: env.sequence,
        event_type: env.event_type, payload: Some(p), actor_session_id: env.actor_session_id };
    assert!(reduce_workflow_runs_state(Some(&state), &env, &ENTRY_LIMITS).is_none());
    assert_eq!(state.revision, 3);
}

#[test]
fn derived_actor_statuses() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("actor-created", json!({"actor": {"siteId": "actor#1", "ordinal": 1}, "name": "a"})),
        log.progress("actor-created", json!({"actor": {"siteId": "actor#2", "ordinal": 1}, "name": "b"})),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "kind": "ask", "actor": {"siteId": "actor#1", "ordinal": 1}})),
        log.progress("node-executing", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "actor": {"siteId": "actor#1", "ordinal": 1}})),
        log.progress("node-settled", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "outcome": "ok"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    let actors = state.runs[0]["actors"].as_array().unwrap();
    // actor#1: settled node only -> completed; actor#2: no nodes, run live -> waiting.
    assert_eq!(actors[0]["status"], json!("completed"));
    assert_eq!(actors[1]["status"], json!("waiting"));
}

#[test]
fn phases_entered_rounds_take_max() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("phase-entered", json!({"name": "gather", "ordinal": 1})),
        log.progress("phase-entered", json!({"name": "gather", "ordinal": 3})),
        log.progress("phase-entered", json!({"name": "gather", "ordinal": 2})),
        log.progress("phase-entered", json!({"name": "write"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["phases"], json!([{"name": "gather", "rounds": 3}, {"name": "write", "rounds": 1}]));
    assert_eq!(state.runs[0]["currentPhase"], json!("write"));
}

#[test]
fn holes_reach_then_fill() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("run-launched", json!({"phaseNames": ["plan", "build", "verify"]})),
        log.progress("hole-reached", json!({"instance": {"siteId": "hole#abcdef12", "ordinal": 1}, "name": "build", "type": "Plan", "prompt": "?", "reachedAt": 1000})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    let holes = state.runs[0]["holes"].as_array().unwrap();
    assert_eq!(holes.len(), 1);
    assert_eq!(holes[0]["state"], json!("waiting"));
    // Terminal clears waiting holes.
    let mut log2 = Log::new();
    let _ = &mut log2;
    let p = payload(json!({"status": "completed"}));
    let env = WorkflowRunProgressEnvelope { run_id: Some(RUN_ID), sequence: Some(10), event_type: Some("run-settled"), payload: Some(&p), ..Default::default() };
    let settled = reduce_workflow_runs_state(Some(&state), &env, &ENTRY_LIMITS).expect("settled");
    assert!(settled.runs[0].get("holes").is_none());
}

#[test]
fn small_limits_reject_and_count_unlisted() {
    let limits = WorkflowRunEntryLimits { max_actors: 1, max_nodes: 1, max_phases: 4 };
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("actor-created", json!({"actor": {"siteId": "actor#1", "ordinal": 1}})),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "kind": "ask", "actor": {"siteId": "actor#1", "ordinal": 1}})),
        // Second actor rejected (table full of non-finished entries: actor#1 has a live queued node).
        log.progress("actor-created", json!({"actor": {"siteId": "actor#2", "ordinal": 1}})),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#2", "ordinal": 1}, "kind": "ask", "actor": {"siteId": "actor#2", "ordinal": 1}})),
    ];
    let state = reduce_all(&events, &limits);
    let run = &state.runs[0];
    assert_eq!(run["actors"].as_array().unwrap().len(), 1);
    assert_eq!(run["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(run["truncated"], json!(true));
    // Refused births counted.
    assert_eq!(run["usage"]["nodesUnlisted"], json!(1));
    assert_eq!(run["unlistedByPhase"][0]["actors"], json!(1));
}

#[test]
fn eviction_makes_room_for_live_newcomer() {
    let limits = WorkflowRunEntryLimits { max_actors: 1, max_nodes: 2, max_phases: 4 };
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("actor-created", json!({"actor": {"siteId": "actor#1", "ordinal": 1}})),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "kind": "ask", "actor": {"siteId": "actor#1", "ordinal": 1}})),
        log.progress("node-settled", json!({"instance": {"siteId": "ask#1", "ordinal": 1}, "outcome": "ok"})),
        // actor#1's group is finished: the next actor birth evicts it.
        log.progress("actor-created", json!({"actor": {"siteId": "actor#2", "ordinal": 1}})),
        log.progress("node-queued", json!({"instance": {"siteId": "ask#2", "ordinal": 1}, "kind": "ask", "actor": {"siteId": "actor#2", "ordinal": 1}})),
    ];
    let state = reduce_all(&events, &limits);
    let run = &state.runs[0];
    let actors = run["actors"].as_array().unwrap();
    assert_eq!(actors.len(), 1);
    assert_eq!(actors[0]["siteId"], json!("actor#2"));
    assert_eq!(run["truncated"], json!(true));
    // Evicted actor+node accounted per phase bucket (no phase -> the unnamed bucket).
    let buckets = run["unlistedByPhase"].as_array().unwrap();
    assert_eq!(buckets[0]["actors"], json!(1));
    assert_eq!(buckets[0]["actorsSettled"], json!(1));
    assert_eq!(buckets[0]["settled"], json!(1));
    assert_eq!(run["usage"]["nodesUnlisted"], json!(1));
    assert_eq!(run["usage"]["nodesUnlistedSettled"], json!(1));
}

#[test]
fn artifact_publish_and_tagged_report_count() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("artifact-published", json!({"artifact": {"id": "chart-1", "kind": "chart", "version": 1, "title": "Timing"}})),
        log.progress("report", json!({"instance": {"siteId": "report#1", "ordinal": 1}, "item": {"ms": 12}, "artifactId": "chart-1"})),
        log.progress("report", json!({"instance": {"siteId": "report#1", "ordinal": 2}, "item": "done"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    let artifacts = state.runs[0]["artifacts"].as_array().unwrap();
    assert_eq!(artifacts[0]["id"], json!("chart-1"));
    assert_eq!(artifacts[0]["itemCount"], json!(1));
    let reports = state.runs[0]["reports"].as_array().unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[1]["preview"], json!("done"));
}

#[test]
fn pending_questions_lifecycle() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("escalation-raised", json!({"qid": "q-1", "question": "blocked?", "actor": {"siteId": "actor#1", "ordinal": 1}})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    assert_eq!(state.runs[0]["pendingQuestions"].as_array().unwrap().len(), 1);
    let p = payload(json!({"qid": "q-1"}));
    let env = WorkflowRunProgressEnvelope { run_id: Some(RUN_ID), sequence: Some(5), event_type: Some("escalation-resolved"), payload: Some(&p), ..Default::default() };
    let resolved = reduce_workflow_runs_state(Some(&state), &env, &ENTRY_LIMITS).expect("resolved");
    // Zero questions -> the whole key is absent.
    assert!(resolved.runs[0].get("pendingQuestions").is_none());
}

#[test]
fn canonical_key_order_matches_schema() {
    let mut log = Log::new();
    let events = vec![
        log.progress("run-started", started()),
        log.progress("phase-entered", json!({"name": "gather"})),
        log.progress("run-settled", json!({"status": "completed"})),
    ];
    let state = reduce_all(&events, &ENTRY_LIMITS);
    let keys: Vec<&String> = state.runs[0].as_object().unwrap().keys().collect();
    let expected = ["runId", "toolCallId", "status", "usage", "actors", "nodes", "phases", "currentPhase", "lastEventSequence"];
    assert_eq!(keys, expected.iter().map(|k| k.to_string()).collect::<Vec<_>>().iter().collect::<Vec<&String>>());
}
