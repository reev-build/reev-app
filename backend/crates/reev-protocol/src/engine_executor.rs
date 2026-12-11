//! v4 command executor that drives the engine through the `zcode-session` host service.
//! `sendText` starts (or queues) a turn, `stop` interrupts it, `resolveInteraction` answers a
//! pending permission / userInput request. Rows and state arrive through [`crate::v4_bridge`].
use crate::command::{CommandEnvelope, CommandType};
use crate::publisher::{CommandExecutor, ConversationPublisher, ExecResult};
use crate::services::ServiceRegistry;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

pub struct EngineExecutor {
    pub services: ServiceRegistry,
    /// Late-bound by `Hub::new` (the bridge is built after the config's executor).
    pub bridge: Mutex<Option<Arc<crate::v4_bridge::V4Bridge>>>,
}

/// The one line a send leaves in logcat. After a swallowed follow-up the question is whether the engine took
/// the input as a new turn or queued it, and which id the ACK handed the shell back - `delivery=queue` with an
/// `inputId` of a queue item is a very different bug from `delivery=startNow` with a turn id.
fn send_ack_line(result: &str, delivery: Option<&str>, input_id: Option<&str>) -> String {
    format!(
        "REEV_V4_ACK cmd=sendMessage result={result} delivery={} inputId={}",
        delivery.unwrap_or("-"),
        input_id.filter(|i| !i.is_empty()).unwrap_or("-"),
    )
}

/// One line per engine call a model pick makes. `switchModelConfig` goes through `raw`, not `call_res`, so a
/// release build left no marker at all when the engine refused a pick and the pill reverted; the refusal text is
/// the engine's own and only it knows why. Same shape as the ack markers so one logcat filter finds both.
fn switch_call_line(cmd: &str, result: &str, code: Option<&str>, message: Option<&str>) -> String {
    format!(
        "REEV_V4_SWITCH cmd={cmd} result={result} code={} message={}",
        code.filter(|c| !c.is_empty()).unwrap_or("-"),
        message.filter(|m| !m.is_empty()).unwrap_or("-"),
    )
}

