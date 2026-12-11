//! JSON-RPC method surface (names and param spellings follow the CLI's `app-server` protocol).
use crate::engine::{check_model_selection_and_execution, Engine, ForkTarget, Session};
use crate::types::*;
use serde_json::{json, Value};
use std::sync::Arc;

/// Extension point for the other tracks (plugins/*, mcp/*, workflows/* ...): return `None` when the
/// method is not yours. One registration line: `engine.add_extension(Arc::new(|m, p| ...))`.
pub type ExtHandler = Arc<dyn Fn(&str, &Value) -> Option<Result<Value, RpcError>> + Send + Sync>;

pub const METHODS: &[&str] = &[
    "runtime/capabilities",
    "session/create",
    "session/createSelectionSideSession",
    "session/resume",
    "session/list",
    "session/read",
    "session/messages",
    "session/toolMedia",
    "session/events",
    "session/event",
    "session/subscribe",
    "session/send",
    "session/continue",
    "session/stop",
    "subagent/cancel",
    "subagent/steer",
    "breaker/signoff",
    "breaker/state",
    "memory/propose",
    "memory/approve",
    "memory/reject",
    "memory/undo",
    "memory/pending",
    "subagent/limits",
    "subagent/setLimits",
    "subagent/stopAll",
    "session/close",
    "session/delete",
    "session/fork",
    "session/setModel",
    "session/setThoughtLevel",
    "session/setMode",
    "session/setPlanEnabled",
    "session/usage",
    "session/compact",
    "session/contextBreakdown",
    "session/compactFrom",
    "session/modelState",
    "session/holdStats",
    "session/trimStats",
    "session/trajectory",
    "session/toolArgStats",
    "session/cancelModelSwitch",
    "session/subagents",
    "session/cancelBackgroundTask",
    "session/todos",
    "session/rename",
    "session/setPinned",
    "session/setArchived",
    "session/queue",
    "session/sendQueuedNow",
    "session/editQueueItem",
    "session/reorderQueueItem",
    "session/deleteQueueItem",
    "session/setAutoDrain",
    "session/setFollowupMode",
    "session/retryTurn",
    "session/retryStronger",
    "session/nextTier",
    "session/editUserQuery",
    "session/sendGoalCommand",
    "session/pauseGoal",
    "session/goal",
    "session/debug",
    "session/requestRuntimePreferences",
    "session/resumeGoal",
    "session/discardSharedContext",
    "session/setAssistantFeedback",
    "session/setHighspeedMetrics",
    "session/applyFileRewind",
    "session/previewFileRewind",
];

/// Row target of the v4 commands: `{rowId, entityId}` (entityId = message id) or a plain `messageId`.
fn target_of(p: &Value) -> Option<String> {
    p.pointer("/target/entityId").or_else(|| p.get("messageId")).and_then(Value::as_str).map(String::from)
}

/// Protocol `ZCodeSessionInfo` plus a few engine extras (messageCount, turnCount, usage).
pub fn info(m: &SessionMeta, st: Status) -> Value {
    let ws = m.workspace.clone().unwrap_or_else(|| json!({"workspacePath": m.cwd, "workspaceKey": m.cwd}));
    let status = match st {
        Status::Idle => "idle",
        Status::Running => "running",
        Status::WaitingPermission => "waiting",
        Status::Closed => "completed",
    };
    let mut v = json!({
        "sessionId": m.session_id, "workspace": ws,
        "sessionKind": m.kind_label(),
        "title": m.title, "titleSource": if m.title.is_empty() { "default" } else if m.title_is_auto { "first_input" } else { "custom" },
        "mode": m.mode.as_str(), "status": status, "cwd": m.cwd,
        "createdAt": m.created_at, "updatedAt": m.updated_at,
        "messageCount": m.message_count, "turnCount": m.turn_count, "usage": m.usage,
        "pinned": m.pinned, "archived": m.archived,
    });
    if let Some(p) = &m.parent_session_id {
        v["parentSessionId"] = json!(p);
    }
    if let Some(sel) = &m.model_selection {
        let mut sel = sel.clone();
        if let (Some(l), Some(o)) = (&m.thought_level, sel.as_object_mut()) {
            o.insert("options".into(), json!({"reasoningLevel": l}));
        }
        v["model"] = sel;
    } else if let Some(x) = &m.model {
        v["model"] = json!(x);
    }
    v
}

