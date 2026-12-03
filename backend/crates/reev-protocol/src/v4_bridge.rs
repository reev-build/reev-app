//! Engine event -> v4 conversation delta mapper. Hub-side publisher feed.
//!
//! The engine pushes `session/event {sessionId, event:{seq,ts,type,data}}` notifications on the
//! `zcode-session` channel. [`V4Bridge::map`] turns each into the deltas the
//! [`crate::publisher::ConversationPublisher`] ingests, so v4 subscribers see streaming text,
//! reasoning, tool rows, pending interactions and the control phase.
use crate::frame::{Delta, Row, StreamPath};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
struct Sess {
    next: u64,
    turn: String,
    open_text: Option<u64>,
    open_reasoning: Option<u64>,
    tools: HashMap<String, Row>,
    pending: Vec<Value>,
    last_user: Option<String>,
    open: HashMap<u64, Row>,
    bg: Vec<Value>,
    /// `sendText` payload.source values handed over by the engine executor before the turn
    /// starts, FIFO per session. Matched onto the `userInput` row by input text on
    /// `turn.started`, mirroring TS where admission projects the intent's source onto the row.
    pending_sources: Vec<(String, Value)>,
    /// control.activeWorks while a foreground execution is live (reference snapshot.ts:
    /// the shell reads `foregroundExecutionId` from here to target its Stop command).
    works: Vec<Value>,
}

#[derive(Default)]
pub struct V4Bridge {
    s: Mutex<HashMap<String, Sess>>,
}

fn row(v: Value) -> Row {
    serde_json::from_value(v).expect("bridge row")
}
fn patch(k: &str, v: Value) -> Delta {
    let mut m = Map::new();
    m.insert(k.into(), v);
    Delta::StateUpdated { patch: m }
}
fn control(phase: &str, can_stop: bool, err: Value, works: &[Value]) -> Delta {
    patch(
        "control",
        json!({"phase": phase, "sessionEnded": false, "canStop": can_stop, "stopState": "none",
               "stopTargetKind": null, "activeWorks": works, "lastError": err, "apiRetry": null}),
    )
}

fn close_open(st: &mut Sess, state: &str, out: &mut Vec<Delta>) {
    st.open_text = None;
    st.open_reasoning = None;
    for (_, mut r) in std::mem::take(&mut st.open) {
        r.rest.insert("state".into(), json!(state));
        out.push(Delta::RowUpserted { row: r });
    }
}

impl V4Bridge {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record the validated `source` of an admitted `sendText` before the engine emits
    /// `turn.started` for it. Consumed (once) by the matching userInput row.
    pub fn note_input_source(&self, session_id: &str, text: &str, source: Value) {
        let mut g = crate::lock_recover(&self.s);
        g.entry(session_id.to_string())
            .or_default()
            .pending_sources
            .push((text.to_string(), source));
    }

    /// Drop a pending source whose prompt failed to reach the engine.
    pub fn drop_input_source(&self, session_id: &str, text: &str) {
        let mut g = crate::lock_recover(&self.s);
        if let Some(st) = g.get_mut(session_id) {
            if let Some(i) = st.pending_sources.iter().rposition(|(t, _)| t == text) {
                st.pending_sources.remove(i);
            }
        }
    }