impl EngineExecutor {
    /// `raw` plus one `REEV_V4_SWITCH` line per call: the verdict, and on failure the code and the engine's message.
    fn raw_logged(&self, cmd: &str, params: Value) -> Result<Value, (String, String)> {
        let r = self.raw(cmd, params);
        match &r {
            Ok(_) => log::info!("{}", switch_call_line(cmd, "ok", None, None)),
            Err((c, m)) => log::info!("{}", switch_call_line(cmd, "err", Some(c), Some(m))),
        }
        r
    }
    fn raw(&self, cmd: &str, params: Value) -> Result<Value, (String, String)> {
        match self.services.dispatch(&format!("host/zcode-session/{cmd}"), params) {
            Some(r) => r,
            None => Err(("fault.command.notImplemented".into(), format!("host command {cmd} unavailable"))),
        }
    }
    /// Pass the engine result through: queue ids, retry/edit dispositions.
    fn call_res(&self, cmd: &str, params: Value) -> ExecResult {
        match self.raw(cmd, params) {
            Ok(v) => {
                if v.get("disposition").and_then(Value::as_str) == Some("blocked") {
                    let rc = v.get("reasonCode").and_then(Value::as_str).unwrap_or("blocked");
                    log::info!("REEV_V4_ACK cmd={cmd} result=blocked reasonCode={rc}"); // logcat marker: why a send is rejected
                    let mut r = Self::fail(&format!("fault.command.blocked.{rc}"), "command blocked by engine state");
                    r.result = Some(v);
                    return r;
                }
                log::info!("REEV_V4_ACK cmd={cmd} result=accepted"); // logcat marker
                let mut r = ExecResult::accepted(vec![]);
                if v.is_object() && !v.as_object().unwrap().is_empty() {
                    r.result = Some(v);
                }
                r
            }
            Err((c, m)) => {
                log::info!("REEV_V4_ACK cmd={cmd} result=err code={c}"); // logcat marker
                Self::fail(&c, &m)
            }
        }
    }
    /// sessionId + the listed payload keys, forwarded as-is.
    fn with(env: &CommandEnvelope, sid: &str, keys: &[&str]) -> Value {
        let mut p = json!({"sessionId": sid});
        for k in keys {
            if let Some(v) = env.payload.get(*k) {
                p[*k] = v.clone();
            }
        }
        p
    }
    fn fail(code: &str, msg: &str) -> ExecResult {
        let mut r = ExecResult::failed(code);
        r.message = Some(msg.to_string());
        r
    }
    fn call(&self, cmd: &str, params: Value) -> ExecResult {
        match self.raw(cmd, params) {
            Ok(_) => ExecResult::accepted(vec![]),
            Err((code, msg)) => Self::fail(&code, &msg),
        }
    }
    /// `stop` with the reference late-Stop guard (runtime-command-queue.ts
    /// stopActiveForegroundExecution): an expectedForegroundExecutionId that no longer
    /// matches the live foreground execution is a noop, never a kill of whatever happens
    /// to be running now. No expected id (older shells) stops unconditionally.
    fn stop_session(&self, sid: &str, session: &ConversationPublisher, env: &CommandEnvelope) -> ExecResult {
        let works = session.snapshot().state.get("control").and_then(|c| c.get("activeWorks")).and_then(Value::as_array);
        let live: Vec<String> = works
            .map(|a| a.iter().filter_map(|w| w.get("foregroundExecutionId").and_then(Value::as_str)).filter(|id| !id.is_empty()).map(str::to_string).collect())
            .unwrap_or_default();
        if let Some(expected) = Self::str_of(env, "expectedForegroundExecutionId") {
            if !live.iter().any(|id| id == expected) {
                log::info!("REEV_V4_ACK cmd=stop result=noop reason=foregroundExecutionMismatch"); // logcat marker
                let mut r = ExecResult::accepted(vec![]);
                r.status = crate::command::AckStatus::Noop;
                r.result = Some(json!({"type": "stop", "stopped": false, "reason": "foregroundExecutionMismatch", "activeForegroundExecutionIds": live}));
                return r;
            }
        }
        // Reference runtime-command-queue.ts stopActiveForegroundExecution: stop is an instant
        // abort-signal flip, never a wait on the turn. Mirror that on the wire: the engine stop
        // runs on its own thread so a stalled engine/kill path can never hold the v4 ACK — the
        // hub executes commands inline while holding its state lock, and on device this path
        // once stalled mid-dispatch with a Bash tool sleeping: no ACK, 15 s client timeout.
        // The engine stores the cancel flag before touching tool teardown, so the running tool
        // is killed even when a later step wedges; this thread alone absorbs any wedge.
        let services = self.services.clone();
        let stop_sid = sid.to_string();
        log::info!("REEV_V4_ACK cmd=stop result=dispatched"); // logcat marker
        let spawned = std::thread::Builder::new().name(format!("v4-stop-{stop_sid}")).spawn(move || {
            match services.dispatch("host/zcode-session/stopSession", json!({"sessionId": stop_sid})) {
                Some(Ok(_)) => log::info!("REEV_V4_ACK cmd=stop result=accepted"), // logcat marker
                Some(Err((c, _))) => log::info!("REEV_V4_ACK cmd=stop result=err code={c}"), // logcat marker
                None => log::info!("REEV_V4_ACK cmd=stop result=err code=fault.command.notImplemented"), // logcat marker
            }
        });
        if let Err(e) = spawned {
            log::info!("REEV_V4_ACK cmd=stop result=err code=fault.command.executionFailed"); // logcat marker
            return Self::fail("fault.command.executionFailed", &format!("stop dispatch failed: {e}"));
        }
        // Reference truth for the ack: an active (not yet aborted) foreground execution is
        // stopped, anything else is idle. live comes from the publisher snapshot above.
        let mut r = ExecResult::accepted(vec![]);
        r.result = Some(json!({"type": "stop", "stopped": !live.is_empty()}));
        r
    }
    fn str_of<'a>(env: &'a CommandEnvelope, k: &str) -> Option<&'a str> {
        env.payload.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
    }

    /// Original `applyHeldQueueDisposition`: completed + queue>0 + autoDrain=false is a held
    /// choice; the input needs `heldQueueDisposition` and a still-matching expected id list.
    fn admit_held_queue(&self, sid: &str, env: &CommandEnvelope) -> Result<(), ExecResult> {
        let q = match self.raw("queueList", json!({"sessionId": sid})) {
            Ok(q) => q,
            Err(_) => return Ok(()),
        };
        let items: Vec<String> = q["items"].as_array().map(|a| a.iter().filter_map(|i| i["queueItemId"].as_str().map(String::from)).collect()).unwrap_or_default();
        let held = q["running"] != true && !items.is_empty() && q["autoDrain"] == false;
        if !held {
            return Ok(());
        }
        let disp = env.payload.get("heldQueueDisposition").and_then(Value::as_str);
        let Some(disp) = disp else {
            return Err(Self::fail("heldQueueDispositionRequired", "held queue requires heldQueueDisposition (clearQueueAndSend | keepQueueAndSend)"));
        };
        if let Some(exp) = env.payload.get("expectedHeldQueueItemIds").and_then(Value::as_array) {
            let exp: Vec<&str> = exp.iter().filter_map(Value::as_str).collect();
            let uniq: std::collections::HashSet<&str> = exp.iter().copied().collect();
            let same = uniq.len() == exp.len() && exp.len() == items.len() && exp.iter().all(|e| items.iter().any(|i| i == e));
            if !same {
                return Err(Self::fail("guard.heldQueueConfirmationStale", "paused queue changed after send confirmation opened"));
            }
        }
        if disp == "clearQueueAndSend" {
            for id in &items {
                let _ = self.raw("deleteQueueItem", json!({"sessionId": sid, "queueItemId": id}));
            }
        }
        Ok(())
    }

    /// Submitted model selection / mode / plan flag are pinned on the session before the input.
    fn apply_submission_state(&self, sid: &str, env: &CommandEnvelope) -> Result<(), ExecResult> {
        let pl = &env.payload;
        if let Some(sel) = pl.get("modelSelection").filter(|v| v.is_object()) {
            self.raw("setModel", json!({"sessionId": sid, "modelSelection": sel})).map_err(|(c, m)| Self::fail(&c, &m))?;
            // The level a message was sent with is the session's level from here on. setModel carries
            // it only inside the selection, and the request path reads the session's own level first,
            // so without this the pick died with the message it came with.
            if let Some(l) = pl.pointer("/modelSelection/options/reasoningLevel").and_then(Value::as_str).filter(|l| !l.is_empty()) {
                self.raw("setThoughtLevel", json!({"sessionId": sid, "thoughtLevel": l})).map_err(|(c, m)| Self::fail(&c, &m))?;
            }
        }
        if let Some(m) = pl.get("mode").and_then(Value::as_str) {
            self.raw("setMode", json!({"sessionId": sid, "mode": m})).map_err(|(c, m)| Self::fail(&c, &m))?;
        }
        if let Some(b) = pl.get("planEnabled").and_then(Value::as_bool) {
            self.raw("setPlanEnabled", json!({"sessionId": sid, "planEnabled": b})).map_err(|(c, m)| Self::fail(&c, &m))?;
        }
        Ok(())
    }

    /// `sendText`: admission, requested delivery and the `inputAccepted` result.
    fn send_text(&self, sid: &str, env: &CommandEnvelope) -> ExecResult {
        let text = env.payload.get("text").and_then(Value::as_str).unwrap_or("");
        let has_att = env.payload.get("attachments").and_then(Value::as_array).map_or(false, |a| !a.is_empty());
        if text.trim().is_empty() && !has_att {
            return Self::fail("proto.invalidPayload", "deferred input rejected: empty_input");
        }
        // UI-owned built-in slash commands resolve to a client action; they never reach the engine.
        if let Some(action) = crate::client_action::client_action_for_slash(text, sid) {
            let mut r = ExecResult::accepted(vec![]);
            r.result = Some(json!({"type": "clientAction", "action": action}));
            return r;
        }
        if let Err(r) = self.admit_held_queue(sid, env) {
            return r;
        }
        if let Err(r) = self.apply_submission_state(sid, env) {
            return r;
        }
        let want = env.payload.get("requestedDelivery").and_then(Value::as_str);
        // Hand a validated payload.source to the bridge BEFORE dispatching: the engine emits
        // turn.started synchronously inside sendMessage, and the userInput row is built there.
        let noted = env.payload.get("source").and_then(|src| {
            self.bridge
                .lock()
                .unwrap()
                .as_ref()
                .map(|b| {
                    b.note_input_source(sid, text, src.clone());
                    src.clone()
                })
        });
        // v4 `inputOrigin` is a display label on a bot-group result (the ported fallback at
        // bots_service/task_stream.rs:1446), not a routing or security input, so the client's own value is
        // trusted as sent. The reference overwrites it from the connection mode because it has a
        // web-remote-replayable client whose payload cannot be trusted; we do not have that client, and
        // inventing a connection-mode signal we do not have would be worse than the bug. Only the two
        // reference values are carried; anything else is ignored and says so in logcat.
        let origin = env.payload.get("inputOrigin").and_then(Value::as_str).filter(|o| *o == "desktop" || *o == "mobile");
        if let Some(o) = origin {
            if let Some(b) = crate::lock_recover(&self.bridge).as_ref() {
                b.note_input_origin(sid, text, o);
            }
        } else if let Some(raw) = env.payload.get("inputOrigin") {
            log::info!(target: "REEV", "REEV_V4_ORIGIN ignore value={raw}"); // logcat marker
        }
        let mut params = json!({"sessionId": sid, "text": text});
        // The admitted command id rides the input: the engine echoes it on a queued item as `sourceCommandId`,
        // and the bridge stamps it on the userInput row, so the shell can settle its optimistic row either way.
        params["commandId"] = json!(env.command_id);
        if let Some(b) = crate::lock_recover(&self.bridge).as_ref() {
            b.note_input_command(sid, text, &env.command_id);
        }
        if has_att {
            params["attachments"] = env.payload["attachments"].clone();
        }
        // v4 `requestedDelivery` rides the input into the runtime (startNow | queue | guide). Forwarded as sent:
        // the engine validates it, and folding it into startNow here is what silently turned a guide into a
        // normal send.
        if let Some(d) = want {
            params["requestedDelivery"] = json!(d);
        }
        match self.raw("sendMessage", params) {
            Ok(v) => {
                let queued = v["queued"] == true;
                let mut input_id = v["queueItemId"].as_str().or_else(|| v["turnId"].as_str()).unwrap_or("").to_string();
                let mut delivery = if queued { "queue" } else { "startNow" };
                if queued && want == Some("startNow") {
                    if let Err((c, m)) = self.raw("sendQueuedNow", json!({"sessionId": sid, "queueItemId": input_id})) {
                        return Self::fail(&c, &m);
                    }
                    delivery = "startNow";
                }
                if input_id.is_empty() {
                    input_id = env.command_id.clone();
                }
                log::info!("{}", send_ack_line("accepted", Some(delivery), Some(&input_id))); // logcat marker
                let mut r = ExecResult::accepted(vec![]);
                r.result = Some(json!({"type": "inputAccepted", "delivery": delivery, "inputId": input_id}));
                r
            }
            Err((c, m)) => {
                log::info!("{}", send_ack_line("err", None, None)); // logcat marker
                if noted.is_some() {
                    if let Some(b) = crate::lock_recover(&self.bridge).as_ref() {
                        b.drop_input_source(sid, text);
                    }
                }
                if origin.is_some() {
                    if let Some(b) = crate::lock_recover(&self.bridge).as_ref() {
                        b.drop_input_origin(sid, text);
                    }
                }
                if let Some(b) = crate::lock_recover(&self.bridge).as_ref() {
                    b.drop_input_command(sid, text);
                }
                Self::fail(&c, &m)
            }
        }
    }
    fn switch_mode(&self, sid: &str, env: &CommandEnvelope) -> ExecResult {
        let mode = match Self::str_of(env, "mode") {
            Some("default") | Some("build") => "build",
            Some(m @ ("edit" | "plan" | "yolo" | "guarded" | "twop")) => m,
            other => return Self::fail("proto.invalidPayload", &format!("unsupported mode {:?}", other)),
        };
        self.call("setMode", json!({"sessionId": sid, "mode": mode}))
    }
    fn switch_model(&self, sid: &str, env: &CommandEnvelope) -> ExecResult {
        // `thought` is optional. A model that declares no reasoning levels has no level to send, and
        // requiring one failed the whole command before the model was set, so picking such a model
        // in the composer did nothing at all and said nothing.
        let provider = Self::str_of(env, "provider");
        let model = Self::str_of(env, "model");
        let thought = env.payload.get("thought").and_then(Value::as_str).filter(|t| !t.is_empty());
        // The payload line comes first: when the pick never reaches the engine, this is what says whether the shell
        // sent the fields under the names this handler reads.
        log::info!(
            "REEV_V4_SWITCH stage=payload provider={} model={} thought={}",
            provider.unwrap_or("-"),
            model.unwrap_or("-"),
            thought.unwrap_or("-"),
        );
        let (Some(provider), Some(model)) = (provider, model) else {
            return Self::fail("proto.invalidPayload", "switchModelConfig needs provider and model");
        };
        // The engine reads a selection's provider under `providerId` (the protocol `modelSelection` shape, which is
        // also what `apply_submission_state` sends); `provider` left it empty, so the model gate refused every pick
        // with `unknown provider ""` and the pill reverted.
        if let Err((c, m)) = self.raw_logged("setModel", json!({"sessionId": sid, "model": {"providerId": provider, "modelId": model}})) {
            return Self::fail(&c, &m);
        }
        if let Some(thought) = thought {
            if let Err((c, m)) = self.raw_logged("setThoughtLevel", json!({"sessionId": sid, "thoughtLevel": thought})) {
                return Self::fail(&c, &m);
            }
        } else {
            log::info!("{}", switch_call_line("setThoughtLevel", "skipped", None, None));
        }
        ExecResult::accepted(vec![])
    }
}


/// The fault a rewind that did not apply produces, or None when there is nothing to block on.
///
/// Three shapes come back from `applyFileRewind`: it applied; it had nothing to do (both lists empty,
/// `canApply` not false); and everything else. That last group used to share one code, so a host whose
/// snapshot store never opened was reported as `fault.command.blocked.fileRewindUnsafe` and the app
/// told the user some files were unsafe when nothing had been examined. It has its own code now: a
/// failure to rewind and a rewind that was unsafe are different things to say, and the second one
/// sends the user looking for a file that is fine.
fn rewind_obstacle(v: &Value) -> Option<&'static str> {
    if v["applied"] == true {
        return None;
    }
    let empty = |k: &str| v["preview"][k].as_array().map_or(false, |a| a.is_empty());
    if empty("safeFiles") && empty("unsafeFiles") && v["preview"]["canApply"] != false {
        return None;
    }
    if v["preview"]["canApply"] == false && empty("safeFiles") && empty("unsafeFiles") {
        return Some("fault.command.blocked.fileRewindUnavailable");
    }
    Some("fault.command.blocked.fileRewindUnsafe")
}

#[cfg(test)]
mod rewind_obstacle_tests {
    use super::rewind_obstacle;
    use serde_json::json;