/// `info` plus what a live subagent child adds. What the session IS comes from its kind, not from whether a run
/// record happens to be installed: a child with no run record is still a subagent, it just has no run to point
/// at. The run record adds which agent it is and which run it belongs to.
///
/// Limit, deliberately stated: a child with no live run record carries no `agentType`, `runId` or `depth`.
/// `contextPct` is not here either, because it lives in the run store, not the session; `subagent-runs/list`
/// is its source.
pub fn info_live(m: &SessionMeta, st: Status, live: Option<&Arc<Session>>) -> Value {
    let mut v = info(m, st);
    if m.kind() != SessionKind::Subagent {
        return v;
    }
    let Some(s) = live else { return v };
    let run = s.sub_run.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(run) = run else { return v };
    v["agentType"] = json!(run.agent);
    v["runId"] = json!(run.run_id);
    v["depth"] = json!(run.depth);
    v["startedAt"] = json!(m.created_at);
    v
}

fn s<'a>(p: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| p.get(*k).and_then(Value::as_str))
}
fn sid(p: &Value) -> Result<&str, RpcError> {
    s(p, &["sessionId", "id"]).ok_or_else(|| RpcError::invalid("sessionId required"))
}
/// `modelSelection`/`model` as `{providerId, modelId, options}` or a plain string.
fn model_of(p: &Value) -> (Option<String>, Option<Value>) {
    for k in ["modelSelection", "model"] {
        match p.get(k) {
            Some(Value::String(x)) => return (Some(x.clone()), None),
            Some(o @ Value::Object(m)) => {
                let id = m.get("modelId").and_then(Value::as_str).map(String::from);
                return (id, Some(o.clone()));
            }
            _ => {}
        }
    }
    (None, None)
}
fn u(p: &Value, k: &str, d: u64) -> u64 {
    p.get(k).and_then(Value::as_u64).unwrap_or(d)
}

impl Engine {
    pub fn add_extension(&self, h: ExtHandler) {
        self.0.ext.lock().unwrap_or_else(|e| e.into_inner()).push(h);
    }