    /// Map one `session/event` notification payload. `publisher_next_row` is the publisher's
    /// next free row id and `publisher_last_user` its newest userInput text (to skip the echo of
    /// a v4 `sendText` row that was already appended). Returns delta batches, one per event.
    pub fn map(
        &self,
        params: &Value,
        publisher_next_row: u64,
        publisher_last_user: Option<&str>,
    ) -> Option<(String, Vec<Vec<Delta>>)> {
        let sid = params.get("sessionId")?.as_str()?.to_string();
        let ev = params.get("event")?;
        let ty = ev.get("type")?.as_str()?;
        let d = ev.get("payload").cloned().unwrap_or(Value::Null);
        let seq = ev.get("seq").and_then(Value::as_u64).unwrap_or(0);
        let ts = ev.get("timestamp").and_then(Value::as_u64).unwrap_or(0);
        // CLI envelope type (+ streaming/tool sub-kind) -> internal kind names used below
        let sub = d.get("kind").and_then(Value::as_str).unwrap_or("");
        let kind: &str = match (ty, sub) {
            ("model.streaming", "text_delta") => "text.delta",
            ("model.streaming", "reasoning_delta") => "reasoning.delta",
            ("model.streaming", "tool_call") => "tool.call",
            ("tool.updated", "started") => "tool.started",
            ("tool.updated", "result") => "tool.result",
            ("turn.failed", _) => "turn.error",
            ("turn.interrupted" | "turn.cancelled", _) => "turn.interrupted",
            // the CLI wire reports a stopped turn as turn.completed with resultType "cancelled"
            ("turn.completed", _) if d.get("resultType").and_then(Value::as_str) == Some("cancelled") => "turn.interrupted",
            ("session.titleUpdated", _) => "title.updated",
            (t, _) => t,
        };
        let mut g = crate::lock_recover(&self.s);
        let st = g.entry(sid.clone()).or_default();
        if st.next < publisher_next_row {
            st.next = publisher_next_row;
        }
        // the CLI wire carries the turn id on the event envelope; engine-shaped events carry it in the payload
        let turn = d.get("turnId").or_else(|| ev.get("turnId")).and_then(Value::as_str).map(str::to_string);
        if let Some(t) = &turn {
            st.turn = t.clone();
        }
        let tid = st.turn.clone();
        let base = |rid: u64, extra: Value| {
            let mut o = json!({"rowId": rid, "entityId": format!("e{rid}"), "turnId": tid, "createdAt": ts, "createdAtSeq": seq});
            for (k, v) in extra.as_object().unwrap() {
                o[k] = v.clone();
            }
            row(o)
        };
        let mut out: Vec<Delta> = vec![];
        match kind {
            "turn.started" => {
                close_open(st, "complete", &mut out);
                // activeWorks carries the live execution id so a Stop can be aimed at it
                // (reference: foregroundExecutionId = the runtime command's id; ours is the turn id).
                st.works = vec![json!({"kind": "primaryTurn", "foregroundExecutionId": st.turn, "startedAt": ts})];
                out.push(control("running", true, Value::Null, &st.works));
                let text = d["input"].as_str().map(str::to_string)
                    .or_else(|| d["input"]["text"].as_str().map(str::to_string)).unwrap_or_default();
                if !text.is_empty() && publisher_last_user != Some(text.as_str()) {
                    let rid = st.next;
                    st.next += 1;
                    let mut extra = json!({"kind": "userInput", "origin": "realUser", "text": text});
                    if let Some(i) = st.pending_sources.iter().position(|(t, _)| *t == text) {
                        let (_, src) = st.pending_sources.remove(i);
                        extra["source"] = src;
                    }
                    out.push(Delta::RowAppended { row: base(rid, extra) });
                }
            }
            "message.added" if false => {
                let text = String::new();
                if publisher_last_user != Some(text.as_str()) && st.last_user.as_deref() != Some(&text) {
                    let rid = st.next;
                    st.next += 1;
                    out.push(Delta::RowAppended {
                        row: base(rid, json!({"kind": "userInput", "origin": "realUser", "text": text})),
                    });
                }
                st.last_user = None;
            }
            "text.delta" | "reasoning.delta" => {
                let reasoning = kind == "reasoning.delta";
                let slot = if reasoning { st.open_reasoning } else { st.open_text };
                let rid = match slot {
                    Some(r) => r,
                    None => {
                        let rid = st.next;
                        st.next += 1;
                        let r = if reasoning {
                            base(rid, json!({"kind": "reasoning", "text": "", "state": "streaming"}))
                        } else {
                            base(rid, json!({"kind": "assistantText", "text": "", "state": "streaming"}))
                        };
                        st.open.insert(rid, r.clone());
                        out.push(Delta::RowAppended { row: r });
                        if reasoning {
                            st.open_reasoning = Some(rid);
                        } else {
                            st.open_text = Some(rid);
                        }
                        rid
                    }
                };
                if let Some(r) = st.open.get_mut(&rid) {
                    let cur = r.rest.get("text").and_then(Value::as_str).unwrap_or("").to_string();
                    r.rest.insert("text".into(), json!(format!("{cur}{}", d["delta"].as_str().unwrap_or(""))));
                }
                out.push(Delta::RowDelta {
                    row_id: rid,
                    path: StreamPath::Text,
                    append: d["delta"].as_str().unwrap_or("").into(),
                });
            }
            "tool.call" => {
                close_open(st, "complete", &mut out);
                let call = d["toolCallId"].as_str().unwrap_or("").to_string();
                let rid = st.next;
                st.next += 1;
                let r = base(rid, json!({"kind": "toolCall", "toolCallId": call, "toolName": d["toolName"],
                    "status": "running", "inputText": d["input"].to_string()}));
                st.tools.insert(call, r.clone());
                out.push(Delta::RowAppended { row: r });
            }
            "tool.started" | "tool.result" => {
                let call = d["toolCallId"].as_str().unwrap_or("").to_string();
                if let Some(r) = st.tools.get_mut(&call) {
                    if kind == "tool.result" {
                        let failed = d["result"]["success"] == false;
                        r.rest.insert("status".into(), json!(if failed { "error" } else { "success" }));
                        if failed {
                            r.rest.insert("error".into(), json!({"code": "tool.failed", "message": d["result"]["content"].as_str().unwrap_or("tool failed")}));
                        }
                        r.rest.insert("output".into(), json!({"text": d["result"]["content"].as_str().unwrap_or("")}));
                    } else {
                        r.rest.insert("status".into(), json!("running"));
                    }
                    out.push(Delta::RowUpserted { row: r.clone() });
                }
            }
            "permission.requested" | "userInput.requested" => {
                let perm = kind == "permission.requested";
                let rid = d["requestId"].clone();
                let payload = if perm {
                    let opts: Vec<Value> = if let Some(a) = d["options"].as_array() {
                        a.iter().map(|o| json!({"optionId": o["optionId"], "label": o["name"], "kind":
                            match o["kind"].as_str() { Some("allow_once") => "allowOnce", Some("allow_always") => "allowAlways", _ => "deny" }})).collect()
                    } else {
                        vec![json!({"optionId": "allow_once", "label": "Allow once", "kind": "allowOnce"}),
                             json!({"optionId": "allow_session", "label": "Always allow in this session", "kind": "allowAlways"}),
                             json!({"optionId": "deny", "label": "Deny", "kind": "deny"})]
                    };
                    // `detail`: the tool input when the engine sends one, else its human detail string.
                    // `reason` is "title: detail" (engine convention); readers use it only when `summary` is absent.
                    let title = d["title"].as_str().unwrap_or("");
                    let reason = match d["detail"].as_str() {
                        Some(x) if !x.is_empty() => format!("{title}: {x}"),
                        _ => title.to_string(),
                    };
                    let detail = if d["input"].is_null() { d["detail"].clone() } else { d["input"].clone() };
                    let mut pl = json!({"kind": "permission", "toolCallId": d["toolCallId"], "toolName": d["toolName"],
                        "summary": d["reason"].as_str().or(d["title"].as_str()).unwrap_or(""), "detail": detail,
                        "riskLevel": d["riskLevel"].as_str().unwrap_or("medium"), "reason": reason, "options": opts});
                    // The engine's approval-preview `display` rides the permission event
                    // (engine.rs); forward it untouched so the pane can render the rich
                    // confirmation card (the CLI wire does the same, wire.rs).
                    if let Some(disp) = d.get("display").filter(|x| !x.is_null()) {
                        pl["display"] = disp.clone();
                    }
                    pl
                } else {
                    json!({"kind": "userInput", "prompt": d["prompt"].as_str().unwrap_or(""), "freeText": true})
                };
                let anchor = d["toolCallId"].as_str().and_then(|c| st.tools.get(c)).map(|r| json!(r.row_id)).unwrap_or(Value::Null);
                st.pending.push(json!({"interactionId": rid, "kind": if perm {"permission"} else {"userInput"},
                    "anchorRowId": anchor, "createdAt": ts, "payload": payload}));
                out.push(patch("pendingInteractions", Value::Array(st.pending.clone())));
            }
            "permission.resolved" | "userInput.resolved" => {
                st.pending.retain(|p| p["interactionId"] != d["requestId"]);
                out.push(patch("pendingInteractions", Value::Array(st.pending.clone())));
            }
            "model.error" => {
                out.push(control("running", true, json!({"kind": d["kind"], "message": d["message"]}), &st.works));
            }
            "turn.completed" | "turn.interrupted" | "turn.error" => {
                close_open(st, if kind == "turn.interrupted" { "interrupted" } else { "complete" }, &mut out);
                // engine-shaped events carry `error` as a string, CLI-wire ones as {message}
                let err_msg = d["error"].as_str().or_else(|| d["error"]["message"].as_str()).unwrap_or("").to_string();
                let (phase, err) = match kind {
                    "turn.interrupted" => ("completedInterrupted", Value::Null),
                    "turn.error" => ("error", json!({"message": if err_msg.is_empty() { Value::Null } else { json!(err_msg) }})),
                    _ => ("completedSuccess", Value::Null),
                };
                if kind == "turn.error" && !err_msg.is_empty() {
                    // a visible row, so a failed turn (e.g. no model configured) is never silent in the transcript
                    let rid = st.next;
                    st.next += 1;
                    out.push(Delta::RowAppended { row: base(rid, json!({"kind": "assistantText", "text": format!("\u{26a0}\u{fe0f} {err_msg}"), "state": "complete"})) });
                }
                st.works = vec![];
                out.push(control(phase, false, err, &st.works));
            }
            "title.updated" => {
                out.push(patch("meta", json!({"title": d["title"], "titleSource": "generated"})));
            }
            "queue.updated" => {
                out.push(patch("queue", json!({"items": [], "autoDrain": true, "length": d["length"]})));
            }
            _ => {}
        }
        if out.is_empty() {
            None
        } else {
            Some((sid, vec![out]))
        }
    }