    #[test]
    fn a_rewinder_that_never_opened_is_not_reported_as_unsafe_files() {
        // what ops.rs answers when no FileRewinder is installed
        let unavailable = json!({"applied": false,
            "preview": {"canApply": false, "safeFiles": [], "unsafeFiles": [], "ignoredFiles": []},
            "response": "File rewind was not applied because the file-system adapter is unavailable."});
        // a file that changed under the rewind
        let unsafe_files = json!({"applied": false,
            "preview": {"canApply": false, "safeFiles": [], "unsafeFiles": [{"path": "a.txt"}], "ignoredFiles": []},
            "response": "a.txt changed since the turn"});
        let nothing_to_do = json!({"applied": false,
            "preview": {"canApply": true, "safeFiles": [], "unsafeFiles": [], "ignoredFiles": []}});
        let applied = json!({"applied": true,
            "preview": {"canApply": true, "safeFiles": [{"path": "a.txt"}], "unsafeFiles": [], "ignoredFiles": []}});

        let a = rewind_obstacle(&unavailable);
        let b = rewind_obstacle(&unsafe_files);
        assert_eq!(a, Some("fault.command.blocked.fileRewindUnavailable"), "{a:?}");
        assert_eq!(b, Some("fault.command.blocked.fileRewindUnsafe"), "{b:?}");
        assert_ne!(a, b, "two causes, two codes: the app cannot tell the user which one happened if they share one");
        assert_eq!(rewind_obstacle(&nothing_to_do), None, "a turn with no edits is not an obstacle");
        assert_eq!(rewind_obstacle(&applied), None);
    }
}

/// A conversation row resolved to the transcript message it stands for.
struct RowTarget {
    is_user: bool,
    /// User row: its message. Assistant row: the final assistant message of its turn.
    message_id: String,
    /// Assistant row only: it is the last assistant segment of its turn.
    last_segment: bool,
    /// The row's turn is still streaming or is the live turn.
    live: bool,
    latest_user: bool,
    /// Engine turn id carried by the row (what the edit tools pass to the snapshot store).
    turn_id: Option<String>,
}

impl EngineExecutor {
    /// Original `resolveRowActionTarget` / stable fork resolver: map `{rowId}` to a transcript
    /// message by aligning the publisher's row window with the engine transcript from the tail.
    fn resolve_row(&self, sid: &str, session: &ConversationPublisher, env: &CommandEnvelope) -> Result<RowTarget, ExecResult> {
        use crate::frame::RowKind;
        let unresolved = || Self::fail("fault.command.executionFailed", "target row cannot be resolved to a transcript message");
        let rid = env.payload.pointer("/target/rowId").and_then(Value::as_u64).ok_or_else(|| Self::fail("proto.invalidPayload", "target.rowId required"))?;
        let rows = session.rows();
        let pos = rows.iter().position(|r| r.row_id == rid).ok_or_else(unresolved)?;
        let is_user_row = |r: &crate::frame::Row| r.kind == RowKind::UserInput && r.rest.get("origin").and_then(Value::as_str) == Some("realUser");
        let msgs = match self.raw("readSessionMessages", json!({"sessionId": sid})) {
            Ok(v) => v.get("messages").cloned().unwrap_or(v),
            Err((c, m)) => return Err(Self::fail(&c, &m)),
        };
        let msgs = msgs.as_array().cloned().unwrap_or_default();
        let info = |m: &Value| (m["info"]["id"].as_str().or_else(|| m["info"]["messageId"].as_str()).unwrap_or("").to_string(), m["info"]["role"].as_str().unwrap_or("").to_string(), m["info"]["semantics"]["origin"].as_str() == Some("real_user"));
        let list: Vec<(String, String, bool)> = msgs.iter().map(info).collect();
        let users: Vec<usize> = list.iter().enumerate().filter(|(_, m)| m.1 == "user" && m.2).map(|(i, _)| i).collect();
        let total_w = rows.iter().filter(|r| is_user_row(r)).count();
        let ub = rows[..=pos].iter().filter(|r| is_user_row(r)).count();
        if ub == 0 || total_w > users.len() {
            return Err(unresolved());
        }
        let u_idx = users.len() - total_w + ub - 1;
        let start = users[u_idx];
        let end = users.get(u_idx + 1).copied().unwrap_or(list.len());
        let latest_user = u_idx + 1 == users.len();
        let target = &rows[pos];
        let turn_id = target.rest.get("turnId").and_then(Value::as_str).map(str::to_string);
        if is_user_row(target) {
            return Ok(RowTarget { is_user: true, message_id: list[start].0.clone(), last_segment: false, live: false, latest_user, turn_id });
        }
        let boundary = list[start..end].iter().rev().find(|m| m.1 == "assistant").map(|m| m.0.clone()).ok_or_else(unresolved)?;
        let turn_end = rows[pos + 1..].iter().position(is_user_row).map_or(rows.len(), |k| pos + 1 + k);
        let last_segment = !rows[pos + 1..turn_end].iter().any(|r| r.kind == RowKind::AssistantText);
        let streaming = rows[..turn_end].iter().skip(pos).any(|r| r.rest.get("state").and_then(Value::as_str) == Some("streaming"));
        let running = latest_user && session.snapshot().state["control"]["phase"] == "running";
        Ok(RowTarget { is_user: false, message_id: boundary, last_segment, live: streaming || running, latest_user, turn_id })
    }

    /// `applyFileRewind`: restore the files edited from the target row's turn on.
    fn apply_file_rewind(&self, sid: &str, session: &ConversationPublisher, env: &CommandEnvelope) -> ExecResult {
        let t = match self.resolve_row(sid, session, env) {
            Ok(t) => t,
            Err(r) => return r,
        };
        let Some(turn) = t.turn_id else {
            return Self::fail("fault.command.executionFailed", "target row has no turn id");
        };
        match self.raw("applyFileRewind", json!({"sessionId": sid, "turnId": turn})) {
            Ok(v) => {
                let mut r = ExecResult::accepted(vec![]);
                r.result = Some(json!({"type": "applyFileRewind", "applied": v["applied"], "preview": v["preview"], "response": v["response"]}));
                r
            }
            Err((c, m)) => Self::fail(&c, &m),
        }
    }

    fn rewind_before_edit(&self, sid: &str, session: &ConversationPublisher, env: &CommandEnvelope) -> Option<ExecResult> {
        let t = match self.resolve_row(sid, session, env) {
            Ok(t) => t,
            Err(r) => return Some(r),
        };
        let turn = t.turn_id?;
        match self.raw("applyFileRewind", json!({"sessionId": sid, "turnId": turn})) {
            Ok(v) => match rewind_obstacle(&v) {
                None => None,
                Some(code) => Some(Self::fail(code, v["response"].as_str().unwrap_or("file rewind was not applied"))),
            },
            Err((c, m)) => Some(Self::fail(&c, &m)),
        }
    }

    /// `setHighspeedMetrics`: the target must be a real user row; metrics land on its message.
    fn set_highspeed(&self, sid: &str, session: &ConversationPublisher, env: &CommandEnvelope) -> ExecResult {
        let t = match self.resolve_row(sid, session, env) {
            Ok(t) if t.is_user => t,
            Ok(_) => return Self::fail("fault.command.executionFailed", "setHighspeedMetrics targets a user input row"),
            Err(r) => return r,
        };
        let mut metrics = serde_json::Map::new();
        for k in ["regularTps", "outputTokens", "durationMs", "highspeedTps", "savedDurationMs", "modelDurationMs", "toolDurationMs", "otherDurationMs"] {
            if let Some(v) = env.payload.get(k) {
                metrics.insert(k.to_string(), v.clone());
            }
        }
        self.call("setHighspeedMetrics", json!({"sessionId": sid, "target": {"messageId": t.message_id.clone(), "entityId": t.message_id}, "metrics": Value::Object(metrics)}))
    }

    /// `forkAssistant`: stable resolver, then a conversation-only fork at the turn boundary.
    fn fork_assistant(&self, sid: &str, session: &ConversationPublisher, env: &CommandEnvelope) -> ExecResult {
        let t = match self.resolve_row(sid, session, env) {
            Ok(t) => t,
            Err(r) => return r,
        };
        if t.is_user {
            return Self::fail("guard.forkAssistantOnly", "forkAssistant targets an assistant row");
        }
        if t.live {
            return Self::fail("guard.forkTargetNotStable", "target turn is still running");
        }
        if !t.last_segment {
            return Self::fail("fault.command.executionFailed", "forkAssistant target is not the last assistant segment of its turn");
        }
        let mut p = json!({"sessionId": sid, "target": {"kind": "message", "messageId": t.message_id}});
        if let Some(rev) = env.base_revision {
            let _ = rev; // engine revisions are not the v4 log revisions; the CAS runs in the inbox
        }
        match self.raw("forkSession", p.take()) {
            Ok(v) => {
                let Some(child) = v["forkedSessionId"].as_str() else {
                    return Self::fail("fault.command.executionFailed", "fork returned no session id");
                };
                let mut r = ExecResult::accepted(vec![]);
                r.result = Some(json!({"type": "forkAssistant", "sessionId": child}));
                r
            }
            Err((c, m)) => Self::fail(&c, &m),
        }
    }

    /// Replace a `{rowId,entityId}` target by the transcript message id the engine understands.
    fn message_params(&self, sid: &str, session: &ConversationPublisher, env: &CommandEnvelope, keys: &[&str], latest_only: bool) -> Result<Value, ExecResult> {
        let t = self.resolve_row(sid, session, env)?;
        if latest_only && !(t.is_user && t.latest_user) {
            return Err(Self::fail("guard.latestQueryEditOnly", "only the latest user query can be edited"));
        }
        let mut p = Self::with(env, sid, keys);
        p["target"] = json!({"messageId": t.message_id.clone(), "entityId": t.message_id});
        Ok(p)
    }
}