    pub fn handle(&self, method: &str, p: Value) -> Result<Value, RpcError> {
        match method {
            "runtime/capabilities" => Ok(json!({
                "engine": "reev-agent-core", "inProcess": true, "protocolVersion": 4,
                "methods": METHODS,
                "features": {"queue": true, "interrupt": true, "permissions": true, "fork": true,
                             "compact": true, "todos": true, "parallelTools": true, "subagents": false, "plugins": false, "mcp": false}
            })),
            "session/create" => {
                let mode = match s(&p, &["mode"]) {
                    Some(m) => Some(Mode::parse(m).ok_or_else(|| RpcError::invalid(format!("unknown mode {m}")))?),
                    None => None,
                };
                let ws = p.get("workspace").cloned().or_else(|| {
                    p.get("workspacePath").and_then(Value::as_str).map(|wp| {
                        let mut w = json!({"workspacePath": wp, "workspaceKey": s(&p, &["workspaceKey"]).unwrap_or(wp)});
                        if let Some(i) = p.get("workspaceIdentity").filter(|i| i.is_string()) {
                            w["workspaceIdentity"] = i.clone();
                        }
                        w
                    })
                });
                let raw_cwd = ws.as_ref().and_then(|w| w.get("workspacePath")).and_then(Value::as_str).or_else(|| s(&p, &["cwd", "workspacePath"])).unwrap_or("").trim();
                // No cwd from the caller: use the host's default workspace root when one is configured
                // (Android); `"."` stays the fallback elsewhere. With a default root configured, a
                // requested cwd that is the default root or one of its ancestors is anchored to the
                // default root instead: the Android app passes the app files dir as workspacePath,
                // while the Files panel and the terminal list `<files>/workspace`, so writes landed
                // in a folder the panel never shows. A cwd inside the default root (subfolder) or in
                // a user-chosen root outside it is kept as requested. The compare is canonical:
                // Android reaches the same files dir as /data/user/0/... and /data/data/... via a
                // symlink, and the two spellings must anchor the same way (device: overlay-99's
                // string compare missed the symlinked spelling and sessions kept the files dir).
                let canon = |p: &str| std::fs::canonicalize(p).unwrap_or_else(|_| std::path::PathBuf::from(p));
                let cwd = match &self.0.cfg.default_cwd {
                    Some(ws) if raw_cwd.is_empty() => ws.clone(),
                    Some(ws) if canon(ws).starts_with(canon(raw_cwd)) => ws.clone(),
                    _ if raw_cwd.is_empty() => ".".to_string(),
                    _ => raw_cwd.to_string(),
                };
                let (model, sel) = model_of(&p);
                let imported = p.get("importedHistory").cloned().unwrap_or(Value::Null);
                Engine::validate_imported_history(&imported)?;
                let r = self.create_session_ex(&cwd, model, sel, ws, mode, s(&p, &["thoughtLevel"]).map(String::from), s(&p, &["title"]).map(String::from), s(&p, &["sessionId"]).map(String::from), s(&p, &["parentSessionId"]).map(String::from))?;
                if !imported.is_null() {
                    let sid = r["sessionId"].as_str().unwrap_or_default().to_string();
                    self.apply_imported_history(&sid, &imported)?;
                    let meta = self.get(&sid)?.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    return Ok(json!({"sessionId": sid, "session": info(&meta, Status::Idle)}));
                }
                Ok(r)
            }
            // `session/import`: seed a session from history that came from elsewhere (a Claude Code session file),
            // idempotent on the caller's id, no model call and no turn.
            "session/import" => self.import_session(&p),
            // Selection side chat: child session on the parent's workspace, inheriting
            // model/mode/thought, linked via parentSessionId (original v4 command).
            "session/createSelectionSideSession" => {
                let parent_id = sid(&p)?;
                let parent = self.get(&parent_id)?;
                let (cwd, ws, model, sel, mode, thought) = {
                    let m = parent.meta.lock().unwrap_or_else(|e| e.into_inner());
                    (m.cwd.clone(), m.workspace.clone(), m.model.clone(), m.model_selection.clone(), m.mode, m.thought_level.clone())
                };
                self.create_session_ex(&cwd, model, sel, ws, Some(mode), thought, None, None, Some(parent_id.to_string()))
            }
            "session/resume" => self.resume_session(sid(&p)?),
            "session/read" => {
                let ses = self.get(sid(&p)?)?;
                Ok(self.snapshot(&ses))
            }
            "session/list" => {
                let mut by: std::collections::HashMap<String, SessionMeta> = Default::default();
                for m in self.0.cfg.store.list().map_err(crate::engine::io_err)? {
                    by.insert(m.session_id.clone(), m);
                }
                for (k, v) in self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).iter() {
                    by.insert(k.clone(), v.meta.lock().unwrap_or_else(|e| e.into_inner()).clone());
                }
                let cwd = p.get("workspace").and_then(|w| w.get("workspacePath")).and_then(Value::as_str).or_else(|| s(&p, &["cwd", "workspacePath"]));
                let ids: Option<Vec<&str>> = p.get("sessionIds").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect());
                let mut v: Vec<SessionMeta> = by.into_values().filter(|m| cwd.map_or(true, |c| m.cwd == c)).filter(|m| ids.as_ref().map_or(true, |i| i.contains(&m.session_id.as_str()))).collect();
                v.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.session_id.cmp(&b.session_id)));
                v.truncate(u(&p, "limit", 200) as usize);
                let live = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner());
                let out: Vec<Value> = v.iter().map(|m| {
                    let ls = live.get(&m.session_id);
                    let st = ls.map(|x| *x.status.lock().unwrap_or_else(|e| e.into_inner())).unwrap_or(Status::Idle);
                    info_live(m, st, ls)
                }).collect();
                Ok(json!({"sessions": out}))
            }
            "session/messages" => {
                let mut off = u(&p, "offset", 0) as usize;
                if let Some(after) = s(&p, &["afterMessageId"]) {
                    let ses = self.get(sid(&p)?)?;
                    off = self.all_messages(&ses).iter().position(|m| m.id == after).map(|i| i + 1).ok_or_else(|| RpcError::invalid("afterMessageId not found"))?;
                }
                self.messages(sid(&p)?, off, u(&p, "limit", 500) as usize)
            }
            // bytes of one tool image listed in a tool row's `state.media` (`<toolCallId>:<n>`)
            "session/toolMedia" => {
                let ses = self.get(sid(&p)?)?;
                let mid = s(&p, &["mediaId", "id"]).ok_or_else(|| RpcError::invalid("mediaId required"))?;
                let (call, n) = mid.rsplit_once(':').and_then(|(c, n)| Some((c.to_string(), n.parse::<usize>().ok()?))).ok_or_else(|| RpcError::invalid("bad mediaId"))?;
                let found = self.all_messages(&ses).iter().flat_map(|m| m.parts.iter()).find_map(|part| match part {
                    Part::ToolMedia { id, images } if *id == call => images.get(n).cloned(),
                    _ => None,
                });
                let im = found.ok_or_else(|| RpcError::invalid("tool media not found (never produced, or cleared by microcompact)"))?;
                Ok(json!({"mediaId": mid, "mediaType": im.media_type, "base64": im.base64}))
            }
            "session/events" | "session/event" | "session/subscribe" => {
                self.events_after(sid(&p)?, u(&p, "afterSeq", 0), u(&p, "limit", 1000) as usize)
            }
            "session/send" => {
                let t = s(&p, &["content", "text", "prompt", "input", "message"]).ok_or_else(|| RpcError::invalid("text required"))?;
                let atts: Vec<Value> = p.get("attachments").and_then(Value::as_array).cloned().unwrap_or_default();
                // v4 `requestedDelivery` (startNow | queue | guide) rides the input and is echoed on the queue item.
                // A value the engine does not know fails loudly instead of being ignored.
                let delivery = match p.get("requestedDelivery").and_then(Value::as_str) {
                    None => None,
                    Some(v @ ("startNow" | "queue" | "guide")) => {
                        if v == "guide" {
                            log::info!("REEV_SEND delivery=guide pending session={}", sid(&p)?); // logcat marker
                        }
                        Some(v.to_string())
                    }
                    Some(other) => return Err(RpcError::invalid(format!("unknown requestedDelivery {other}"))),
                };
                // v4 `commandId` rides along so a queued item can report the client's own id back as
                // `sourceCommandId`; nothing in the engine routes on it.
                let command = p.get("commandId").and_then(Value::as_str).filter(|c| !c.is_empty()).map(str::to_string);
                // Per-execution selection: the reference's send payload carries `modelSelection` plus an
                // optional `modelExecution` (zcode-protocol `zcodeSessionSendParamsSchema`), and that pair
                // is how an accelerated turn is expressed. The credentials in it belong to this one turn
                // and never enter the session's stored selection. The rules are the edit path's rules, in
                // one shared check, so the two paths cannot drift apart.
                let selection = p.get("modelSelection").filter(|v| v.is_object()).cloned();
                let execution = p.get("modelExecution").filter(|v| v.is_object()).cloned();
                check_model_selection_and_execution(selection.as_ref(), execution.as_ref())?;
                let exec = match (&selection, &execution) {
                    (Some(sel), Some(x)) => Some(Arc::new(self.exec_from(x, sel))),
                    _ => None,
                };
                match p.get("mentions").and_then(Value::as_array).filter(|m| !m.is_empty()) {
                    Some(m) => self.send_rich(sid(&p)?, t, m, &atts, delivery, exec),
                    None if !atts.is_empty() => self.send_rich(sid(&p)?, t, &[], &atts, delivery, exec),
                    None => self.send_item_delivered(sid(&p)?, t, None, exec, delivery, command),
                }
            }
            // The max_tokens banner's action: run the turn again from the history as it stands, so the
            // partial answer stays and the model goes on from it instead of starting over.
            "session/continue" => self.continue_turn(sid(&p)?),
            "memory/propose" => self.memory_propose(sid(&p)?, s(&p, &["topic"]).unwrap_or("general"), s(&p, &["text", "content"]).ok_or_else(|| RpcError::invalid("text required"))?),
            "memory/approve" => self.memory_approve(s(&p, &["proposalId"]).ok_or_else(|| RpcError::invalid("proposalId required"))?, s(&p, &["text"])),
            "memory/reject" => self.memory_reject(s(&p, &["proposalId"]).ok_or_else(|| RpcError::invalid("proposalId required"))?),
            "memory/undo" => self.memory_undo(s(&p, &["proposalId"]).ok_or_else(|| RpcError::invalid("proposalId required"))?),
            "memory/pending" => Ok(self.memory_pending(s(&p, &["sessionId"]))),
            "breaker/signoff" => self.breaker_signoff(sid(&p)?),
            "breaker/state" => self.breaker_state(sid(&p)?),
            "subagent/cancel" => self.cancel_subagent(s(&p, &["childSessionId"]).ok_or_else(|| RpcError::invalid("childSessionId required"))?),
            // Message a running child from the sidebar. Keyed on the child's session id, the same key
            // subagent/cancel takes, and validated by Engine::steer (subagent, live, non-empty text).
            "subagent/steer" => self.steer(sid(&p)?, s(&p, &["text", "content", "message"]).ok_or_else(|| RpcError::invalid("text required"))?),
            "subagent/limits" => self.subagent_limits_rpc(None),
            "subagent/setLimits" => self.subagent_limits_rpc(Some(&p)),
            "subagent/stopAll" => self.stop_all_subagents(sid(&p)?),
            "session/stop" => self.stop(sid(&p)?, p.get("clearQueue").and_then(Value::as_bool).unwrap_or(false)),
            "session/close" => self.close_session(sid(&p)?),
            "session/delete" => self.delete_session(sid(&p)?),
            "session/fork" => {
                // v4 shape: {sessionId, target?: {kind: latestCheckpoint|message|checkpoint, ...}, expectedRevision?}
                // (shared/src/zcode-protocol/index.ts zcodeSessionForkParamsSchema). Legacy atMessageId/messageId alias kept.
                let mut target = match p.get("target") {
                    None => None,
                    Some(t) => {
                        let kind = t.get("kind").and_then(Value::as_str).unwrap_or("latestCheckpoint");
                        match kind {
                            "latestCheckpoint" => Some(ForkTarget::LatestCheckpoint),
                            "message" => Some(ForkTarget::Message(
                                t.get("messageId").and_then(Value::as_str).ok_or_else(|| RpcError::invalid("target.messageId required"))?.to_string(),
                            )),
                            "checkpoint" => Some(ForkTarget::Checkpoint(
                                t.get("checkpointId").and_then(Value::as_str).ok_or_else(|| RpcError::invalid("target.checkpointId required"))?.to_string(),
                            )),
                            other => return Err(RpcError::invalid(format!("unknown target kind: {other}"))),
                        }
                    }
                };
                if target.is_none() {
                    if let Some(m) = s(&p, &["atMessageId", "messageId"]) {
                        target = Some(ForkTarget::Message(m.to_string()));
                    }
                }
                let rev = p.get("expectedRevision").and_then(Value::as_u64);
                self.fork_session(sid(&p)?, target.unwrap_or(ForkTarget::LatestCheckpoint), rev)
            }
            "session/setModel" => {
                let (m, sel) = model_of(&p);
                let m = m.or_else(|| s(&p, &["modelId"]).map(String::from)).ok_or_else(|| RpcError::invalid("model required"))?;
                let cid = s(&p, &["clientSwitchId"]).map(String::from);
                let propagate = p.get("propagateToSubagents").and_then(Value::as_bool).unwrap_or(false);
                let st = self.set_model_switch(sid(&p)?, Some(m), sel, cid, propagate)?;
                let sess = self.get(sid(&p)?)?;
                let meta = sess.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
                Ok(json!({"session": info(&meta, *sess.status.lock().unwrap_or_else(|e| e.into_inner())), "modelSwitch": st}))
            }
            "session/toolArgStats" => self.arg_error_stats(sid(&p)?),
            "session/holdStats" => self.hold_stats(sid(&p)?),
            "session/trimStats" => self.trim_stats(sid(&p)?),
            "session/trajectory" => self.trajectory_records(sid(&p)?, p.get("turnId").and_then(Value::as_str), p.get("limit").and_then(Value::as_u64).map(|n| n as usize)),
            "session/modelState" => self.model_state(sid(&p)?, p.get("clientSwitchSeq").and_then(Value::as_u64)),
            "session/cancelModelSwitch" => self.cancel_model_switch(sid(&p)?, s(&p, &["switchId"])),
            "session/setThoughtLevel" => {
                self.set_config(sid(&p)?, None, Some(s(&p, &["thoughtLevel", "level"]).ok_or_else(|| RpcError::invalid("thoughtLevel required"))?.to_string()), None)
            }
            "session/setMode" | "session/setPlanEnabled" => {
                let m = match s(&p, &["mode"]) {
                    Some(x) => Some(Mode::parse(x).ok_or_else(|| RpcError::invalid(format!("unknown mode {x}")))?),
                    None => None,
                };
                let pe = p.get("planEnabled").or_else(|| p.get("enabled")).and_then(Value::as_bool);
                if m.is_none() && pe.is_none() {
                    return Err(RpcError::invalid("mode or planEnabled required"));
                }
                self.set_config_plan(sid(&p)?, None, None, None, m, pe)
            }
            "session/subagents" => {
                let parent = sid(&p)?.to_string();
                // Children are subagent runs. A fork has this parent as lineage and is not one: it is a root the
                // user owns, listed in its own right, so it must not appear here as a child to be reported on.
                let mut v: Vec<SessionMeta> = self.0.cfg.store.list().map_err(crate::engine::io_err)?.into_iter().filter(|m| m.kind() == SessionKind::Subagent && m.parent_session_id.as_deref() == Some(parent.as_str())).collect();
                for (k, x) in self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).iter() {
                    let m = x.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    if m.kind() == SessionKind::Subagent && m.parent_session_id.as_deref() == Some(parent.as_str()) {
                        v.retain(|y| y.session_id != *k);
                        v.push(m);
                    }
                }
                v.sort_by_key(|m| m.created_at);
                // Every child carries a title, ended ones included: a child with no stored title gets the
                // reference's own default label ("sidePane.subagent") with titleSource "default", so a client
                // never has to suppress a nameless row. A stored child with no live session has ended, so it is
                // reported completed instead of idle.
                let live: std::collections::HashMap<String, Status> = self
                    .0
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .map(|(k, x)| (k.clone(), *x.status.lock().unwrap_or_else(|e| e.into_inner())))
                    .collect();
                let items: Vec<Value> = v
                    .iter()
                    .map(|m| {
                        let st = live.get(&m.session_id).copied().unwrap_or(Status::Closed);
                        let mut x = info(m, st);
                        if x["title"].as_str().map(str::is_empty).unwrap_or(true) {
                            x["title"] = json!("Subagent");
                            x["titleSource"] = json!("default");
                        }
                        x
                    })
                    .collect();
                Ok(json!({"subagents": items}))
            }
            "session/compact" => self.compact_with(sid(&p)?, s(&p, &["instructions"]).as_deref()),
            "session/contextBreakdown" => self.context_breakdown(sid(&p)?),
            "session/compactFrom" => self.compact_from(sid(&p)?, &s(&p, &["messageId"]).ok_or_else(|| RpcError::invalid("messageId required"))?),
            "session/setPinned" => self.set_session_flag(sid(&p)?, "pinned", p.get("pinned").and_then(Value::as_bool).ok_or_else(|| RpcError::invalid("pinned required"))?),
            "session/setArchived" => self.set_session_flag(sid(&p)?, "archived", p.get("archived").and_then(Value::as_bool).ok_or_else(|| RpcError::invalid("archived required"))?),
            "session/rename" => self.rename_session(sid(&p)?, s(&p, &["title"]).ok_or_else(|| RpcError::invalid("title required"))?),
            "session/queue" => self.queue_list(sid(&p)?),
            "session/sendQueuedNow" => self.send_queued_now(sid(&p)?, s(&p, &["queueItemId"]).ok_or_else(|| RpcError::invalid("queueItemId required"))?),
            "session/editQueueItem" => self.edit_queue_item(sid(&p)?, s(&p, &["queueItemId"]).ok_or_else(|| RpcError::invalid("queueItemId required"))?, s(&p, &["newText", "text"]).ok_or_else(|| RpcError::invalid("newText required"))?),
            "session/reorderQueueItem" => self.reorder_queue_item(sid(&p)?, s(&p, &["queueItemId"]).ok_or_else(|| RpcError::invalid("queueItemId required"))?, p.get("beforeQueueItemId").and_then(Value::as_str)),
            "session/deleteQueueItem" => self.delete_queue_item(sid(&p)?, s(&p, &["queueItemId"]).ok_or_else(|| RpcError::invalid("queueItemId required"))?),
            "session/setAutoDrain" => self.set_auto_drain(sid(&p)?, p.get("autoDrain").and_then(Value::as_bool).ok_or_else(|| RpcError::invalid("autoDrain required"))?),
            "session/setFollowupMode" => self.set_followup_mode(sid(&p)?, s(&p, &["mode"]).ok_or_else(|| RpcError::invalid("mode required"))?),
            "session/nextTier" => self.next_tier(sid(&p)?, target_of(&p).as_deref()),
            "session/retryStronger" => self.retry_stronger(sid(&p)?, target_of(&p).as_deref()),
            "session/retryTurn" => self.retry_turn(sid(&p)?, target_of(&p).as_deref()),
            "session/editUserQuery" => {
                s(&p, &["newText", "text"]).ok_or_else(|| RpcError::invalid("newText required"))?;
                self.edit_user_query_ex(sid(&p)?, target_of(&p).as_deref(), crate::engine::EditArgs::from_params(&p)?)
            }
            "session/sendGoalCommand" => self.send_goal(sid(&p)?, s(&p, &["text"]).ok_or_else(|| RpcError::invalid("text required"))?, s(&p, &["displayText"])),
            "session/pauseGoal" => self.pause_goal(sid(&p)?),
            "session/resumeGoal" => self.resume_goal(sid(&p)?),
            "session/discardSharedContext" => self.discard_shared_context(sid(&p)?, s(&p, &["contextId"]).ok_or_else(|| RpcError::invalid("contextId required"))?),
            "session/applyFileRewind" => {
                // The dry-run flag is retired, and it is rejected rather than ignored: a caller
                // written against the old shape asks for a preview by sending it, and silently
                // applying would turn a safety request into the destructive action. Fail closed,
                // and say where the preview went.
                // The value, not the key: `dryRun: false` is a caller asking to apply, which is
                // what this call does, so it proceeds to the rewinder. Only `true` is the retired
                // preview request, and only that gets the fault.
                if p.get("dryRun").and_then(Value::as_bool) == Some(true) {
                    return Err(RpcError::invalid(
                        "fault.command.blocked.fileRewindPreviewOnly: file rewind previews go through session/previewFileRewind; this call always applies",
                    ));
                }
                self.apply_file_rewind(sid(&p)?, s(&p, &["turnId"]))
            }
            "session/previewFileRewind" => self.preview_file_rewind(sid(&p)?, s(&p, &["turnId"])),
            "session/setHighspeedMetrics" => self.set_highspeed_metrics(sid(&p)?, target_of(&p).as_deref(), p.get("metrics").cloned().ok_or_else(|| RpcError::invalid("metrics required"))?),
            "session/setAssistantFeedback" => {
                let mid = target_of(&p).ok_or_else(|| RpcError::invalid("target required"))?;
                self.set_assistant_feedback(sid(&p)?, &mid, p.get("feedback").and_then(Value::as_str))
            }
            "session/cancelBackgroundTask" => {
                let ses = self.get(sid(&p)?)?;
                let tid = s(&p, &["taskId"]).ok_or_else(|| RpcError::invalid("taskId is required"))?.to_string();
                self.cancel_background_task(&ses, &tid)
            }
            "session/todos" => {
                let ses = self.get(sid(&p)?)?;
                if let Some(t) = p.get("todos").and_then(Value::as_array) {
                    *ses.todos.lock().unwrap_or_else(|e| e.into_inner()) = t.clone();
                    self.sync_todos(&ses);
                }
                let t = ses.todos.lock().unwrap_or_else(|e| e.into_inner()).clone();
                Ok(json!({"todos": t}))
            }
            "session/usage" => {
                let ses = self.get(sid(&p)?)?;
                let m = ses.meta.lock().unwrap_or_else(|e| e.into_inner());
                Ok(json!({"usage": m.usage, "turnCount": m.turn_count, "messageCount": m.message_count}))
            }
            other => {
                let hs: Vec<ExtHandler> = self.0.ext.lock().unwrap_or_else(|e| e.into_inner()).clone();
                for h in hs {
                    if let Some(r) = h(other, &p) {
                        return r;
                    }
                }
                Err(RpcError::new(RpcError::METHOD_NOT_FOUND, format!("method not found: {other}")))
            }
        }
    }
}