    /// Map a `session/telemetry` fact. Only `hookInvocation` becomes a conversation row;
    /// `model.request.status` stays a host push (it is not part of the conversation projection).
    pub fn map_fact(&self, sid: &str, fact: &Value, publisher_next_row: u64) -> Option<Vec<Vec<Delta>>> {
        if fact["kind"] != "hookInvocation" {
            return None;
        }
        let name = fact["hookEventName"].as_str()?;
        let lane = match name {
            "PreToolUse" => "toolBefore",
            "PostToolUse" | "PostToolUseFailure" => "toolAfter",
            "SessionStart" | "UserPromptSubmit" | "PermissionRequest" | "Stop" => "assistantWork",
            _ => return None,
        };
        let mut g = crate::lock_recover(&self.s);
        let st = g.entry(sid.to_string()).or_default();
        if st.next < publisher_next_row {
            st.next = publisher_next_row;
        }
        let rid = st.next;
        st.next += 1;
        let mut o = json!({"rowId": rid, "entityId": format!("e{rid}"), "turnId": if st.turn.is_empty() { "t0" } else { st.turn.as_str() },
            "createdAt": fact["startedAt"], "createdAtSeq": rid, "kind": "hookInvocation",
            "hookInvocationId": fact["hookInvocationId"], "hookEventName": name, "hookCount": 1,
            "state": fact["state"], "startedAt": fact["startedAt"], "endedAt": fact["endedAt"],
            "durationMs": fact["durationMs"], "lane": lane, "executions": []});
        if let Some(a) = fact["anchorToolCallId"].as_str() {
            o["anchorToolCallId"] = json!(a);
        }
        Some(vec![vec![Delta::RowAppended { row: row(o) }]])
    }