/// Digest of the current workspace hook bundle: sha256 over the sorted declaration digests.
pub fn hook_bundle_digest(hooks: &[Value]) -> String {
    use sha2::{Digest, Sha256};
    let mut d: Vec<&str> = hooks.iter().filter_map(|h| h["hookDeclarationDigest"].as_str()).collect();
    d.sort_unstable();
    Sha256::digest(d.join("\n").as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// UTC ISO-8601 with milliseconds from epoch millis (civil-from-days).
fn iso_millis(ms: u64) -> String {
    let (days, rem) = ((ms / 86_400_000) as i64, ms % 86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3_600_000, rem / 60_000 % 60, rem / 1000 % 60, rem % 1000)
}

impl EngineExecutor {
    /// The four workspace-hook review commands (`interaction-background.ts`). This host has no
    /// review-flow runtime (no pending-interaction registry, deadlines or supersede), so they run
    /// stateless against the CURRENT workspace hook bundle: `reviewItemId` is the
    /// `hookDeclarationDigest`, `bundleDigest` is [`hook_bundle_digest`], `workspaceIdentity` the
    /// session workspace identity. Reason codes are the original `workspace_hooks_*` ones.
    fn workspace_hook(&self, sid: &str, env: &CommandEnvelope) -> ExecResult {
        const MISMATCH: &str = "workspace_hooks_snapshot_mismatch";
        let rej = |c: &str| Self::fail(c, &format!("Workspace Hook review command rejected: {c}"));
        let p = &env.payload;
        if p["sessionId"].as_str() != Some(sid) {
            return rej(MISMATCH);
        }
        if env.kind == CommandType::ToggleWorkspaceHookReviewItem {
            // Needs the workspace hook config writer, which this host does not have.
            return rej("workspace_hooks_require_trust_capable_host");
        }
        let read = match self.raw("readSession", json!({"sessionId": sid})) {
            Ok(v) => v,
            Err(_) => return rej(MISMATCH),
        };
        let Some(ws) = read.pointer("/session/workspace/workspacePath").and_then(Value::as_str).filter(|w| !w.is_empty()) else {
            return rej(MISMATCH);
        };
        let ident = read
            .pointer("/session/workspace/workspaceIdentity")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .unwrap_or(ws);
        let call = |ch: &str, params: Value| match self.services.dispatch(&format!("host/hooks/{ch}"), params) {
            Some(r) => r,
            None => Err(("fault.command.notImplemented".into(), format!("hooks.{ch} unavailable"))),
        };
        let hooks = match call("workspaceStatus", json!({"workspacePath": ws})) {
            Ok(v) => v["hooks"].as_array().cloned().unwrap_or_default(),
            Err(_) => return rej("workspace_hooks_require_trust_capable_host"),
        };
        if p["workspaceIdentity"].as_str().map(str::trim) != Some(ident) || p["bundleDigest"].as_str() != Some(hook_bundle_digest(&hooks).as_str()) {
            return rej(MISMATCH);
        }
        if hooks.iter().any(|h| h["trustState"] == "storeInvalid") {
            return rej("workspace_hooks_trust_store_corrupt");
        }
        let known = |d: &str| hooks.iter().any(|h| h["hookDeclarationDigest"] == d);
        let ids = |key: &str| -> Option<Vec<String>> {
            let a = p.get(key)?.as_array()?;
            let v: Vec<String> = a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            let mut u = v.clone();
            u.sort();
            u.dedup();
            (v.len() == a.len() && !v.is_empty() && u.len() == v.len()).then_some(v)
        };
        match env.kind {
            CommandType::RequestWorkspaceHookReview => ExecResult::accepted(vec![]),
            CommandType::RespondWorkspaceHookReview => {
                if p.pointer("/decision/action").and_then(Value::as_str) != Some("trust_selected") {
                    return Self::fail("proto.invalidPayload", "decision.action must be trust_selected");
                }
                let Some(items) = p.pointer("/decision/reviewItemIds").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).filter(|v| !v.is_empty()) else {
                    return Self::fail("proto.invalidPayload", "decision.reviewItemIds required");
                };
                if items.iter().any(|d| !known(d)) {
                    return rej(MISMATCH);
                }
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                for d in &items {
                    if let Err((c, m)) = call("trust", json!({"workspacePath": ws, "hookDeclarationDigest": d, "grantedAt": iso_millis(now)})) {
                        let _ = c;
                        return Self::fail("workspace_hooks_trust_store_corrupt", &m);
                    }
                }
                ExecResult::accepted(vec![])
            }
            CommandType::RevokeWorkspaceHookTrust => {
                let Some(digests) = ids("hookDeclarationDigests").or_else(|| ids("reviewItemIds")) else {
                    return rej(MISMATCH);
                };
                if digests.iter().any(|d| !known(d)) {
                    return rej(MISMATCH);
                }
                for d in &digests {
                    if let Err((_, m)) = call("revokeTrust", json!({"workspacePath": ws, "hookDeclarationDigest": d})) {
                        return Self::fail("workspace_hooks_trust_store_corrupt", &m);
                    }
                }
                ExecResult::accepted(vec![])
            }
            _ => rej(MISMATCH),
        }
    }
}

impl CommandExecutor for EngineExecutor {
    fn set_v4_bridge(&self, bridge: &Arc<crate::v4_bridge::V4Bridge>) {
        *crate::lock_recover(&self.bridge) = Some(bridge.clone());
    }
    fn execute_detached(&self, env: &CommandEnvelope) -> ExecResult {
        if env.kind != CommandType::CreateSession {
            return Self::fail("fault.command.notImplemented", &format!("{} needs a session", env.kind.as_str()));
        }
        let Some(ws) = Self::str_of(env, "workspaceId") else {
            return Self::fail("proto.invalidPayload", "createSession needs workspaceId");
        };
        let mut p = json!({"workspacePath": ws, "workspaceKey": ws});
        if let Some(i) = Self::str_of(env, "sessionId") {
            p["sessionId"] = json!(i);
        }
        // config + firstInput carry the requested mode / model / plan flag
        for src in ["/config", "/firstInput"] {
            if let Some(m) = env.payload.pointer(&format!("{src}/mode")).and_then(Value::as_str) {
                p["mode"] = json!(if m == "default" { "build" } else { m });
            }
            if let Some(sel) = env.payload.pointer(&format!("{src}/modelSelection")).filter(|v| v.is_object()) {
                p["model"] = sel.clone();
            }
        }
        if let (Some(pv), Some(m)) = (env.payload.pointer("/config/provider").and_then(Value::as_str), env.payload.pointer("/config/model").and_then(Value::as_str)) {
            p["model"] = json!({"provider": pv, "modelId": m});
        }
        if let Some(t) = env.payload.pointer("/config/thought").and_then(Value::as_str) {
            p["thoughtLevel"] = json!(t);
        }
        let plan = env.payload.pointer("/firstInput/planEnabled").or_else(|| env.payload.pointer("/config/planEnabled")).and_then(Value::as_bool);
        // v4 createSession.firstInput: text, attachments, modelSelection, mode, planEnabled. Attachments
        // reach the model only through the send below, so they ride it (already materialized to paths by
        // the hub). A first input may be files with no text.
        let first_atts: Vec<Value> = env.payload.pointer("/firstInput/attachments").and_then(Value::as_array).cloned().unwrap_or_default();
        let first = env.payload.pointer("/firstInput/text").and_then(Value::as_str).map(str::to_string);
        let first = if first.is_none() && !first_atts.is_empty() { Some(String::new()) } else { first };
        // v4 createSession.mcpServers (runtime-startup config that cannot be backfilled after the first
        // send). This host connects MCP servers host-wide from the user's config files, not per session, so
        // the key is not forwarded: say so in the log rather than acking as if the servers were connected.
        if let Some(servers) = env.payload.get("mcpServers").and_then(Value::as_array).filter(|s| !s.is_empty()) {
            log::info!("REEV_V4_ACK cmd=createSession mcpServers=notConnected count={}", servers.len()); // logcat marker
        }
        let r = self.raw("createSession", p);
        match &r {
            Ok(_) => log::info!("REEV_V4_ACK cmd=createSession result=accepted"), // logcat marker
            Err((c, _)) => log::info!("REEV_V4_ACK cmd=createSession result=err code={c}"), // logcat marker
        }
        match r {
            Ok(v) => {
                let sid = v["sessionId"].as_str().or_else(|| v.pointer("/session/sessionId").and_then(Value::as_str)).map(str::to_string);
                if let (Some(b), Some(id)) = (plan, sid.as_ref()) {
                    if let Err((c, m)) = self.raw("setPlanEnabled", json!({"sessionId": id, "planEnabled": b})) {
                        return Self::fail(&c, &m);
                    }
                }
                let mut input = None;
                if let (Some(t), Some(id)) = (first, sid.as_ref()) {
                    let mut sp = json!({"sessionId": id, "text": t});
                    sp["commandId"] = json!(env.command_id);
                    if let Some(b) = crate::lock_recover(&self.bridge).as_ref() {
                        b.note_input_command(id, &t, &env.command_id);
                    }
                    if !first_atts.is_empty() {
                        sp["attachments"] = json!(first_atts);
                    }
                    match self.raw("sendMessage", sp) {
                        Err((c, m)) => {
                            log::info!("REEV_V4_ACK cmd=sendMessage result=err code={c}"); // logcat marker
                            return Self::fail(&c, &m);
                        }
                        Ok(sent) => {
                            let delivery = if sent["queued"].as_bool() == Some(true) { "queue" } else { "startNow" };
                            log::info!("{}", send_ack_line("accepted", Some(delivery), Some(&env.command_id))); // logcat marker
                            input = Some(json!({"delivery": delivery, "inputId": env.command_id}));
                        }
                    }
                }
                // Original result shape (session-mgmt.ts): the shell's pendingCommandRegistry
                // remapCreatedSession requires result.type == "createSession" to bind the draft
                // pane to the real session id; without it nothing subscribes or renders.
                let mut res = json!({"type": "createSession", "sessionId": sid});
                if let Some(i) = input {
                    res["input"] = i;
                }
                let mut r = ExecResult::accepted(vec![]);
                r.result = Some(res);
                r
            }
            Err((c, m)) => Self::fail(&c, &m),
        }
    }
    fn execute(&self, env: &CommandEnvelope, session: &ConversationPublisher) -> ExecResult {
        let sid = session.topic().strip_prefix("conversation/").unwrap_or("").to_string();
        match env.kind {
            CommandType::SendText => self.send_text(&sid, env),
            CommandType::RenameSession => self.call_res("renameSession", Self::with(env, &sid, &["title"])),
            CommandType::SetSessionPinned => self.call_res("setSessionPinned", Self::with(env, &sid, &["pinned"])),
            CommandType::SetSessionArchived => self.call_res("setSessionArchived", Self::with(env, &sid, &["archived"])),
            CommandType::SendQueuedNow => match self.apply_submission_state(&sid, env) {
                Ok(()) => self.call_res("sendQueuedNow", Self::with(env, &sid, &["queueItemId"])),
                Err(r) => r,
            },
            CommandType::EditQueueItem => self.call_res("editQueueItem", Self::with(env, &sid, &["queueItemId", "newText"])),
            CommandType::ReorderQueueItem => self.call_res("reorderQueueItem", Self::with(env, &sid, &["queueItemId", "beforeQueueItemId"])),
            CommandType::DeleteQueueItem => self.call_res("deleteQueueItem", Self::with(env, &sid, &["queueItemId"])),
            CommandType::SetAutoDrain => self.call_res("setAutoDrain", Self::with(env, &sid, &["autoDrain"])),
            CommandType::SetFollowupMode => self.call_res("setFollowupMode", Self::with(env, &sid, &["mode"])),
            CommandType::ResumeWorkflowRun | CommandType::StartSavedWorkflow | CommandType::AmendWorkflowRunSettings => {
                Self::fail("fault.service.notSupported", &format!("{} is not supported: this host has no workflow runtime", env.kind.as_str()))
            }
            CommandType::ApplyFileRewind => self.apply_file_rewind(&sid, session, env),
            CommandType::SetHighspeedMetrics => self.set_highspeed(&sid, session, env),
            // The countdown lives in the engine, so this is a real answer: accepted with what the
            // badge draws, or a refusal naming why nothing was paused. It used to answer accepted
            // with an empty vec and read nothing, which told the app a snooze had happened when none
            // had - the same shape as any other surface that reports success it never performed.
            CommandType::SnoozeInteractionAutoResolution => {
                let p = Self::with(env, &sid, &["requestId", "interactionId"]);
                let mut r = self.call_res("snoozeInteractionAutoResolution", p);
                if r.status == crate::command::AckStatus::Accepted
                    && !r.result.as_ref().and_then(|v| v.get("snoozed")).and_then(Value::as_bool).unwrap_or(false)
                {
                    // Nothing was paused. Keep the state the engine reported - the badge still has to
                    // draw what it is looking at - and refuse instead of claiming a snooze.
                    let mut f = Self::fail(
                        "fault.session.interactionNotSnoozable",
                        "nothing to snooze: that prompt is not waiting (already snoozed, not the head of its queue, answered, expired, or a permission)",
                    );
                    f.result = r.result.take();
                    r = f;
                }
                r
            }
            CommandType::RespondWorkspaceHookReview
            | CommandType::ToggleWorkspaceHookReviewItem
            | CommandType::RevokeWorkspaceHookTrust
            | CommandType::RequestWorkspaceHookReview => self.workspace_hook(&sid, env),
            CommandType::ForkAssistant => self.fork_assistant(&sid, session, env),
            CommandType::RetryTurn => match self.message_params(&sid, session, env, &[], false) {
                Ok(p) => self.call_res("retryTurn", p),
                Err(r) => r,
            },
            // The max_tokens banner's action. No row, no target, no rewind: the engine runs the turn again
            // from the conversation as it stands, which is what keeps the partial answer the user saw.
            CommandType::ContinueTurn => self.call_res("continueTurn", Self::with(env, &sid, &[])),
            CommandType::EditUserQuery => {
                // Effective input is checked before any destructive step (rewind, branch cut).
                // `attachments` / `conversationQuotes` omitted means "keep the target's", which only the
                // engine knows; an explicit empty pair with blank text can be refused here.
                let empty = |k: &str| env.payload.get(k).and_then(Value::as_array).map_or(false, |a| a.is_empty());
                if env.payload["newText"].as_str().map_or(true, |t| t.trim().is_empty()) && empty("attachments") && empty("conversationQuotes") {
                    return Self::fail("proto.invalidPayload", "input must not be empty");
                }
                let p = match self.message_params(
                    &sid,
                    session,
                    env,
                    &["newText", "workspaceMode", "conversationQuotes", "attachments", "modelSelection", "modelExecution", "highspeedMeta"],
                    true,
                ) {
                    Ok(p) => p,
                    Err(r) => return r,
                };
                // workspaceMode "rewind": restore the turn's files first; unsafe files block the edit.
                if Self::str_of(env, "workspaceMode") == Some("rewind") {
                    if let Some(r) = self.rewind_before_edit(&sid, session, env) {
                        return r;
                    }
                }
                self.call_res("editUserQuery", p)
            }
            CommandType::SendGoalCommand => {
                if let Err(r) = self.admit_held_queue(&sid, env) {
                    return r;
                }
                if let Err(r) = self.apply_submission_state(&sid, env) {
                    return r;
                }
                self.call_res("sendGoalCommand", Self::with(env, &sid, &["text", "displayText"]))
            }
            CommandType::PauseGoal => self.call_res("pauseGoal", Self::with(env, &sid, &[])),
            CommandType::ResumeGoal => self.call_res("resumeGoal", Self::with(env, &sid, &[])),
            CommandType::DiscardSharedContext => self.call_res("discardSharedContext", Self::with(env, &sid, &["contextId"])),
            CommandType::SetAssistantFeedback => self.call_res("setAssistantFeedback", Self::with(env, &sid, &["target", "feedback"])),
            CommandType::Stop => self.stop_session(&sid, session, env),
            CommandType::Compact => self.call("compactSession", json!({"sessionId": sid})),
            CommandType::CancelBackgroundWork => {
                let tid = env.payload.get("workId").cloned().unwrap_or(Value::Null);
                self.call("cancelBackgroundTask", json!({"sessionId": sid, "taskId": tid}))
            }
            CommandType::ResolveInteraction => {
                let rid = env.payload.get("interactionId").cloned().unwrap_or(Value::Null);
                self.call("resolveInteraction", json!({"requestId": rid, "answer": env.payload.get("answer").cloned().unwrap_or(Value::Null)}))
            }
            CommandType::SwitchCollaborationMode => self.switch_mode(&sid, env),
            CommandType::SwitchModelConfig => self.switch_model(&sid, env),
            // a delete must delete: the engine purges the session directory, not just closes it
            CommandType::DeleteSession => self.call("deleteSession", json!({"sessionId": sid})),
            CommandType::CreateSession => Self::fail("fault.command.executionFailed", "createSession with a session id on the envelope"),
            // Original: dispatched on the PARENT session topic with an empty payload; the ack
            // carries `result: {type: "createSelectionSideSession", sessionId: child}`.
            CommandType::CreateSelectionSideSession => {
                match self.raw("createSelectionSideSession", json!({"sessionId": sid})) {
                    Ok(v) => {
                        let mut res = v;
                        res["type"] = json!("createSelectionSideSession");
                        let mut r = ExecResult::accepted(vec![]);
                        r.result = Some(res);
                        r
                    }
                    Err((c, m)) => Self::fail(&c, &m),
                }
            }
            #[allow(unreachable_patterns)] // future commands land here
            other => Self::fail("fault.command.notImplemented", &format!("command {} is not implemented by the engine executor", other.as_str())),
        }
    }
}

#[cfg(test)]
mod hook_cmd_tests {
    use super::*;
    use crate::publisher::{PublisherOptions, SessionSeed};
    use crate::services::{Service, SvcResult};
    use std::sync::{Arc, Mutex};

    struct Sess;
    impl Service for Sess {
        fn channel(&self) -> &'static str { "zcode-session" }
        fn commands(&self) -> &'static [&'static str] { &["readSession"] }
        fn call(&self, _c: &str, _p: Value) -> SvcResult {
            Ok(json!({"session": {"workspace": {"workspacePath": "/w", "workspaceIdentity": "/w"}}}))
        }
    }
    struct Hooks(Mutex<Vec<String>>, bool);
    const D1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const D2: &str = "2222222222222222222222222222222222222222222222222222222222222222";
    impl Service for Hooks {
        fn channel(&self) -> &'static str { "hooks" }
        fn commands(&self) -> &'static [&'static str] { &["workspaceStatus", "trust", "revokeTrust"] }
        fn call(&self, c: &str, p: Value) -> SvcResult {
            let mut t = crate::lock_recover(&self.0);
            let d = p["hookDeclarationDigest"].as_str().unwrap_or("").to_string();
            match c {
                "workspaceStatus" => {
                    let hooks: Vec<Value> = [D1, D2]
                        .iter()
                        .map(|x| {
                            let st = if self.1 { "storeInvalid" } else if t.contains(&x.to_string()) { "trusted" } else { "untrusted" };
                            json!({"hookDeclarationDigest": x, "trustState": st})
                        })
                        .collect();
                    Ok(json!({ "hooks": hooks }))
                }
                "trust" => { t.push(d); Ok(Value::Null) }
                _ => { t.retain(|x| x != &d); Ok(json!({"revoked": true})) }
            }
        }
    }

    fn setup(invalid: bool) -> (EngineExecutor, Arc<Hooks>, ConversationPublisher) {
        let mut r = ServiceRegistry::new();
        let h = Arc::new(Hooks(Mutex::new(vec![]), invalid));
        r.register(Arc::new(Sess));
        r.register(h.clone());
        let p = ConversationPublisher::new(SessionSeed::empty("s1"), "e1".into(), PublisherOptions::default());
        (EngineExecutor { services: r, bridge: Mutex::new(None) }, h, p)
    }
    fn env(kind: &str, payload: Value) -> CommandEnvelope {
        serde_json::from_value(json!({"commandId": "c", "clientId": "k", "sessionId": "s1", "type": kind, "payload": payload, "issuedAt": 1})).unwrap()
    }
    fn base() -> Value {
        json!({"sessionId": "s1", "workspaceIdentity": "/w", "bundleDigest": hook_bundle_digest(&[json!({"hookDeclarationDigest": D1}), json!({"hookDeclarationDigest": D2})])})
    }
    fn with(mut b: Value, k: &str, v: Value) -> Value { b[k] = v; b }

    #[test]
    fn trust_then_revoke_by_digest_and_rejections() {
        let (ex, h, p) = setup(false);
        let go = |k: &str, pl: Value| ex.execute(&env(k, pl), &p);
        let mut tgt = base();
        for (k, v) in [("taskId", "t"), ("runId", "r"), ("reviewFlowId", "f"), ("interactionId", "i")] { tgt[k] = json!(v); }
        tgt["generation"] = json!(1);
        let r = go("respondWorkspaceHookReview", with(tgt.clone(), "decision", json!({"action": "trust_selected", "reviewItemIds": [D1]})));
        assert_eq!(r.status, crate::command::AckStatus::Accepted, "{:?}", r.reason_code);
        assert_eq!(*crate::lock_recover(&h.0), vec![D1.to_string()]);
        let r = go("revokeWorkspaceHookTrust", with(base(), "hookDeclarationDigests", json!([D1])));
        assert_eq!(r.status, crate::command::AckStatus::Accepted);
        assert!(crate::lock_recover(&h.0).is_empty());
        // stale bundle / wrong session / unknown digest / duplicate
        let stale = with(with(base(), "bundleDigest", json!("a".repeat(64))), "hookDeclarationDigests", json!([D1]));
        assert_eq!(go("revokeWorkspaceHookTrust", stale).reason_code.as_deref(), Some("workspace_hooks_snapshot_mismatch"));
        let other = with(with(base(), "sessionId", json!("s2")), "hookDeclarationDigests", json!([D1]));
        assert_eq!(go("revokeWorkspaceHookTrust", other).reason_code.as_deref(), Some("workspace_hooks_snapshot_mismatch"));
        let unk = with(base(), "hookDeclarationDigests", json!(["f".repeat(64)]));
        assert_eq!(go("revokeWorkspaceHookTrust", unk).reason_code.as_deref(), Some("workspace_hooks_snapshot_mismatch"));
        let dup = with(base(), "hookDeclarationDigests", json!([D1, D1]));
        assert_eq!(go("revokeWorkspaceHookTrust", dup).reason_code.as_deref(), Some("workspace_hooks_snapshot_mismatch"));
        // request review accepted, toggle needs a config writer
        assert_eq!(go("requestWorkspaceHookReview", base()).status, crate::command::AckStatus::Accepted);
        let tg = with(with(tgt, "reviewItemId", json!(D1)), "enabled", json!(false));
        assert_eq!(go("toggleWorkspaceHookReviewItem", tg).reason_code.as_deref(), Some("workspace_hooks_require_trust_capable_host"));
    }

    #[test]
    fn edit_user_query_rejects_empty_effective_input_before_any_rewind() {
        let (ex, _h, p) = setup(false);
        let pl = json!({"target": {"rowId": 1, "entityId": "e1"}, "newText": "  ", "attachments": [], "conversationQuotes": [], "workspaceMode": "rewind"});
        let r = ex.execute(&env("editUserQuery", pl), &p);
        assert_eq!(r.reason_code.as_deref(), Some("proto.invalidPayload"));
    }

    #[test]
    fn invalid_store_is_reported_and_iso_time_is_correct() {
        let (ex, _h, p) = setup(true);
        let r = ex.execute(&env("requestWorkspaceHookReview", base()), &p);
        assert_eq!(r.reason_code.as_deref(), Some("workspace_hooks_trust_store_corrupt"));
        assert_eq!(iso_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_millis(1_780_000_000_123), "2026-05-28T20:26:40.123Z");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::publisher::PublisherOptions;
    use crate::publisher::SessionSeed;
    use crate::v4_bridge::V4Bridge;

    fn env(payload: Value) -> CommandEnvelope {
        serde_json::from_value(json!({
            "commandId": "c1", "clientId": "cl", "sessionId": "s1",
            "type": "sendText", "payload": payload, "issuedAt": 1,
        }))
        .unwrap()
    }
    struct CaptureSwitch(Arc<Mutex<Vec<(String, Value)>>>);
    impl crate::services::Service for CaptureSwitch {
        fn channel(&self) -> &'static str { "zcode-session" }
        fn commands(&self) -> &'static [&'static str] { &["setModel", "setThoughtLevel"] }
        fn call(&self, c: &str, p: Value) -> crate::services::SvcResult {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).push((c.to_string(), p.clone()));
            Ok(json!({}))
        }
    }

    fn switch_env(payload: Value) -> CommandEnvelope {
        serde_json::from_value(json!({
            "commandId": "c1", "clientId": "cl", "sessionId": "s1",
            "type": "switchModelConfig", "payload": payload, "baseRevision": 1, "issuedAt": 1,
        }))
        .unwrap()
    }

    // The engine's model gate resolves a selection by `providerId` (`ProviderDirectory::find_selection`); a pick sent
    // under `provider` resolved to `unknown provider ""` and every switch was refused. This pins the wire shape, and
    // that a model with no reasoning levels still sets the model and sends no level.
    #[test]
    fn a_pick_sends_the_protocol_provider_id_to_the_engine() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(CaptureSwitch(seen.clone())));
        let ex = EngineExecutor { services: r, bridge: Mutex::new(None) };
        let res = ex.execute(&switch_env(json!({"provider": "custom-beta", "model": "m1", "thought": "high"})), &publisher());
        assert_eq!(res.status, crate::command::AckStatus::Accepted, "{res:?}");
        let calls = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let set = calls.iter().find(|(c, _)| c == "setModel").expect("setModel was called").1.clone();
        assert_eq!(set["sessionId"], json!("s1"));
        assert_eq!(set["model"]["providerId"], json!("custom-beta"), "{set}");
        assert_eq!(set["model"]["modelId"], json!("m1"), "{set}");
        assert!(set["model"].get("provider").is_none(), "the engine has no `provider` key: {set}");
        let thought = calls.iter().find(|(c, _)| c == "setThoughtLevel").expect("setThoughtLevel was called").1.clone();
        assert_eq!(thought["thoughtLevel"], json!("high"));
        // A model that declares no reasoning levels sends no level at all, and the pick still sets the model.
        let res = ex.execute(&switch_env(json!({"provider": "custom-beta", "model": "m2"})), &publisher());
        assert_eq!(res.status, crate::command::AckStatus::Accepted, "{res:?}");
        let calls = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert_eq!(calls.len(), 3, "one more setModel and no setThoughtLevel: {calls:?}");
        assert_eq!(calls[2].0, "setModel");
        assert_eq!(calls[2].1["model"]["providerId"], json!("custom-beta"));
        assert_eq!(calls[2].1["model"]["modelId"], json!("m2"));
    }

    // A refused pick has to leave the engine's own words in logcat, not just "the pill reverted".
    #[test]
    fn the_switch_line_carries_the_verdict_and_the_engine_message() {
        let l = switch_call_line("setModel", "err", Some("fault.cli.remote"), Some("-32602: model not available: unknown provider \"\""));
        assert!(l.contains("cmd=setModel") && l.contains("result=err"), "{l}");
        assert!(l.contains("code=fault.cli.remote"), "{l}");
        assert!(l.contains("message=-32602: model not available"), "{l}");
        let l = switch_call_line("setModel", "ok", None, None);
        assert!(l.contains("result=ok") && l.contains("code=-") && l.contains("message=-"), "{l}");
        // an empty code/message must not leave a field that reads like a truncated line
        let l = switch_call_line("setThoughtLevel", "err", Some(""), Some(""));
        assert!(l.ends_with("code=- message=-"), "{l}");
    }

    // After a swallowed follow-up, the logcat line has to say whether the engine started a turn or queued the
    // input, and which id the ACK handed back; without it the QA logcat cannot tell those two apart.
    #[test]
    fn the_send_ack_line_names_delivery_and_input_id() {
        let l = send_ack_line("accepted", Some("startNow"), Some("turn-abc"));
        assert!(l.contains("cmd=sendMessage result=accepted"), "{l}");
        assert!(l.contains("delivery=startNow") && l.contains("inputId=turn-abc"), "{l}");
        let l = send_ack_line("accepted", Some("queue"), Some("q-3"));
        assert!(l.contains("delivery=queue") && l.contains("inputId=q-3"), "{l}");
        // nothing to name: dashes, never an empty field that reads like a truncated line
        let l = send_ack_line("err", None, None);
        assert!(l.contains("delivery=-") && l.contains("inputId=-"), "{l}");
        let l = send_ack_line("accepted", Some("startNow"), Some(""));
        assert!(l.ends_with("inputId=-"), "{l}");
    }

    fn publisher() -> ConversationPublisher {
        ConversationPublisher::new(SessionSeed::empty("s1"), "e1".into(), PublisherOptions::default())
    }

    #[test]
    fn send_text_notes_source_then_drops_on_dispatch_failure() {
        let ex = EngineExecutor {
            services: ServiceRegistry::default(),
            bridge: Mutex::new(None),
        };
        let bridge = Arc::new(V4Bridge::new());
        <EngineExecutor as CommandExecutor>::set_v4_bridge(&ex, &bridge);
        // no zcode-session service registered: dispatch fails after the note, so it is dropped
        let r = ex.execute(&env(json!({"text": "hi", "source": {"kind": "genUi", "path": "/p"}})), &publisher());
        assert_eq!(r.status, crate::command::AckStatus::Failed);
        let v = json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 1, "type": "turn.started", "payload": {"input": "hi"}}});
        let d = bridge.map(&v, 1, None).unwrap().1;
        let d: Vec<crate::frame::Delta> = d.into_iter().flatten().collect();
        let src = d.iter().find_map(|x| match x {
            crate::frame::Delta::RowAppended { row } => row.rest.get("source").cloned(),
            _ => None,
        });
        assert_eq!(src, None, "failed dispatch must not leave a pending source");
    }

    #[test]
    fn send_text_without_source_notes_nothing() {
        let ex = EngineExecutor {
            services: ServiceRegistry::default(),
            bridge: Mutex::new(None),
        };
        let bridge = Arc::new(V4Bridge::new());
        <EngineExecutor as CommandExecutor>::set_v4_bridge(&ex, &bridge);
        let _ = ex.execute(&env(json!({"text": "hi"})), &publisher());
        let v = json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 1, "type": "turn.started", "payload": {"input": "hi"}}});
        let d = bridge.map(&v, 1, None).unwrap().1;
        let d: Vec<crate::frame::Delta> = d.into_iter().flatten().collect();
        let src = d.iter().find_map(|x| match x {
            crate::frame::Delta::RowAppended { row } => row.rest.get("source").cloned(),
            _ => None,
        });
        assert_eq!(src, None);
    }

    struct RecDel(std::sync::Mutex<Vec<String>>);
    impl crate::services::Service for RecDel {
        fn channel(&self) -> &'static str { "zcode-session" }
        fn commands(&self) -> &'static [&'static str] { &["deleteSession"] }
        fn call(&self, c: &str, p: Value) -> crate::services::SvcResult {
            self.0.lock().unwrap().push(format!("{c}:{}", p["sessionId"].as_str().unwrap_or("?")));
            Ok(json!({}))
        }
    }

    // The v4 deleteSession command must reach the engine's real delete (directory purge),
    // not closeSession - that regression is what left deleted sessions on disk forever.
    #[test]
    fn delete_session_command_routes_to_the_real_delete_not_close() {
        let mut r = ServiceRegistry::new();
        let rec = Arc::new(RecDel(std::sync::Mutex::new(vec![])));
        r.register(rec.clone());
        let ex = EngineExecutor { services: r, bridge: Mutex::new(None) };
        let e: CommandEnvelope = serde_json::from_value(json!({"commandId": "c", "clientId": "k", "sessionId": "s1", "type": "deleteSession", "payload": {}, "issuedAt": 1})).unwrap();
        let res = ex.execute(&e, &publisher());
        assert_eq!(res.status, crate::command::AckStatus::Accepted, "{res:?}");
        assert_eq!(rec.0.lock().unwrap().as_slice(), ["deleteSession:s1"]);
    }

    struct OkSend;
    impl crate::services::Service for OkSend {
        fn channel(&self) -> &'static str { "zcode-session" }
        fn commands(&self) -> &'static [&'static str] { &["sendMessage", "sendQueuedNow"] }
        fn call(&self, c: &str, _p: Value) -> crate::services::SvcResult {
            match c {
                "sendMessage" => Ok(json!({"accepted": true, "turnId": "t1"})),
                _ => Ok(json!({})),
            }
        }
    }

    fn row_origin(bridge: &V4Bridge, text: &str) -> Option<Value> {
        let v = json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 1, "type": "turn.started", "payload": {"input": text}}});
        let d = bridge.map(&v, 1, None).unwrap().1;
        let d: Vec<crate::frame::Delta> = d.into_iter().flatten().collect();
        d.iter().find_map(|x| match x {
            crate::frame::Delta::RowAppended { row } => row.rest.get("inputOrigin").cloned(),
            _ => None,
        })
    }

    // The client sends inputOrigin on every sendText; it is carried to the userInput row so the bots
    // displayName fallback can tell a mobile input from a desktop one instead of always saying Desktop.
    #[test]
    fn send_text_carries_input_origin_to_the_user_input_row() {
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(OkSend));
        let ex = EngineExecutor { services: r, bridge: Mutex::new(None) };
        let bridge = Arc::new(V4Bridge::new());
        <EngineExecutor as CommandExecutor>::set_v4_bridge(&ex, &bridge);
        let res = ex.execute(&env(json!({"text": "hi", "inputOrigin": "mobile"})), &publisher());
        assert_eq!(res.status, crate::command::AckStatus::Accepted, "{res:?}");
        assert_eq!(row_origin(&bridge, "hi"), Some(json!("mobile")));
        // absent stays absent: the fallback keeps resolving to Desktop rather than being told a lie
        let res = ex.execute(&env(json!({"text": "plain"})), &publisher());
        assert_eq!(res.status, crate::command::AckStatus::Accepted, "{res:?}");
        assert_eq!(row_origin(&bridge, "plain"), None);
        // a value outside the reference enum is ignored, not carried
        let res = ex.execute(&env(json!({"text": "tab", "inputOrigin": "tablet"})), &publisher());
        assert_eq!(res.status, crate::command::AckStatus::Accepted, "{res:?}");
        assert_eq!(row_origin(&bridge, "tab"), None);
    }

    fn row_command(bridge: &V4Bridge, text: &str) -> Option<Value> {
        let v = json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 1, "type": "turn.started", "payload": {"input": text}}});
        let d = bridge.map(&v, 1, None).unwrap().1;
        let d: Vec<crate::frame::Delta> = d.into_iter().flatten().collect();
        d.iter().find_map(|x| match x {
            crate::frame::Delta::RowAppended { row } => row.rest.get("sourceCommandId").cloned(),
            _ => None,
        })
    }

    // The shell settles an accepted sendText by finding its commandId on the userInput row (or by the ACK's
    // inputId). An engine-stamped row carried neither, so the composer's accepted-input watchdog fired on
    // every send and a send whose row never arrived was never settled (device QA: follow-up swallowed).
    #[test]
    fn send_text_stamps_the_admitted_command_id_on_the_user_input_row() {
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(OkSend));
        let ex = EngineExecutor { services: r, bridge: Mutex::new(None) };
        let bridge = Arc::new(V4Bridge::new());
        <EngineExecutor as CommandExecutor>::set_v4_bridge(&ex, &bridge);
        let res = ex.execute(&env(json!({"text": "hi", "inputOrigin": "mobile"})), &publisher());
        assert_eq!(res.status, crate::command::AckStatus::Accepted, "{res:?}");
        assert_eq!(row_command(&bridge, "hi"), Some(json!("c1")));
    }

    #[test]
    fn a_failed_send_leaves_no_pending_command_id() {
        let ex = EngineExecutor { services: ServiceRegistry::default(), bridge: Mutex::new(None) };
        let bridge = Arc::new(V4Bridge::new());
        <EngineExecutor as CommandExecutor>::set_v4_bridge(&ex, &bridge);
        let r = ex.execute(&env(json!({"text": "hi"})), &publisher());
        assert_eq!(r.status, crate::command::AckStatus::Failed);
        assert_eq!(row_command(&bridge, "hi"), None, "failed dispatch must not leave a pending command");
    }

    #[test]
    fn a_failed_send_leaves_no_pending_input_origin() {
        let ex = EngineExecutor { services: ServiceRegistry::default(), bridge: Mutex::new(None) };
        let bridge = Arc::new(V4Bridge::new());
        <EngineExecutor as CommandExecutor>::set_v4_bridge(&ex, &bridge);
        let r = ex.execute(&env(json!({"text": "hi", "inputOrigin": "mobile"})), &publisher());
        assert_eq!(r.status, crate::command::AckStatus::Failed);
        assert_eq!(row_origin(&bridge, "hi"), None, "failed dispatch must not leave a pending origin");
    }
}