#[cfg(test)]
mod row_identity_tests {
    use super::*;
    use crate::engine::subruns::SubRun;
    use crate::testing::{FakeTools, ScriptedModel};
    use crate::{EngineConfig, MemStore};

    fn engine() -> Engine {
        Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)))
    }

    fn child(e: &Engine, parent: &str) -> String {
        let v = e.create_session_ex("/tmp", None, None, None, None, None, Some("Look at the parser".into()), None, Some(parent.to_string())).unwrap();
        v["sessionId"].as_str().or_else(|| v.pointer("/session/sessionId").and_then(|x| x.as_str())).unwrap().to_string()
    }

    fn row(e: &Engine, id: &str) -> Value {
        let l = e.handle("session/list", json!({"cwd": "/tmp"})).unwrap();
        l["sessions"].as_array().unwrap().iter().find(|r| r["sessionId"] == json!(id)).cloned().unwrap()
    }

    /// A running subagent used to arrive at the sidebar labelled "fork", which is a row with nothing to
    /// open. With a live run it is a subagent, and it says which agent it is and which run it belongs to.
    #[test]
    fn a_running_child_is_a_subagent_with_its_agent_and_run() {
        let e = engine();
        let p = e.handle("session/create", json!({"cwd": "/tmp"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        let c = child(&e, &p);
        let cs = e.get(&c).unwrap();
        *cs.sub_run.lock().unwrap_or_else(|e| e.into_inner()) = Some(SubRun { run_id: "run-1".into(), agent: "Explore".into(), depth: 1, ..Default::default() });
        let r = row(&e, &c);
        assert_eq!(r["sessionKind"], json!("subagent"));
        assert_eq!(r["agentType"], json!("Explore"));
        assert_eq!(r["runId"], json!("run-1"));
        assert_eq!(r["depth"], json!(1));
        assert_eq!(r["parentSessionId"], json!(p));
        assert!(r["startedAt"].is_number());
        // the root stays a normal session
        assert_eq!(row(&e, &p)["sessionKind"], json!("interactive"));
    }

    /// The kind is the session's own, not a run record's: a child whose run record is not installed is still a
    /// subagent, it just has no agent or run to name. This replaces the pin that read a child as a fork until
    /// `SessionMeta` carried a kind - it now does, and a fork is the only thing that reads "fork".
    #[test]
    fn a_child_without_a_run_is_a_subagent_with_no_run_details() {
        let e = engine();
        let p = e.handle("session/create", json!({"cwd": "/tmp"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        let c = child(&e, &p);
        let r = row(&e, &c);
        assert_eq!(r["sessionKind"], json!("subagent"));
        assert!(r.get("runId").is_none());
        assert!(r.get("agentType").is_none());
        // and a fork of the root still reads "fork", with its parent named
        let f = e.fork_session(&p, crate::engine::ForkTarget::LatestCheckpoint, None).unwrap();
        let fid = f["forkedSessionId"].as_str().unwrap().to_string();
        assert_eq!(row(&e, &fid)["sessionKind"], json!("fork"));
        assert_eq!(row(&e, &fid)["parentSessionId"], json!(p));
    }
}