    /// Engine `projection.backgroundJobs` -> v4 `backgroundWorks` state patch.
    pub fn background_patch(&self, sid: &str, jobs: &Value) -> Option<Vec<Vec<Delta>>> {
        let list: Vec<Value> = jobs
            .as_array()?
            .iter()
            .filter_map(|j| {
                let status = match j["status"].as_str()? {
                    "running" => "running",
                    "completed" => "resultPending",
                    "cancelled" | "canceled" => "cancelled",
                    _ => "failed",
                };
                let kind = match j["taskKind"].as_str().unwrap_or("bash") {
                    "subagent" => "subagent",
                    "workflow" => "workflow",
                    _ => "bash",
                };
                let mut w = json!({"workId": j["taskId"], "kind": kind,
                    "title": j["description"].as_str().or(j["command"].as_str()).unwrap_or(""),
                    "status": status, "startedAt": j["startedAt"], "cancellable": j["cancellable"] == true && status == "running",
                    "anchorRowId": Value::Null});
                if let Some(e) = j.get("endedAt").filter(|v| v.is_number()) {
                    w["endedAt"] = e.clone();
                }
                Some(w)
            })
            .collect();
        let mut g = crate::lock_recover(&self.s);
        let st = g.entry(sid.to_string()).or_default();
        if st.bg == list {
            return None;
        }
        st.bg = list.clone();
        Some(vec![vec![patch("backgroundWorks", Value::Array(list))]])
    }