#[cfg(test)]
mod create_session_result_tests {
    use super::*;
    use crate::services::{Service, SvcResult};
    use std::sync::{Arc, Mutex};

    struct Fake;
    impl Service for Fake {
        fn channel(&self) -> &'static str { "zcode-session" }
        fn commands(&self) -> &'static [&'static str] { &["createSession", "sendMessage"] }
        fn call(&self, c: &str, _p: Value) -> SvcResult {
            match c {
                "createSession" => Ok(json!({"sessionId": "s-new", "session": {"sessionId": "s-new"}})),
                "sendMessage" => Ok(json!({"accepted": true, "sessionId": "s-new"})),
                _ => Err(("fault.x".into(), "nope".into())),
            }
        }
    }

    // The shell's pendingCommandRegistry remapCreatedSession requires
    // result.type == "createSession" + sessionId to bind the draft pane; a bare
    // {sessionId} result leaves the UI unsubscribed and rendering nothing.
    #[test]
    fn create_session_result_carries_type_and_input_echo() {
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(Fake));
        let ex = EngineExecutor { services: r, bridge: Mutex::new(None) };
        let env: CommandEnvelope = serde_json::from_value(json!({
            "commandId": "cmd-1", "clientId": "k", "sessionId": null, "type": "createSession",
            "payload": {"workspaceId": "/w", "firstInput": {"text": "hello"}}, "issuedAt": 1,
        })).unwrap();
        let out = ex.execute_detached(&env);
        assert_eq!(out.status, crate::command::AckStatus::Accepted);
        let res = out.result.unwrap();
        assert_eq!(res["type"], json!("createSession"));
        assert_eq!(res["sessionId"], json!("s-new"));
        assert_eq!(res["input"]["delivery"], json!("startNow"));
        assert_eq!(res["input"]["inputId"], json!("cmd-1"));
    }

    /// Records every engine call so a test can prove what actually reached the runtime.
    struct Rec(Mutex<Vec<(String, Value)>>);
    impl Service for Rec {
        fn channel(&self) -> &'static str { "zcode-session" }
        fn commands(&self) -> &'static [&'static str] { &["createSession", "sendMessage"] }
        fn call(&self, c: &str, p: Value) -> SvcResult {
            self.0.lock().unwrap().push((c.to_string(), p));
            match c {
                "createSession" => Ok(json!({"sessionId": "s-new", "session": {"sessionId": "s-new"}})),
                "sendMessage" => Ok(json!({"accepted": true, "sessionId": "s-new"})),
                _ => Err(("fault.x".into(), "nope".into())),
            }
        }
    }
    fn recorder() -> (EngineExecutor, Arc<Rec>) {
        let rec = Arc::new(Rec(Mutex::new(vec![])));
        let mut r = ServiceRegistry::new();
        r.register(rec.clone());
        (EngineExecutor { services: r, bridge: Mutex::new(None) }, rec)
    }
    fn sent(rec: &Rec) -> Value {
        rec.0.lock().unwrap().iter().find(|(c, _)| c == "sendMessage").map(|(_, p)| p.clone()).expect("first input reached the runtime")
    }

    // v4 createSession.firstInput.attachments used to be dropped twice: the hub materialized refs only for
    // sendText, and the executor sent the first input without them. A file picked into a new task reached
    // the model as nothing, with an accepted ack.
    #[test]
    fn create_session_forwards_first_input_attachments_to_the_runtime() {
        let (ex, rec) = recorder();
        let env: CommandEnvelope = serde_json::from_value(json!({
            "commandId": "cmd-3", "clientId": "k", "sessionId": null, "type": "createSession",
            "payload": {"workspaceId": "/w", "firstInput": {"text": "look at this",
                "attachments": [{"ref": "/tmp/a/a.txt", "fileName": "a.txt", "mime": "text/plain", "bytes": 5}]}},
            "issuedAt": 1,
        })).unwrap();
        let out = ex.execute_detached(&env);
        assert_eq!(out.status, crate::command::AckStatus::Accepted);
        let s = sent(&rec);
        assert_eq!(s["text"], json!("look at this"));
        assert_eq!(s["attachments"][0]["ref"], json!("/tmp/a/a.txt"));
        assert_eq!(s["attachments"][0]["fileName"], json!("a.txt"));
    }

    // A first input that is only files (no text) still has to reach the runtime.
    #[test]
    fn create_session_sends_a_files_only_first_input() {
        let (ex, rec) = recorder();
        let env: CommandEnvelope = serde_json::from_value(json!({
            "commandId": "cmd-4", "clientId": "k", "sessionId": null, "type": "createSession",
            "payload": {"workspaceId": "/w", "firstInput": {"attachments": [{"ref": "/tmp/a/b.png", "fileName": "b.png", "mime": "image/png", "bytes": 9}]}},
            "issuedAt": 1,
        })).unwrap();
        let out = ex.execute_detached(&env);
        assert_eq!(out.status, crate::command::AckStatus::Accepted);
        let s = sent(&rec);
        assert_eq!(s["text"], json!(""));
        assert_eq!(s["attachments"][0]["fileName"], json!("b.png"));
    }

    #[test]
    fn create_session_without_first_input_has_no_input_echo() {
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(Fake));
        let ex = EngineExecutor { services: r, bridge: Mutex::new(None) };
        let env: CommandEnvelope = serde_json::from_value(json!({
            "commandId": "cmd-2", "clientId": "k", "sessionId": null, "type": "createSession",
            "payload": {"workspaceId": "/w"}, "issuedAt": 1,
        })).unwrap();
        let out = ex.execute_detached(&env);
        assert_eq!(out.status, crate::command::AckStatus::Accepted);
        let res = out.result.unwrap();
        assert_eq!(res["type"], json!("createSession"));
        assert!(res.get("input").is_none());
    }
}

#[cfg(test)]
mod requested_delivery_tests {
    use super::*;
    use crate::services::{Service, SvcResult};
    use std::sync::{Arc, Mutex};

    struct Rec {
        calls: Mutex<Vec<Value>>,
        queued: bool,
    }
    impl Service for Rec {
        fn channel(&self) -> &'static str { "zcode-session" }
        fn commands(&self) -> &'static [&'static str] { &["sendMessage", "sendQueuedNow"] }
        fn call(&self, c: &str, p: Value) -> SvcResult {
            self.calls.lock().unwrap().push(json!({"cmd": c, "params": p}));
            match c {
                "sendMessage" if self.queued => Ok(json!({"queued": true, "queueLength": 1, "queueItemId": "q1"})),
                "sendMessage" => Ok(json!({"queued": false, "turnId": "t1"})),
                "sendQueuedNow" => Ok(json!({"queueItemId": "q1", "delivery": "startNow", "turnId": "t2"})),
                _ => Err(("fault.x".into(), "nope".into())),
            }
        }
    }
    fn run(payload: Value, queued: bool) -> (Vec<Value>, Option<Value>) {
        let rec = Arc::new(Rec { calls: Mutex::new(vec![]), queued });
        let mut r = ServiceRegistry::new();
        r.register(rec.clone());
        let ex = EngineExecutor { services: r, bridge: Mutex::new(None) };
        let env: CommandEnvelope = serde_json::from_value(json!({
            "commandId": "c1", "clientId": "k", "sessionId": "s1", "type": "sendText",
            "payload": payload, "issuedAt": 1,
        })).unwrap();
        let p = ConversationPublisher::new(crate::publisher::SessionSeed::empty("s1"), "e1".into(), crate::publisher::PublisherOptions::default());
        let out = ex.execute(&env, &p);
        let calls = rec.calls.lock().unwrap().clone();
        (calls, out.result)
    }

    // A guide used to be accepted and folded into a normal send: the executor computed `want` and only ever
    // compared it to startNow, so "guide" reached the engine as nothing.
    #[test]
    fn guide_reaches_the_runtime_instead_of_being_folded() {
        let (calls, _) = run(json!({"text": "hint", "requestedDelivery": "guide"}), false);
        let send = calls.iter().find(|c| c["cmd"] == json!("sendMessage")).expect("sendMessage");
        assert_eq!(send["params"]["requestedDelivery"], json!("guide"));
        assert!(calls.iter().all(|c| c["cmd"] != json!("sendQueuedNow")), "a guide is not a startNow: {calls:?}");
    }

    // Unchanged: a startNow that landed in the queue is still promoted.
    #[test]
    fn start_now_still_promotes_a_queued_send() {
        let (calls, res) = run(json!({"text": "now", "requestedDelivery": "startNow"}), true);
        let send = calls.iter().find(|c| c["cmd"] == json!("sendMessage")).expect("sendMessage");
        assert_eq!(send["params"]["requestedDelivery"], json!("startNow"));
        assert!(calls.iter().any(|c| c["cmd"] == json!("sendQueuedNow")), "{calls:?}");
        assert_eq!(res.unwrap()["delivery"], json!("startNow"));
    }

    // No key, no invented value: the engine sees exactly what the client sent.
    #[test]
    fn absent_delivery_stays_absent() {
        let (calls, _) = run(json!({"text": "plain"}), false);
        let send = calls.iter().find(|c| c["cmd"] == json!("sendMessage")).expect("sendMessage");
        assert!(send["params"].get("requestedDelivery").is_none(), "{send:?}");
    }
}