    /// Forget a closed session's bookkeeping.
    pub fn forget(&self, sid: &str) {
        crate::lock_recover(&self.s).remove(sid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(t: &str, seq: u64, p: Value) -> Value {
        json!({"sessionId": "s1", "event": {"seq": seq, "timestamp": 5, "type": t, "payload": p}})
    }
    fn run(b: &V4Bridge, v: Value) -> Vec<Delta> {
        b.map(&v, 1, None).map(|x| x.1.into_iter().flatten().collect()).unwrap_or_default()
    }
    fn delta(t: &str) -> Value {
        json!({"kind": "text_delta", "delta": t, "done": false})
    }
    #[test]
    fn streams_text_into_one_row() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        let a = run(&b, ev("model.streaming", 2, delta("he")));
        assert!(matches!(a[0], Delta::RowAppended { .. }) && matches!(a[1], Delta::RowDelta { row_id: 2, .. }));
        let c = run(&b, ev("model.streaming", 3, delta("llo")));
        assert_eq!(c.len(), 1);
    }
    #[test]
    fn tool_lifecycle_and_interaction() {
        let b = V4Bridge::new();
        run(&b, ev("model.streaming", 1, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "write", "input": {"a": 1}})));
        let r = run(&b, ev("tool.updated", 2, json!({"kind": "result", "toolCallId": "c1", "result": {"success": false, "content": "boom"}})));
        match &r[0] {
            Delta::RowUpserted { row } => {
                assert_eq!(row.rest["status"], "error");
                assert_eq!(row.rest["output"]["text"], "boom");
            }
            x => panic!("{x:?}"),
        }
        let p = run(&b, ev("permission.requested", 3, json!({"requestId": "perm-1", "toolName": "write"})));
        assert_eq!(p.len(), 1);
        // the engine's approval-preview display reaches the pane payload untouched
        let disp = json!({"title": "Write file", "diff": {"path": "/w/a.txt"}});
        let p2 = run(&b, ev("permission.requested", 4, json!({"requestId": "perm-2", "toolName": "write", "display": disp})));
        let p2_pending = match &p2[0] { Delta::StateUpdated { patch } => patch["pendingInteractions"].clone(), x => panic!("{x:?}") };
        assert_eq!(p2_pending[1]["payload"]["display"], disp);
        let p3 = run(&b, ev("permission.requested", 5, json!({"requestId": "perm-3", "toolName": "write", "display": Value::Null})));
        let p3_pending = match &p3[0] { Delta::StateUpdated { patch } => patch["pendingInteractions"].clone(), x => panic!("{x:?}") };
        assert!(p3_pending[2]["payload"].get("display").is_none());
        run(&b, ev("permission.resolved", 6, json!({"requestId": "perm-2"})));
        run(&b, ev("permission.resolved", 7, json!({"requestId": "perm-3"})));
        let q = run(&b, ev("permission.resolved", 4, json!({"requestId": "perm-1"})));
        assert!(matches!(&q[0], Delta::StateUpdated { patch } if patch["pendingInteractions"] == json!([])));
        let e = run(&b, ev("turn.completed", 5, json!({})));
        assert!(matches!(&e[0], Delta::StateUpdated { patch } if patch["control"]["phase"] == "completedSuccess"));
    }
    #[test]
    fn running_control_carries_active_works_and_stop_flips_phase() {
        let b = V4Bridge::new();
        // wire-shaped turn.started (turnId on the envelope, as wire.rs emits it)
        let v = json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 5, "turnId": "turn-1", "type": "turn.started", "payload": {"input": "hi"}}});
        let d = run(&b, v);
        let works = d.iter().find_map(|x| match x {
            Delta::StateUpdated { patch } if patch["control"]["phase"] == "running" => Some(patch["control"]["activeWorks"].clone()),
            _ => None,
        });
        assert_eq!(works.as_ref().and_then(|w| w[0].get("foregroundExecutionId").cloned()), Some(json!("turn-1")), "{works:?}");
        // a stop lands as turn.completed with resultType "cancelled": phase must leave "running"
        let e = run(&b, ev("turn.completed", 2, json!({"resultType": "cancelled"})));
        let (phase, works) = e.iter().find_map(|x| match x {
            Delta::StateUpdated { patch } if patch["control"].is_object() => Some((patch["control"]["phase"].clone(), patch["control"]["activeWorks"].clone())),
            _ => None,
        }).expect("control delta");
        assert_eq!(phase, json!("completedInterrupted"));
        assert_eq!(works, json!([]));
        // plain completion still maps to completedSuccess
        let b2 = V4Bridge::new();
        run(&b2, json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 5, "turnId": "turn-9", "type": "turn.started", "payload": {"input": "hi"}}}));
        let e2 = run(&b2, ev("turn.completed", 2, json!({"resultType": "success"})));
        assert!(e2.iter().any(|x| matches!(x, Delta::StateUpdated { patch } if patch["control"]["phase"] == "completedSuccess")));
    }
    #[test]
    fn skips_echo_of_v4_send_text() {
        let b = V4Bridge::new();
        let v = ev("turn.started", 1, json!({"input": "hi"}));
        assert_eq!(b.map(&v, 2, Some("hi")).unwrap().1[0].len(), 1);
        assert_eq!(b.map(&v, 2, Some("other")).unwrap().1[0].len(), 2);
    }
    #[test]
    fn hook_fact_and_background_patch() {
        let b = V4Bridge::new();
        let f = json!({"kind": "hookInvocation", "hookInvocationId": "h1", "hookEventName": "PreToolUse", "state": "completed", "startedAt": 1, "endedAt": 2, "durationMs": 1, "anchorToolCallId": "c1"});
        let d = b.map_fact("s1", &f, 3).unwrap();
        assert!(matches!(&d[0][0], Delta::RowAppended { row } if row.row_id == 3 && row.rest["lane"] == "toolBefore"));
        assert!(b.map_fact("s1", &json!({"kind": "model.request.status"}), 1).is_none());
        let jobs = json!([{"taskId": "b1", "taskKind": "bash", "command": "sleep", "status": "running", "cancellable": true, "startedAt": 5}]);
        let p = b.background_patch("s1", &jobs).unwrap();
        assert!(matches!(&p[0][0], Delta::StateUpdated { patch } if patch["backgroundWorks"][0]["workId"] == "b1" && patch["backgroundWorks"][0]["status"] == "running"));
        assert!(b.background_patch("s1", &jobs).is_none());
    }
    #[test]
    fn row_ids_follow_publisher() {
        let b = V4Bridge::new();
        let r = b.map(&ev("model.streaming", 1, delta("x")), 7, None).unwrap();
        assert!(matches!(&r.1[0][0], Delta::RowAppended { row } if row.row_id == 7));
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    fn ev(t: &str, seq: u64, p: Value) -> Value {
        json!({"sessionId": "s1", "event": {"seq": seq, "timestamp": 5, "type": t, "payload": p}})
    }
    fn appended_source(d: &[Delta]) -> Option<Value> {
        d.iter().find_map(|x| match x {
            Delta::RowAppended { row } if row.kind == crate::frame::RowKind::UserInput => {
                row.rest.get("source").cloned().map(Some)
            }
            _ => None,
        }).flatten()
    }
    #[test]
    fn source_attaches_once_by_text() {
        let b = V4Bridge::new();
        b.note_input_source("s1", "hi", json!({"kind": "genUi", "path": "/p"}));
        let d = b.map(&ev("turn.started", 1, json!({"input": "hi"})), 1, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), Some(json!({"kind": "genUi", "path": "/p"})));
        // consumed: a later same-text turn gets no source
        let d = b.map(&ev("turn.started", 2, json!({"input": "hi"})), 3, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), None);
    }
    #[test]
    fn source_waits_for_matching_text() {
        let b = V4Bridge::new();
        b.note_input_source("s1", "queued prompt", json!({"kind": "pluginUi", "pluginId": "p1", "toolCallId": "t1"}));
        let d = b.map(&ev("turn.started", 1, json!({"input": "other"})), 1, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), None);
        let d = b.map(&ev("turn.started", 2, json!({"input": "queued prompt"})), 3, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), Some(json!({"kind": "pluginUi", "pluginId": "p1", "toolCallId": "t1"})));
    }
    #[test]
    fn dropped_source_never_attaches() {
        let b = V4Bridge::new();
        b.note_input_source("s1", "hi", json!({"kind": "genUi", "path": "/p"}));
        b.drop_input_source("s1", "hi");
        let d = b.map(&ev("turn.started", 1, json!({"input": "hi"})), 1, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), None);
    }
}