#[cfg(test)]
mod stop_cmd_tests {
    use super::*;
    use crate::command::AckStatus;
    use crate::frame::Delta;
    use crate::publisher::{PublisherOptions, SessionSeed};
    use crate::services::{Service, SvcResult};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    /// Recording zcode-session backend: captures stopSession calls.
    struct StopRec(Mutex<Vec<Value>>);
    impl Service for StopRec {
        fn channel(&self) -> &'static str { "zcode-session" }
        fn commands(&self) -> &'static [&'static str] { &["stopSession"] }
        fn call(&self, c: &str, p: Value) -> SvcResult {
            assert_eq!(c, "stopSession");
            self.0.lock().unwrap().push(p);
            Ok(json!({"stopped": true}))
        }
    }

    fn setup() -> (EngineExecutor, Arc<StopRec>, ConversationPublisher) {
        let mut r = ServiceRegistry::new();
        let rec = Arc::new(StopRec(Mutex::new(vec![])));
        r.register(rec.clone());
        let p = ConversationPublisher::new(SessionSeed::empty("s1"), "e1".into(), PublisherOptions::default());
        (EngineExecutor { services: r, bridge: Mutex::new(None) }, rec, p)
    }
    fn env(payload: Value) -> CommandEnvelope {
        serde_json::from_value(json!({"commandId": "c", "clientId": "k", "sessionId": "s1", "type": "stop", "payload": payload, "issuedAt": 1})).unwrap()
    }
    /// The engine stop is dispatched on its own thread (the ACK must never wait on it),
    /// so tests wait for the recorded call instead of asserting right after execute().
    fn recorded(rec: &StopRec, n: usize) -> bool {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < end {
            if rec.0.lock().unwrap().len() >= n {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }
    fn running(p: &mut ConversationPublisher, exec_id: &str) {
        let mut m = serde_json::Map::new();
        m.insert("control".into(), json!({"phase": "running", "sessionEnded": false, "canStop": true, "stopState": "none",
            "stopTargetKind": null, "activeWorks": [{"kind": "primaryTurn", "foregroundExecutionId": exec_id, "startedAt": 1}], "lastError": null, "apiRetry": null}));
        p.ingest(vec![Delta::StateUpdated { patch: m }], false, Instant::now()).unwrap();
    }

    #[test]
    fn stop_with_matching_expected_id_kills() {
        let (ex, rec, mut p) = setup();
        running(&mut p, "turn-1");
        let r = ex.execute(&env(json!({"expectedForegroundExecutionId": "turn-1"})), &p);
        assert_eq!(r.status, AckStatus::Accepted);
        assert_eq!(r.result.as_ref().unwrap()["stopped"], json!(true));
        assert!(recorded(&rec, 1), "engine stop dispatched");
        assert_eq!(rec.0.lock().unwrap()[0]["sessionId"], json!("s1"));
    }

    #[test]
    fn stop_with_stale_expected_id_is_noop_and_kills_nothing() {
        let (ex, rec, mut p) = setup();
        running(&mut p, "turn-2");
        let r = ex.execute(&env(json!({"expectedForegroundExecutionId": "turn-1"})), &p);
        assert_eq!(r.status, AckStatus::Noop);
        assert_eq!(r.result.as_ref().unwrap()["stopped"], json!(false));
        assert!(rec.0.lock().unwrap().is_empty(), "a late stop must not kill the current execution");
    }

    #[test]
    fn stop_without_expected_id_kills_and_stale_after_completion_noops() {
        let (ex, rec, mut p) = setup();
        running(&mut p, "turn-1");
        // legacy shells send no expected id: stop whatever is running
        let r = ex.execute(&env(json!({})), &p);
        assert_eq!(r.status, AckStatus::Accepted);
        assert!(recorded(&rec, 1), "engine stop dispatched");
        // turn ended: activeWorks cleared, a late aimed stop noops
        let mut m = serde_json::Map::new();
        m.insert("control".into(), json!({"phase": "completedInterrupted", "sessionEnded": false, "canStop": false, "stopState": "none",
            "stopTargetKind": null, "activeWorks": [], "lastError": null, "apiRetry": null}));
        p.ingest(vec![Delta::StateUpdated { patch: m }], false, Instant::now()).unwrap();
        let r = ex.execute(&env(json!({"expectedForegroundExecutionId": "turn-1"})), &p);
        assert_eq!(r.status, AckStatus::Noop);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(rec.0.lock().unwrap().len(), 1);
    }
}
