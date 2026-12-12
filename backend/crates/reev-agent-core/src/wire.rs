//! Wire compatibility layer: the CLI's `app-server` JSON shapes (snapshot, `{info,parts}` messages,
//! event envelopes, usage, error texts), recorded from the real zcode.cjs 0.17.0 (see tests/golden).
//!
//! Internal events and messages stay flat; this module projects them lazily on read, so there is
//! one source of truth and no dual bookkeeping.
use crate::engine::{Engine, Session};
use crate::types::*;
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// Deterministic uuid-shaped id (v4 layout) from a seed string.
pub fn uuid_from(seed: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut out = [0u8; 16];
    for (i, o) in out.iter_mut().enumerate() {
        for b in seed.bytes().chain(std::iter::once(i as u8)) {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        *o = (h >> 24) as u8;
    }
    out[6] = (out[6] & 0x0f) | 0x40;
    out[8] = (out[8] & 0x3f) | 0x80;
    // one allocation: hex digits straight into the output, dashes at the uuid positions
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut o = String::with_capacity(36);
    for (i, b) in out.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            o.push('-');
        }
        o.push(HEX[(b >> 4) as usize] as char);
        o.push(HEX[(b & 15) as usize] as char);
    }
    o
}

pub fn new_session_id() -> String {
    format!("sess_{}", uuid_from(&new_id("s")))
}

fn trace_id(sid: &str) -> String {
    uuid_from(&format!("trace:{sid}"))
}

fn status_str(st: Status) -> &'static str {
    match st {
        Status::Idle => "idle",
        Status::Running => "running",
        Status::WaitingPermission => "waiting_permission",
        Status::Closed => "completed",
    }
}

fn model_obj(m: &SessionMeta, with_options: bool) -> Value {
    let (p, id) = match &m.model_selection {
        Some(sel) => (
            sel.get("providerId").and_then(Value::as_str).unwrap_or("").to_string(),
            sel.get("modelId").and_then(Value::as_str).map(String::from).or_else(|| m.model.clone()).unwrap_or_default(),
        ),
        None => (String::new(), m.model.clone().unwrap_or_default()),
    };
    let mut v = json!({"providerId": p, "modelId": id});
    if with_options {
        if let Some(l) = &m.thought_level {
            v["options"] = json!({"reasoningLevel": l});
        }
    }
    v
}

/// The catalog entry for the session's current model: its level rows and its default level.
/// The session can name its model two ways: the protocol `modelSelection` (session/setModel,
/// session/create {modelSelection}, a queued send) or a bare `model` string. The selection wins, like
/// `model_obj` does; a selection-only session used to match no catalog entry and fell back to the
/// catch-all pair, so a level saved in the model editor never reached the composer.
fn level_entry(e: &Engine, m: &SessionMeta) -> (Vec<Value>, Option<String>) {
    let model = m
        .model_selection
        .as_ref()
        .and_then(|s| s.get("modelId"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| m.model.clone())
        .unwrap_or_default();
    for c in &e.0.cfg.catalog_now() {
        if c.pointer("/ref/modelId").and_then(Value::as_str) == Some(model.as_str()) {
            if let Some(l) = c.pointer("/reasoning/levels").and_then(Value::as_array) {
                return (l.clone(), c.pointer("/reasoning/defaultLevel").and_then(Value::as_str).map(String::from));
            }
        }
    }
    (vec![json!({"value": "disabled", "label": "disabled"}), json!({"value": "enabled", "label": "enabled"})], None)
}

fn levels(e: &Engine, m: &SessionMeta) -> Vec<Value> {
    level_entry(e, m).0
}

pub fn level_allowed(e: &Engine, m: &SessionMeta, level: &str) -> bool {
    levels(e, m).iter().any(|l| l.get("value").and_then(Value::as_str) == Some(level))
}

fn workspace(m: &SessionMeta) -> Value {
    m.workspace.clone().unwrap_or_else(|| json!({"workspacePath": m.cwd, "workspaceKey": m.cwd}))
}

fn session_obj(m: &SessionMeta, st: Status) -> Value {
    let mut v = json!({
        "createdAt": m.created_at, "mode": m.mode.as_str(), "model": model_obj(m, m.thought_level.is_some()),
        "traceId": trace_id(&m.session_id), "sessionId": m.session_id,
        "sessionKind": m.kind_label(),
        "status": status_str(st), "target": Value::Null, "title": m.title, "updatedAt": m.updated_at,
        "workspace": workspace(m),
    });
    if !m.title.is_empty() {
        v["titleSource"] = json!(if m.title_is_auto { "first_input" } else { "custom" });
    }
    if let Some(p) = &m.parent_session_id {
        v["parentSessionId"] = json!(p);
    }
    if m.pinned {
        v["pinned"] = json!(true);
    }
    if m.archived {
        v["archived"] = json!(true);
    }
    v
}

pub fn list_item(m: &SessionMeta, st: Status) -> Value {
    let mut v = session_obj(m, st);
    v["titleSource"] = json!(if m.title.is_empty() { "default" } else if m.title_is_auto { "first_input" } else { "custom" });
    v.as_object_mut().unwrap().remove("model");
    v.as_object_mut().unwrap().remove("target");
    v
}

// ---------------------------------------------------------------- messages

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    /// `session/read`: messageId / sessionId.
    Read,
    /// `session/messages`: id / sessionID.
    Messages,
}

fn part_id(mid: &str, i: usize) -> String {
    format!("part_{}_{}", mid.trim_start_matches("msg_"), i)
}

fn ids(style: Style, sid: &str, mid: &str, pid: &str) -> Map<String, Value> {
    let mut o = Map::new();
    match style {
        Style::Read => {
            o.insert("messageId".into(), json!(mid));
            o.insert("partId".into(), json!(pid));
            o.insert("sessionId".into(), json!(sid));
        }
        Style::Messages => {
            o.insert("id".into(), json!(pid));
            o.insert("messageID".into(), json!(mid));
            o.insert("sessionID".into(), json!(sid));
        }
    }
    o
}

fn sem(origin: &str, kind: &str, ui: &str, prov: &str) -> Value {
    json!({"origin": origin, "kind": kind, "uiVisibility": ui, "providerVisibility": prov, "transcriptVisibility": if ui == "visible" { "visible" } else { "hidden" }})
}

/// Project internal messages to the CLI `{info, parts}` list. Tool-role messages fold into the
/// assistant message that issued the call.
/// Per-assistant-message token usage, from the persisted `usage` events (keyed by message id).
pub fn step_usages(events: &[Event]) -> std::collections::HashMap<String, Usage> {
    let mut m: std::collections::HashMap<String, Usage> = Default::default();
    for e in events {
        if e.kind == "usage" {
            if let (Some(id), Ok(u)) = (e.data["messageId"].as_str(), serde_json::from_value::<Usage>(e.data["usage"].clone())) {
                m.entry(id.to_string()).or_default().add(&u);
            }
        }
    }
    m
}

fn tok(u: &Usage) -> Value {
    json!({"total": u.input_tokens + u.output_tokens, "input": u.input_tokens, "output": u.output_tokens, "reasoning": u.reasoning_tokens, "cache": {"read": u.cache_read_tokens, "write": u.cache_creation}})
}

pub fn messages(meta: &SessionMeta, msgs: &[Message], style: Style) -> Vec<Value> {
    messages_u(meta, msgs, style, &Default::default())
}

pub fn messages_u(meta: &SessionMeta, msgs: &[Message], style: Style, usages: &std::collections::HashMap<String, Usage>) -> Vec<Value> {
    let sid = meta.session_id.as_str();
    let model = model_obj(meta, false);
    let model_o = model_obj(meta, true);
    let cwd = meta.cwd.as_str();
    let mut out: Vec<Value> = vec![];
    let mut last_user: Option<String> = None;
    for (idx, m) in msgs.iter().enumerate() {
        match m.role {
            Role::Tool => continue,
            Role::User => {
                last_user = Some(m.id.clone());
                let compact = m.kind.as_deref() == Some("compactSummary");
                let semantics = if compact { sem("agent_runtime", "compact_summary", "visible", "visible") } else { sem("real_user", "user_prompt", "visible", "visible") };
                let mut info = json!({"agent": "zcode-agent", "role": "user", "semantics": semantics, "time": {"created": m.ts}});
                let io = info.as_object_mut().unwrap();
                match style {
                    Style::Read => {
                        io.insert("messageId".into(), json!(m.id));
                        io.insert("sessionId".into(), json!(sid));
                        io.insert("model".into(), model_o.clone());
                    }
                    Style::Messages => {
                        io.insert("id".into(), json!(m.id));
                        io.insert("sessionID".into(), json!(sid));
                        io.insert("modelId".into(), model["modelId"].clone());
                        io.insert("providerId".into(), model["providerId"].clone());
                        io.insert("modelSelection".into(), model_o.clone());
                        io.insert("mode".into(), json!(meta.mode.as_str()));
                        io.insert("planEnabled".into(), json!(meta.plan_enabled));
                    }
                }
                let pid = part_id(&m.id, 0);
                let mut p = ids(style, sid, &m.id, &pid);
                p.insert("type".into(), json!("text"));
                p.insert("text".into(), json!(m.text()));
                if style == Style::Messages {
                    p.insert("time".into(), json!({"start": m.ts, "end": m.ts}));
                }
                out.push(json!({"info": info, "parts": [Value::Object(p)]}));
            }
            Role::Assistant => {
                let mut parts: Vec<Value> = vec![];
                let mut n = 0usize;
                let mut mk = |extra: Value, parts: &mut Vec<Value>| {
                    let mut p = ids(style, sid, &m.id, &part_id(&m.id, n));
                    n += 1;
                    for (k, v) in extra.as_object().unwrap() {
                        p.insert(k.clone(), v.clone());
                    }
                    parts.push(Value::Object(p));
                };
                mk(json!({"type": "step-start"}), &mut parts);
                let mut has_tool = false;
                for (i, part) in m.parts.iter().enumerate() {
                    match part {
                        // tool images stay out of the UI projection (base64 is model-facing only)
                        Part::ToolMedia { .. } => {}
                        Part::Reasoning { text, .. } => {
                            let t = json!({"type": "reasoning", "text": text, "time": {"start": m.ts, "end": m.ts}});
                            mk(t, &mut parts)
                        }
                        Part::Text { text } => {
                            let t = json!({"type": "text", "text": text, "time": {"start": m.ts, "end": m.ts}});
                            mk(t, &mut parts)
                        }
                        Part::ToolCall { id, name, input } => {
                            has_tool = true;
                            let res = msgs[idx + 1..].iter().flat_map(|x| x.parts.iter()).find_map(|p| match p {
                                Part::ToolResult { id: rid, output, is_error, .. } if rid == id => Some((output.clone(), *is_error)),
                                _ => None,
                            });
                            // tool images: descriptors only (fetch the bytes with `session/toolMedia`); base64 never rides the UI wire
                            let media: Vec<Value> = msgs[idx + 1..].iter().flat_map(|x| x.parts.iter()).find_map(|p| match p {
                                Part::ToolMedia { id: mid, images } if mid == id => Some(images.iter().enumerate().map(|(n, im)| json!({"id": format!("{id}:{n}"), "mediaType": im.media_type, "byteLength": crate::media_project::base64_len(&im.base64).unwrap_or(0)})).collect::<Vec<Value>>()),
                                _ => None,
                            }).unwrap_or_default();
                            let state = match res {
                                Some((o, err)) => {
                                    let mut st = json!({"status": if err { "error" } else { "completed" }, "input": input, "output": o, "title": name, "metadata": {}, "time": {"start": m.ts, "end": m.ts}, "startedAt": m.ts, "completedAt": m.ts});
                                    if !media.is_empty() {
                                        st["media"] = json!(media);
                                    }
                                    st
                                }
                                None => json!({"status": "pending", "input": input, "title": name, "metadata": {}}),
                            };
                            let t = json!({"type": "tool", "callId": id, "callID": id, "declarationIndex": i, "tool": name, "metadata": {}, "state": state});
                            mk(t, &mut parts)
                        }
                        Part::ToolResult { .. } => {}
                    }
                }
                let step_tok = tok(&usages.get(&m.id).cloned().unwrap_or_default());
                mk(json!({"type": "step-finish", "reason": if has_tool { "tool-calls" } else { "stop" }, "cost": 0, "tokens": step_tok}), &mut parts);
                let parent = last_user.clone().unwrap_or_default();
                let finish = if has_tool { "tool-calls" } else { "stop" };
                let semantics = sem("agent_runtime", "assistant_response", "visible", "visible");
                let mut info = json!({
                    "role": "assistant", "agent": "zcode-agent", "cost": 0, "finish": finish, "semantics": semantics,
                    "time": {"created": m.ts, "completed": m.ts}, "path": {"cwd": cwd, "root": cwd},
                    "tokens": step_tok,
                });
                let io = info.as_object_mut().unwrap();
                if let Some(f) = meta.feedback.get(&m.id) {
                    io.insert("feedback".into(), json!(f));
                }
                match style {
                    Style::Read => {
                        io.insert("messageId".into(), json!(m.id));
                        io.insert("sessionId".into(), json!(sid));
                        io.insert("parentMessageId".into(), json!(parent));
                        io.insert("model".into(), model.clone());
                    }
                    Style::Messages => {
                        io.insert("id".into(), json!(m.id));
                        io.insert("sessionID".into(), json!(sid));
                        io.insert("parentID".into(), json!(parent));
                        io.insert("modelId".into(), model["modelId"].clone());
                        io.insert("providerId".into(), model["providerId"].clone());
                        io.insert("mode".into(), json!(meta.mode.as_str()));
                        io.insert("planEnabled".into(), json!(meta.plan_enabled));
                    }
                }
                out.push(json!({"info": info, "parts": parts}));
            }
        }
    }
    out
}

// ---------------------------------------------------------------- snapshot

pub fn snapshot(e: &Engine, s: &Arc<Session>) -> Value {
    let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let st = *s.status.lock().unwrap_or_else(|e| e.into_inner());
    let msgs = e.all_messages(s);
    let events = events(s);
    // The live model window and the model view, the same pair the popup and the compaction trigger use:
    // a snapshot that measured a different window or a different transcript reported a second number for
    // one moment. 0 means "nobody knows the window", the popup's own answer, never a fabricated 200k.
    let window = e.live_context_window(s).unwrap_or(0);
    let view = e.view_arc(s);
    let (m, sys, tl) = e.request_parts(s, &view);
    let used = m + sys + tl;
    let cur_turn = events.iter().rev().find(|x| x["type"] == "turn.started").and_then(|x| x["turnId"].as_str().map(String::from));
    let mut projection = json!({
        "activeToolCalls": [], "backgroundJobs": s.bg.lock().unwrap_or_else(|e| e.into_inner()).clone(), "contextUsed": used, "contextWindow": window, "mode": meta.mode.as_str(),
        "pendingPermissions": [], "sessionId": meta.session_id, "status": status_str(st), "target": meta.goal.clone().unwrap_or(Value::Null),
        "totalTokenCount": meta.usage.input_tokens + meta.usage.output_tokens, "turnCount": meta.turn_count,
    });
    if let Some(t) = cur_turn {
        projection["currentTurnId"] = json!(t);
    }
    let (lv, default_level) = level_entry(e, &meta);
    let cur_level = meta.thought_level.clone();
    let model = model_obj(&meta, cur_level.is_some());
    let mut avail: Vec<Value> = e.0.cfg.catalog_now();
    if avail.is_empty() && meta.model.is_some() {
        let m0 = model_obj(&meta, false);
        avail.push(json!({
            "ref": m0, "label": meta.model, "providerLabel": m0["providerId"], "contextWindow": window, "maxOutputTokens": 4096,
            "reasoning": {"levels": lv, "defaultLevel": "enabled"},
            "properties": {"inputFormat": {"supportsText": true, "supportsImage": false, "supportsVideo": false, "supportsAudio": false, "supportsPdf": false}, "outputFormat": {"supportsText": true}},
        }));
    }
    let hit = e.0.cfg.middleware.iter().find_map(|m| m.latest_hit_rate());
    let todos = s.todos.lock().unwrap_or_else(|e| e.into_inner()).clone();
    json!({
        "messages": messages_u(&meta, &msgs, Style::Read, &step_usages(&s.events.lock().unwrap_or_else(|e| e.into_inner()))),
        "projection": projection,
        "protocol": {"name": "ZCode Protocol", "version": 1},
        "runtime": {
            "eventSeq": s.wire.lock().unwrap_or_else(|e| e.into_inner()).total(), "pendingRequestIds": [], "goalVerifications": [], "goalVerificationTimeline": [],
            "stateRevision": revision(s),
            "contextUsage": {"cache": {"inputTokens": meta.usage.input_tokens, "cacheReadTokens": meta.usage.cache_read_tokens, "cacheWriteTokens": meta.usage.cache_creation, "latestHitRate": hit.unwrap_or(0.0), "hitRate": hit.unwrap_or(0.0), "hitRateRequestCount": meta.turn_count, "totalInputTokens": meta.usage.input_tokens, "totalCacheReadTokens": meta.usage.cache_read_tokens, "totalCacheWriteTokens": meta.usage.cache_creation}, "cost": Value::Null, "size": window, "used": used, "source": "estimate"},
        },
        "session": session_obj(&meta, st),
        "settings": {
            "mode": {"current": meta.mode.as_str(), "planEnabled": meta.plan_enabled},
            "model": {"available": avail, "current": model.clone(), "lastUsed": model_obj(&meta, false)},
            "permission": {"mode": meta.mode.as_str()},
            "thoughtLevel": {"available": lv, "enabled": cur_level.as_deref().map_or(true, |l| l != "disabled"), "current": cur_level.clone().or(default_level).unwrap_or_else(|| "enabled".into())},
        },
        "slashCommands": [
            {"name": "compact", "description": "Compact the current conversation with optional instructions.", "inputHint": "/compact [instructions]", "source": "builtin"},
        ],
        "todos": todos,
        "todoGroups": [],
    })
}

pub fn revision(s: &Arc<Session>) -> u64 {
    s.events.lock().unwrap_or_else(|e| e.into_inner()).len() as u64 + s.messages.lock().unwrap_or_else(|e| e.into_inner()).len() as u64 + s.spilled.load(std::sync::atomic::Ordering::SeqCst) as u64
}

// ---------------------------------------------------------------- events

fn tok_usage(u: &Usage, requests: u64) -> Value {
    json!({"source": "provider", "modelRequestCount": requests, "inputTokens": u.input_tokens, "outputTokens": u.output_tokens,
           "totalTokens": u.input_tokens + u.output_tokens, "cacheReadTokens": u.cache_read_tokens, "cacheWriteTokens": u.cache_creation,
           "reasoningTokens": u.reasoning_tokens, "webFetchRequests": 0, "webSearchRequests": 0})
}

/// Resident wire rows per session; older rows spill to the store and are read back on demand.
const WIRE_RETENTION: usize = 2_000;

/// Incremental converter: internal flat events in, CLI event envelopes out (seq is 1-based, stable).
/// Live pushes and `session/events` replays come from the same converter, so they cannot disagree.
#[derive(Default)]
pub struct WireConv {
    sid: String,
    /// `trace_id(sid)`, computed once
    trace: String,
    /// false: nobody is listening live, so `feed` skips the per-row clone it would return
    pub quiet: bool,
    seq: u64,
    pub out: Vec<Value>,
    turn_no: i64,
    turn_id: Option<String>,
    turn_ts: u64,
    tool_calls: u64,
    requests: u64,
    turn_text: String,
    step_text: String,
    batch: Vec<(String, bool)>,
    call_ts: std::collections::HashMap<String, u64>,
    /// tool calls whose input already streamed as tool_input_* (the final tool.call then only closes it)
    streamed_inputs: std::collections::HashSet<String>,
    /// per-toolCallId input delta buffers (model.ts toolInputDeltaBuffers): (assistantMessageId, text)
    tool_bufs: std::collections::BTreeMap<String, (String, String)>,
    /// turn.started waits for the first message.added (it carries the input text and message id)
    pending_turn: Option<Event>,
    /// rows evicted from `out`, waiting for the engine to write them to the store
    spill: Vec<Value>,
    /// Kinds that arrived with no route and no declared silence. Deduped and bounded: this is a
    /// diagnostic, not a log, and a test fails on it rather than letting the kind vanish.
    unrouted: Vec<String>,
}

/// Kinds the engine emits that are deliberately not projected, each with the reason it is silent.
/// The match in `feed_auto` is the router; this list is the other half of it, and a kind in neither
/// is a defect. The reason is the part that matters: "silent" without a reason is how a fact gets
/// lost twice.
const SILENT_KINDS: &[(&str, &str)] = &[
    ("breaker.level", "circuit-breaker telemetry; no client surface reads it"),
    ("config.changed", "the snapshot carries model, thought level and mode, and the app reads them there"),
    ("conversation.rewound", "the rewind sheet drives a host RPC and reloads; nothing reads an event"),
    ("loop_guard.blocked", "the stop reaches the client through turn.error; a separate notice is a product call"),
    ("loop_guard.warned", "a warning rides the call's own result; no client surface reads the trace"),
    ("mailbox.delivered", "the delivered message arrives as message.added"),
    ("mcp.sampling", "answered through the host callback, not the event stream"),
    ("memory.extracted", "bookkeeping behind memory.proposed and memory.updated"),
    ("mentions.expanded", "the composer expands mentions locally; nothing reads the trace"),
    ("model.selection.fallback", "the resolved model reaches the client in the snapshot"),
    ("sched.batch", "turn.completed carries the same schedule on its dedicated arm"),
    ("session.persistError", "diagnostic; no client reader exists"),
    ("subagent.result", "the child's final text already arrives on the Agent tool's result row"),
    ("tools.held", "no held-tools surface exists yet"),
    ("usage", "turn.completed carries the same usage on its dedicated arm"),
];

impl WireConv {
    #[doc(hidden)]
    pub fn debug_sizes(&self) -> Value {
        json!({"out": self.out.len(), "out_cap": self.out.capacity(), "out_bytes": self.out.iter().map(|v| v.to_string().len()).sum::<usize>(), "spill": self.spill.len(), "call_ts": self.call_ts.len(), "turn_text": self.turn_text.len(), "step_text": self.step_text.len(), "batch": self.batch.len()})
    }
    /// Evicted rows to persist (taken, so each row is written once).
    pub fn take_spill(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.spill)
    }
    /// Total wire events produced so far (resident or spilled).
    pub fn total(&self) -> u64 {
        self.seq
    }
    pub fn new(sid: &str) -> Self {
        Self { sid: sid.to_string(), trace: trace_id(sid), turn_no: -1, ..Default::default() }
    }

    fn flush_tool_input(&mut self, ts: u64, id: &str, fresh: &mut Vec<Value>) {
        if let Some((asst, delta)) = self.tool_bufs.remove(id) {
            if !delta.is_empty() {
                self.push(ts, "model.streaming", json!({"assistantMessageId": asst, "delta": delta, "done": false, "kind": "tool_input_delta", "toolCallId": id}), fresh);
            }
        }
    }
    fn flush_all_tool_inputs(&mut self, ts: u64, fresh: &mut Vec<Value>) {
        let ids: Vec<String> = self.tool_bufs.keys().cloned().collect();
        for id in ids {
            self.flush_tool_input(ts, &id, fresh);
        }
    }
    /// model.ts appendToolInputDelta: buffer, flush early on a line break or 4096 UTF-16 units.
    fn append_tool_input(&mut self, ts: u64, asst: &str, id: &str, frag: &str, fresh: &mut Vec<Value>) {
        if frag.is_empty() {
            return;
        }
        let e = self.tool_bufs.entry(id.to_string()).or_insert_with(|| (asst.to_string(), String::new()));
        e.1.push_str(frag);
        if crate::tool_input_stream::tool_input_delta_should_flush(&e.1) {
            self.flush_tool_input(ts, id, fresh);
        }
    }

    fn push(&mut self, ts: u64, ty: &str, payload: Value, fresh: &mut Vec<Value>) {
        self.seq += 1;
        let ev = json!({
            "eventId": uuid_from(&format!("{}:{}", self.sid, self.seq)), "seq": self.seq, "sessionId": self.sid, "timestamp": ts,
            "traceId": self.trace, "turnId": self.turn_id, "type": ty, "payload": payload,
        });
        if !self.quiet {
            fresh.push(ev.clone());
        }
        self.out.push(ev);
        if self.out.len() > WIRE_RETENTION {
            self.spill.extend(self.out.drain(..WIRE_RETENTION / 4));
        }
    }

    fn flush_batch(&mut self, ts: u64, fresh: &mut Vec<Value>) {
        if self.batch.is_empty() {
            return;
        }
        let b = std::mem::take(&mut self.batch);
        let ok = b.iter().filter(|x| !x.1).count();
        let ids: Vec<&str> = b.iter().map(|x| x.0.as_str()).collect();
        self.push(ts, "tool.updated", json!({"toolCallIds": ids, "successCount": ok, "errorCount": b.len() - ok, "kind": "batch"}), fresh);
    }

    /// Convert one internal event; `meta` supplies the title state for the first turn.
    pub fn feed(&mut self, ev: &Event, meta: &SessionMeta) -> Vec<Value> {
        self.feed_auto(ev, meta.title_is_auto)
    }

    /// `feed` with only what it reads from the session meta (no whole-meta clone per event).
    pub fn feed_auto(&mut self, ev: &Event, title_is_auto: bool) -> Vec<Value> {
        let mut fresh = vec![];
        if !matches!(ev.kind.as_str(), "tool.result" | "tool.started") {
            self.flush_batch(ev.ts, &mut fresh);
        }
        let asst = ev.data["messageId"].as_str().unwrap_or("").to_string();
        match ev.kind.as_str() {
            "turn.started" => {
                self.turn_no += 1;
                self.turn_id = ev.data["turnId"].as_str().map(String::from);
                self.turn_ts = ev.ts;
                self.tool_calls = 0;
                self.requests = 0;
                self.turn_text.clear();
                self.step_text.clear();
                // A continue turn adds no user row, so there is no `message.added` to materialise it from.
                // Holding it as pending would attach the NEXT user send to this turn instead - a row with
                // the right text under the wrong turn.
                self.pending_turn = if ev.data["continue"] == true { None } else { Some(ev.clone()) };
            }
            "message.added" => {
                if let Some(t) = self.pending_turn.take() {
                    let input = ev.data["text"].as_str().unwrap_or("").to_string();
                    let n = self.turn_no;
                    if n == 0 && title_is_auto {
                        let first = crate::text::make_title(&input, 60);
                        self.push(t.ts, "session.titleUpdated", json!({"previousTitle": "", "source": "first_input", "title": first}), &mut fresh);
                    }
                    let q = format!("query_{}", uuid_from(&format!("{}:q{n}", self.sid)));
                    let mut p = json!({"executionStartedAt": t.ts as f64, "turnNumber": n, "input": input, "messageId": ev.data["messageId"], "foregroundExecutionId": format!("runtime_command_{}", n + 1), "queryId": q});
                    // o127: round-trip the send intent's refs onto turn.started so the userInput row
                    // can carry them; absent entirely when the send had none (plain sends unchanged).
                    for k in ["attachments", "conversationQuotes"] {
                        if let Some(v) = ev.data.get(k) { p[k] = v.clone(); }
                    }
                    self.push(t.ts, "turn.started", p, &mut fresh);
                }
            }
            "text.delta" | "reasoning.delta" => {
                if ev.kind == "text.delta" {
                    let t = ev.data["text"].as_str().unwrap_or("");
                    self.turn_text.push_str(t);
                    self.step_text.push_str(t);
                }
                let kind = if ev.kind == "text.delta" { "text_delta" } else { "reasoning_delta" };
                self.push(ev.ts, "model.streaming", json!({"assistantMessageId": asst, "delta": ev.data["text"], "done": false, "kind": kind}), &mut fresh);
            }
            "tool.input.delta" => {
                let id = ev.data["id"].clone();
                self.streamed_inputs.insert(id.as_str().unwrap_or("").to_string());
                let frag = ev.data["fragment"].as_str().unwrap_or("");
                if ev.data["name"].is_string() {
                    // tool_input_start drops any stale buffer for this id (model.ts)
                    self.tool_bufs.remove(id.as_str().unwrap_or(""));
                    self.push(ev.ts, "model.streaming", json!({"assistantMessageId": asst, "delta": "", "done": false, "kind": "tool_input_start", "toolCallId": id, "toolName": ev.data["name"]}), &mut fresh);
                }
                self.append_tool_input(ev.ts, &asst, id.as_str().unwrap_or(""), frag, &mut fresh);
            }
            "tool.call" => {
                self.tool_calls += 1;
                let (id, name, input) = (ev.data["id"].clone(), ev.data["name"].clone(), ev.data["input"].clone());
                let raw = input.to_string();
                let streamed = self.streamed_inputs.remove(id.as_str().unwrap_or(""));
                let mut seq = vec![];
                self.flush_tool_input(ev.ts, id.as_str().unwrap_or(""), &mut fresh);
                if !streamed {
                    seq.push(("tool_input_start", json!({"toolCallId": id, "toolName": name})));
                    seq.push(("tool_input_delta", json!({"toolCallId": id, "delta": raw})));
                }
                seq.push(("tool_input_end", json!({"toolCallId": id})));
                seq.push(("tool_call", json!({"toolCallId": id, "toolName": name, "input": input})));
                for (kind, extra) in seq {
                    let mut p = json!({"assistantMessageId": asst, "delta": "", "done": false, "kind": kind});
                    for (k, v) in extra.as_object().unwrap() {
                        p[k] = v.clone();
                    }
                    self.push(ev.ts, "model.streaming", p, &mut fresh);
                }
                self.push(ev.ts, "tool.updated", json!({"toolCallId": id, "assistantMessageId": asst, "toolName": name, "dependencies": [], "parallelGroupIndex": 0, "canRunParallel": true,
                    "schedule": {"parallelGroups": [[id]], "executionOrder": [id]}, "kind": "scheduled", "inputByteLength": raw.len(), "inputOmitted": true, "inputRef": "model_stream"}), &mut fresh);
            }
            // A retry announcement is a wire event of its own: the bridge reads it by type name, so
            // enrolling it in the session.updated list below would deliver it under a kind no arm matches.
            "model.retry" => {
                self.push(ev.ts, "model.retry", ev.data.clone(), &mut fresh);
            }
            "tool.started" => {
                self.call_ts.insert(ev.data["id"].as_str().unwrap_or("").to_string(), ev.ts);
                self.push(ev.ts, "tool.updated", json!({"toolCallId": ev.data["id"], "toolName": ev.data["name"], "startedAt": ev.ts, "readOnly": false, "sideEffectScope": "workspace", "kind": "started"}), &mut fresh);
            }
            "tool.result" => {
                let id = ev.data["id"].as_str().unwrap_or("").to_string();
                let err = ev.data["isError"].as_bool().unwrap_or(false);
                let content = ev.data["output"].as_str().unwrap_or("");
                let dur = ev.ts.saturating_sub(self.call_ts.remove(&id).unwrap_or(ev.ts));
                // The tool's structured result rides the same object the text does, so a consumer of
                // the v4 row can read a flag like pending_approval instead of sniffing the body.
                let mut result = json!({"success": !err, "content": content, "perf": {"totalMs": dur, "permissionWaitMs": 0}, "truncated": false, "originalBytes": content.len(), "returnedBytes": content.len(), "budgetStrategy": "truncate"});
                if let Some(m) = ev.data.get("meta").filter(|m| !m.is_null()) {
                    result["meta"] = m.clone();
                }
                // A refusal the permission layer produced carries its own stable code (engine's
                // DenyReason). Passed through, not derived from the text: the app matches the code
                // and only falls back to the sentence when an older engine sent none.
                if let Some(c) = ev.data.get("errorCode").and_then(|v| v.as_str()) {
                    result["errorCode"] = json!(c);
                }
                self.push(ev.ts, "tool.updated", json!({"toolCallId": id, "result": result, "duration": dur, "kind": "result"}), &mut fresh);
                self.batch.push((id, err));
                self.turn_text.clear();
            }
            "message.completed" => {
                self.requests += 1;
                let content = std::mem::take(&mut self.step_text);
                // The step's own stop reason (engine.rs `message.completed`); "stop" only for a step that
                // ended before the provider gave one, or for a replayed event written before it existed.
                let stop_reason = ev.data["stopReason"].as_str().unwrap_or("stop");
                // Both were constants here (200_000 and 0) whatever the step did or the model was.
                let window = ev.data["contextWindow"].as_u64().unwrap_or(200_000);
                let calls = ev.data["toolCallCount"].as_u64().unwrap_or(0);
                self.push(ev.ts, "session.updated", json!({"content": content, "contextWindow": window, "querySource": "main_turn", "stopReason": stop_reason, "toolCallCount": calls}), &mut fresh);
            }
            "permission.requested" => {
                let reason = ev.data["detail"].as_str().or(ev.data["title"].as_str()).unwrap_or("").to_string();
                let no_always = ev.data["optionsPolicy"] == "no-always-allow";
                let mut options = vec![json!({"optionId": "allow_once", "kind": "allow_once", "name": "Allow once", "response": {"decision": "allow"}})];
                if !no_always {
                    options.push(json!({"optionId": "allow_session", "kind": "allow_always", "name": "Always allow in this session", "response": {"decision": "allow"}}));
                }
                options.push(json!({"optionId": "deny", "kind": "deny", "name": "Deny", "response": {"decision": "deny"}}));
                let mut p = json!({
                    "requestId": ev.data["requestId"], "toolCallId": ev.data["toolCallId"], "toolName": ev.data["toolName"],
                    "riskLevel": ev.data["riskLevel"].as_str().unwrap_or("medium"), "reason": reason, "input": ev.data.get("input").cloned().unwrap_or(Value::Null), "approvalMode": "user-once",
                    "options": options,
                });
                if let Some(d) = ev.data.get("display").filter(|d| !d.is_null()) {
                    p["display"] = d.clone();
                }
                if no_always {
                    p["optionsPolicy"] = json!("no-always-allow");
                }
                self.push(ev.ts, "permission.requested", p, &mut fresh);
            }
            "title.updated" => {
                self.push(ev.ts, "session.titleUpdated", json!({"previousTitle": ev.data["previousTitle"], "source": ev.data["source"], "title": ev.data["title"]}), &mut fresh);
            }
            "userInput.requested" => {
                self.push(ev.ts, "userInput.requested", json!({"requestId": ev.data["requestId"], "prompt": ev.data["prompt"]}), &mut fresh);
            }
            "userInput.resolved" => {
                let mut p = json!({"requestId": ev.data["requestId"], "value": ev.data["value"], "cancelled": ev.data["cancelled"]});
                // The engine answers an unanswered question itself at its own deadline and marks it
                // (`reason: "auto-resolution"`, engine.rs). This field used to be dropped here, which left
                // the app showing an empty answer it could not tell from one the person had given. Absent on
                // a real answer, so it stays off the payload rather than riding as null.
                if let Some(r) = ev.data.get("reason").filter(|r| !r.is_null()) {
                    p["reason"] = r.clone();
                }
                self.push(ev.ts, "userInput.resolved", p, &mut fresh);
            }
            "permission.resolved" => {
                self.push(ev.ts, "permission.resolved", json!({"requestId": ev.data["requestId"], "toolCallId": ev.data["toolCallId"], "decision": ev.data["decision"]}), &mut fresh);
            }
            "turn.completed" | "turn.interrupted" | "turn.error" => {
                self.flush_all_tool_inputs(ev.ts, &mut fresh);
                let u: Usage = serde_json::from_value(ev.data["usage"].clone()).unwrap_or_default();
                let steps = ev.data["steps"].as_u64().unwrap_or(self.requests);
                if ev.kind == "turn.error" {
                    // Forward the error-code siblings the engine emits with turn.error: the v4 bridge
                    // words the app's error banner from them (kind/retryable/permanent). Dropping them
                    // here left the banner on its "failed" fallback for every real turn failure.
                    self.push(ev.ts, "turn.failed", json!({
                        "error": {"type": "execution_error", "message": ev.data["error"].as_str().unwrap_or("turn failed"), "retryable": false},
                        "errorKind": ev.data["errorKind"].as_str().unwrap_or("failed"),
                        "errorRetryable": ev.data["errorRetryable"].as_bool().unwrap_or(false),
                        "errorPermanent": ev.data["errorPermanent"].as_bool().unwrap_or(true),
                        // The failed turn's own timing. Without it the only turn length the pane ever had
                        // was the one it watched live; a reloaded failed turn had no start and no end.
                        "executionStartedAt": self.turn_ts,
                        "executionEndedAt": ev.ts,
                        "duration": ev.ts.saturating_sub(self.turn_ts),
                        "turnPhase": "awaiting_model_response"
                    }), &mut fresh);
                } else {
                    let result = if ev.kind == "turn.interrupted" { "cancelled" } else { "success" };
                    let response = self.turn_text.clone();
                    let (calls, dur) = (self.tool_calls, ev.ts.saturating_sub(self.turn_ts));
                    self.push(ev.ts, "turn.completed", json!({"response": response, "tokenCount": u.input_tokens + u.output_tokens, "usage": tok_usage(&u, steps),
                        "toolCallCount": calls, "historyRoundCount": steps, "duration": dur,
                        // both ends of the turn, so a turn row can be rebuilt after a reload instead of
                        // only being timed by whatever watched it live
                        "executionStartedAt": self.turn_ts, "executionEndedAt": ev.ts, "resultType": result,
                        "cacheStats": {"totalMessages": 0, "cachedMessages": 0, "lastCacheHit": false}}), &mut fresh);
                }
            }
            // Memory writes (engine/memwrite.rs:55 `memory.proposed`, :88 `memory.updated`, :99
            // `memory.rejected`, :116 `memory.undone`). They keep their own types instead of riding
            // `session.updated` because a proposal is a question with an answer: the client has to
            // tell it apart from telemetry to show it and reply. The recorded CLI wire has no memory
            // events, and upstream (zai-org/ZCode @ 82a618d43999f50b22115cfba5d602ec2c6b9e8b)
            // writes memory from a memory-agent loop with no proposal or approval flow at all, so
            // these types and the `proposal` wrapper are ours, not the reference's.
            "memory.proposed" | "memory.rejected" | "memory.undone" => {
                let ty = ev.kind.clone();
                self.push(ev.ts, &ty, json!({"proposal": ev.data}), &mut fresh);
            }
            "memory.updated" => {
                // memwrite.rs emits {proposal, undoable}: the written proposal and whether undo applies.
                self.push(ev.ts, "memory.updated", json!({"proposal": ev.data["proposal"], "undoable": ev.data["undoable"]}), &mut fresh);
            }
            "todos.updated" | "goal.updated" | "context.cleared" | "history.context" | "compact.started" | "compact.completed" | "compact.failed" | "context.estimate" | "queue.updated" | "input.steered" | "input.blocked" | "input.dropped" | "hook.result" | "model.error" | "mcp-apps.toolResult" | "session.historyImported" | "instructions.changed" | "skills.live" | "subagent.directive" | "subagent.reportFailed" | "subagent.handoffFailed" | "tool.argsInvalid" | "model.switchQueued" | "model.switchApplied" | "model.switchFailed" | "model.switchCancelled" | "model.switchSuperseded" | "subagent.started" | "subagent.progress" | "subagent.finished" | "message.discarded" | "turn.notice" => {
                let kind = ev.kind.replace('.', "_");
                self.push(ev.ts, "session.updated", json!({"kind": kind, "detail": ev.data}), &mut fresh);
            }
            other => self.note_unrouted(other),
        }
        fresh
    }

    /// A kind with no route and no declared silence used to disappear here with nothing to notice.
    /// It is recorded, and in a test it fails: a new engine event has to be projected or declared
    /// silent with a reason, and the difference must not be a memory.
    fn note_unrouted(&mut self, kind: &str) {
        if SILENT_KINDS.iter().any(|(k, _)| *k == kind) {
            return;
        }
        if !self.unrouted.iter().any(|k| k == kind) && self.unrouted.len() < 64 {
            self.unrouted.push(kind.to_string());
        }
        #[cfg(test)]
        panic!("event kind {kind:?} has no route and no declared silence: project it, or add it to SILENT_KINDS with the reason it is silent");
    }
}

/// All retained wire events of the session.
pub fn events(s: &Arc<Session>) -> Vec<Value> {
    s.wire.lock().unwrap_or_else(|e| e.into_inner()).out.clone()
}

// ---------------------------------------------------------------- dispatch

fn s_of<'a>(p: &'a Value) -> Result<&'a str, RpcError> {
    p.get("sessionId").or_else(|| p.get("id")).and_then(Value::as_str).ok_or_else(|| RpcError::invalid("sessionId is required"))
}

fn fix_err(mut e: RpcError, sid: Option<&str>) -> RpcError {
    if e.code == RpcError::NOT_FOUND {
        e.message = format!("Session is not active: {}", sid.unwrap_or(""));
    }
    e
}

impl Engine {
    /// The CLI-compatible surface. Same method names as `handle`, CLI result shapes.
    pub fn handle_wire(&self, method: &str, p: Value) -> Result<Value, RpcError> {
        let sid = p.get("sessionId").or_else(|| p.get("id")).and_then(Value::as_str).map(String::from);
        let snap = |this: &Engine, id: &str| -> Result<Value, RpcError> { Ok(snapshot(this, &this.get(id)?)) };
        let r = (|| -> Result<Value, RpcError> {
            match method {
                "session/create" => {
                    let mut p2 = p.clone();
                    if p2.get("sessionId").is_none() {
                        p2["sessionId"] = json!(new_session_id());
                    }
                    if let Some(l) = p2.pointer("/model/options/reasoningLevel").and_then(Value::as_str) {
                        p2["thoughtLevel"] = json!(l);
                    }
                    let v = self.handle(method, p2)?;
                    let id = v.get("sessionId").and_then(Value::as_str).map(String::from).or_else(|| v.pointer("/session/sessionId").and_then(Value::as_str).map(String::from)).ok_or_else(|| RpcError::new(RpcError::INTERNAL, "no session id"))?;
                    snap(self, &id)
                }
                // The badge tap: pause one question's countdown. The clock lives in the engine, so
                // this is the only surface that can stop it - a client that hid a countdown the engine
                // was still running would be a worse lie than no snooze at all. `snoozed: false` with
                // the state as it stands is the honest answer for a prompt that is not waiting: already
                // snoozed, queued behind the head, answered, expired, or a permission prompt, which
                // never registers a slot in the first place.
                "interaction/snoozeAutoResolution" => {
                    let id = p
                        .get("requestId")
                        .or_else(|| p.get("interactionId"))
                        .and_then(Value::as_str)
                        .ok_or_else(|| RpcError::new(RpcError::INVALID_PARAMS, "requestId"))?
                        .to_string();
                    let reg = &self.0.cfg.auto_resolution;
                    let snoozed = reg.snooze_one(&id);
                    Ok(json!({"snoozed": snoozed, "state": reg.state_of(&id).map(|s| s.to_json())}))
                }
                "session/resume" | "session/read" => {
                    if method == "session/resume" {
                        self.handle(method, p.clone()).map_err(|e| fix_err(e, sid.as_deref()))?;
                    }
                    snap(self, s_of(&p)?)
                }
                "session/setModel" | "session/setMode" | "session/setPlanEnabled" | "session/setThoughtLevel" => {
                    if method == "session/setThoughtLevel" {
                        let s = self.get(s_of(&p)?)?;
                        let l = p.get("thoughtLevel").or_else(|| p.get("level")).and_then(Value::as_str).unwrap_or("");
                        let m = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        if !level_allowed(self, &m, l) {
                            return Err(RpcError::invalid(format!("Unsupported reasoning level: {l}")));
                        }
                    }
                    self.handle(method, p.clone())?;
                    snap(self, s_of(&p)?)
                }
                "session/goal" => goal_session(self, &p),
                "session/debug" => session_debug(self, &p),
                "session/requestRuntimePreferences" => runtime_preferences(self, &p),
                "session/send" => {
                    let h = self.handle(method, p.clone())?;
                    let s = self.get(s_of(&p)?)?;
                    let mut out = json!({"accepted": true, "sessionId": s_of(&p)?, "stateRevision": revision(&s)});
                    for k in ["queued", "queueItemId", "turnId"] {
                        if let Some(v) = h.get(k) {
                            out[k] = v.clone();
                        }
                    }
                    Ok(out)
                }
                "session/stop" => {
                    self.handle(method, p.clone())?;
                    Ok(json!({}))
                }
                "session/close" => {
                    self.handle(method, p.clone())?;
                    Ok(json!({"closed": true}))
                }
                "session/messages" => {
                    let s = self.get(s_of(&p)?)?;
                    let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    let msgs = self.all_messages(&s);
                    Ok(json!({"messages": messages_u(&meta, &msgs, Style::Messages, &step_usages(&s.events.lock().unwrap_or_else(|e| e.into_inner())))}))
                }
                "session/events" | "session/event" | "session/subscribe" => {
                    let s = self.get(s_of(&p)?)?;
                    let after = p.get("afterSeq").and_then(Value::as_u64).unwrap_or(0);
                    let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(1000) as usize;
                    let resident = events(&s);
                    let first = resident.first().and_then(|e| e["seq"].as_u64()).unwrap_or(0);
                    let mut v: Vec<Value> = vec![];
                    let mut unparsed = 0usize;
                    if first > after + 1 {
                        // the window starts later than asked for: read the evicted rows back from the store
                        let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
                        if let Some((rows, bad)) = self.0.cfg.store.read_wire_counted(&sid, after, limit) {
                            v = rows;
                            unparsed = bad;
                        }
                    }
                    let want = limit.saturating_sub(v.len());
                    let last = v.last().and_then(|e| e["seq"].as_u64()).unwrap_or(after);
                    v.extend(resident.into_iter().filter(|e| e["seq"].as_u64().unwrap_or(0) > last).take(want));
                    // A replay that starts above `afterSeq` is short because the spill is bounded, and a
                    // replay with `unparsed > 0` is short because lines were damaged. Both are stated here
                    // so a client can tell a truncated window from a complete one instead of inferring it
                    // from the first seq it happens to receive.
                    let first_seq = v.first().and_then(|e| e["seq"].as_u64());
                    let event_seq = s.wire.lock().unwrap_or_else(|e| e.into_inner()).total();
                    Ok(json!({"events": v, "firstSeq": first_seq, "eventSeq": event_seq, "unparsed": unparsed}))
                }
                "session/usage" => {
                    let s = self.get(s_of(&p)?)?;
                    let m = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    let reqs = s.events.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|e| e.kind == "message.completed").count();
                    Ok(json!({"sessionId": m.session_id, "totalTokens": m.usage.input_tokens + m.usage.output_tokens, "inputTokens": m.usage.input_tokens,
                        "outputTokens": m.usage.output_tokens, "reasoningTokens": m.usage.reasoning_tokens, "cacheCreationTokens": m.usage.cache_creation,
                        "cacheReadTokens": m.usage.cache_read_tokens, "modelRequestCount": reqs, "modelErrorCount": 0,
                        "inputBaselineBySource": {"main_turn": m.usage.input_tokens}}))
                }
                "session/list" => {
                    let v = self.handle(method, p.clone())?;
                    let items: Vec<Value> = v["sessions"].as_array().cloned().unwrap_or_default().iter().map(|x| {
                        let id = x["sessionId"].as_str().unwrap_or("");
                        match self.get(id) {
                            Ok(s) => {
                                let m = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
                                let st = *s.status.lock().unwrap_or_else(|e| e.into_inner());
                                list_item(&m, st)
                            }
                            Err(_) => x.clone(),
                        }
                    }).collect();
                    Ok(json!({"sessions": items}))
                }
                "session/fork" => {
                    // v4 result already carries {forkedSessionId, ..., snapshot}; pass it through.
                    let v = self.handle(method, p.clone())?;
                    Ok(v)
                }
                _ => self.handle(method, p.clone()),
            }
        })();
        r.map_err(|e| {
            let mut e = fix_err(e, sid.as_deref());
            if e.code == RpcError::METHOD_NOT_FOUND {
                e.message = format!("Method not found: {method}");
            }
            e
        })
    }
}

/// Translate an engine notification to the CLI's notification name/shape.
pub fn notification(method: &str, params: &Value) -> Option<(String, Value)> {
    match method {
        "state/updated" => {
            let sid = params["sessionId"].clone();
            let st = match params["status"].as_str() {
                Some("waitingPermission") => "waiting_permission",
                Some("running") => "running",
                _ => "idle",
            };
            Some(("state.updated".into(), json!({"patch": {"status": st}, "reason": if st == "running" { "prompt_started" } else { "turn_finished" }, "revision": now_ms(), "scope": "session", "sessionId": sid,
                "type": "state.updated", "workspace": Value::Null})))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- session/goal

fn format_goal_changed(title: &str, g: &Value) -> String {
    let mut lines = vec![title.to_string(), format!("Objective: {}", g["objective"].as_str().unwrap_or(""))];
    if g.get("tokensUsed").map_or(false, |v| !v.is_null()) || g.get("tokenBudget").map_or(false, |v| !v.is_null()) {
        let budget = g["tokenBudget"].as_u64().map(|b| b.to_string()).unwrap_or_else(|| "none".into());
        lines.push(format!("Usage: {} tokens / {}", g["tokensUsed"].as_u64().unwrap_or(0), budget));
    }
    if let Some(t) = g.get("timeUsedSeconds").filter(|v| !v.is_null()) {
        lines.push(format!("Time: {} seconds", t.as_u64().map(|n| n.to_string()).unwrap_or_else(|| t.to_string())));
    }
    lines.join("\n")
}

fn format_goal_summary(g: Option<&Value>) -> String {
    match g {
        None => "No goal is set. Use /goal <objective> to set one.".into(),
        Some(g) => format_goal_changed(&format!("Goal {}", g["status"].as_str().unwrap_or("")), g),
    }
}

const PLAN_GOAL_NOTE: &str = "Plan mode \u{4e0b}\u{5df2}\u{8bb0}\u{5f55} goal\u{ff0c}\u{4f46}\u{4e0d}\u{4f1a}\u{81ea}\u{52a8}\u{7ee7}\u{7eed}\u{3002}";

/// `session/goal` (reference `goalSession`): show / set / replace / pause / resume / clear.
fn goal_session(e: &Engine, p: &Value) -> Result<Value, RpcError> {
    let o = p.as_object().ok_or_else(|| RpcError::invalid("params must be an object"))?;
    for k in o.keys() {
        if !["sessionId", "inputId", "action", "objective", "expectedRevision"].contains(&k.as_str()) {
            return Err(RpcError::invalid(format!("Unrecognized key: {k}")));
        }
    }
    let id = s_of(p)?.to_string();
    let action = o.get("action").and_then(Value::as_str).ok_or_else(|| RpcError::invalid("action is required"))?;
    if !["show", "set", "replace", "pause", "resume", "clear"].contains(&action) {
        return Err(RpcError::invalid(format!("Invalid action: {action}")));
    }
    if o.get("objective").map_or(false, |v| !v.is_string()) || o.get("expectedRevision").map_or(false, |v| v.as_u64().is_none()) {
        return Err(RpcError::invalid("objective must be a string and expectedRevision a non-negative integer"));
    }
    let s = e.get(&id).map_err(|x| fix_err(x, Some(&id)))?;
    if let Some(exp) = o.get("expectedRevision").and_then(Value::as_u64) {
        let actual = revision(&s);
        if exp != actual {
            let mut er = RpcError::new(-32009, "Session state revision mismatch");
            er.data = Some(json!({"actualRevision": actual, "expectedRevision": exp}));
            return Err(er);
        }
    }
    if action != "pause" && e.turn_running(&id) {
        return Err(RpcError::new(-32010, "Cannot manage goals while a prompt is running"));
    }
    let goal = |s: &Arc<Session>| s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.clone();
    let done = |e: &Engine, response: String, started: bool| -> Result<Value, RpcError> {
        Ok(json!({"response": response, "snapshot": snapshot(e, &e.get(&id)?), "startedTurn": started}))
    };
    match action {
        "show" => done(e, format_goal_summary(goal(&s).as_ref()), false),
        "pause" => {
            if goal(&s).is_none() {
                return done(e, "No goal to pause.".into(), false);
            }
            e.pause_goal(&id)?;
            done(e, String::new(), false)
        }
        "resume" => {
            if goal(&s).is_none() {
                return done(e, "No goal to resume.".into(), false);
            }
            let plan = { let m = s.meta.lock().unwrap_or_else(|e| e.into_inner()); m.mode == crate::types::Mode::Plan || m.plan_enabled };
            let g = e.activate_goal(&id)?.unwrap_or(Value::Null);
            let mut resp = format_goal_changed("Goal resumed", &g);
            if plan {
                resp = format!("{resp}\n\n{PLAN_GOAL_NOTE}");
                return done(e, resp, false);
            }
            e.continue_goal_turn(&id, g["objective"].as_str().unwrap_or(""))?;
            done(e, resp, true)
        }
        "clear" => {
            let cleared = e.clear_goal(&id)?;
            done(e, if cleared { "Goal cleared." } else { "No goal to clear." }.into(), false)
        }
        _ => {
            let objective = o.get("objective").and_then(Value::as_str).unwrap_or("").trim().to_string();
            if objective.is_empty() {
                let msg = if action == "replace" { "Usage: /goal replace <objective>" } else { "Usage: /goal <objective>" };
                return done(e, msg.into(), false);
            }
            let plan = { let m = s.meta.lock().unwrap_or_else(|e| e.into_inner()); m.mode == crate::types::Mode::Plan || m.plan_enabled };
            e.set_goal_record(&s, &id, &objective);
            let g = goal(&s).unwrap_or(Value::Null);
            let mut resp = format_goal_changed("Goal active", &g);
            if plan {
                resp = format!("{resp}\n\n{PLAN_GOAL_NOTE}");
                return done(e, resp, false);
            }
            e.continue_goal_turn(&id, &objective)?;
            done(e, resp, true)
        }
    }
}

// ---------------------------------------------------------------- session/debug, runtime preferences

/// `session/debug` (`sessionDebugSnapshotSchema`): per-request usage rounds, the model request
/// lifecycle entries and the aggregate cache hit rate. Unknown timings stay null.
fn session_debug(e: &Engine, p: &Value) -> Result<Value, RpcError> {
    let o = p.as_object().ok_or_else(|| RpcError::invalid("params must be an object"))?;
    if o.keys().any(|k| k != "sessionId") || o.get("sessionId").and_then(Value::as_str).map_or(true, str::is_empty) {
        return Err(RpcError::invalid("Invalid session debug params"));
    }
    let id = s_of(p)?.to_string();
    let s = e.get(&id).map_err(|x| fix_err(x, Some(&id)))?;
    let mut rounds = vec![];
    let (mut req_count, mut total_in, mut total_cache) = (0u64, 0u64, 0u64);
    for ev in s.events.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|ev| ev.kind == "usage") {
        let Ok(u) = serde_json::from_value::<Usage>(ev.data["usage"].clone()) else { continue };
        let hit = (u.input_tokens > 0).then(|| u.cache_read_tokens as f64 / u.input_tokens as f64);
        if hit.is_some() {
            req_count += 1;
            total_in += u.input_tokens;
            total_cache += u.cache_read_tokens;
        }
        let rid = ev.data["messageId"].as_str().unwrap_or("").to_string();
        rounds.push(json!({"eventKey": format!("usage:{}", ev.seq), "requestId": rid, "requestIndex": rounds.len(), "recordedAt": ev.ts,
            "usage": {"inputTokens": u.input_tokens, "outputTokens": u.output_tokens, "totalTokens": u.input_tokens + u.output_tokens,
                      "reasoningTokens": u.reasoning_tokens, "cachedInputTokens": u.cache_read_tokens},
            "hitRate": hit, "generationDurationMs": Value::Null, "tokensPerSecond": Value::Null}));
    }
    let skip = rounds.len().saturating_sub(200);
    let rounds: Vec<Value> = rounds.into_iter().skip(skip).collect();
    let net: Vec<Value> = s.debug_net.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect();
    let cache = if req_count > 0 {
        json!({"hitRateRequestCount": req_count, "totalInputTokens": total_in, "totalCacheReadTokens": total_cache,
               "hitRate": if total_in > 0 { json!(total_cache as f64 / total_in as f64) } else { Value::Null }})
    } else {
        Value::Null
    };
    Ok(json!({"sessionId": id, "rounds": rounds, "networkEntries": net, "cache": cache}))
}

/// `session/requestRuntimePreferences` (host-answered in the reference). Strict params, result
/// with the schema defaults applied.
fn runtime_preferences(e: &Engine, p: &Value) -> Result<Value, RpcError> {
    let bad = || RpcError::invalid("Invalid session runtime preferences request params");
    let o = p.as_object().ok_or_else(bad)?;
    let scope = o.get("scope").and_then(Value::as_str).ok_or_else(bad)?;
    let sid = o.get("sessionId").and_then(Value::as_str).filter(|x| !x.is_empty()).ok_or_else(bad)?;
    if o.keys().any(|k| k != "scope" && k != "sessionId") || !["runtime-materialization", "user-execution"].contains(&scope) {
        return Err(bad());
    }
    e.get(sid).map_err(|x| fix_err(x, Some(sid)))?;
    // The question switch answers from the live registry, not from a constant: the settings route can change it
    // under a running engine, and an RPC that says "true" whatever the person chose is a lie the app cannot see.
    let r = json!({"askUserQuestionAutoResolutionEnabled": e.auto_resolution().is_enabled(), "nativeSearchEnhancementsEnabled": true, "memoryEnabled": true,
        "toolSearchMode": "off", "modelContextBudgetStrategy": "preflight-v1", "subagentRuntimeConfigEnabled": false});
    Ok(r)
}

#[cfg(test)]
mod routing_tests {
    use super::*;

    fn ev(kind: &str, data: Value) -> Event {
        Event { seq: 1, ts: 5, kind: kind.to_string(), data }
    }

    #[test]
    fn an_auto_resolved_question_keeps_its_reason() {
        // The engine answers an unanswered question itself at its deadline and says so with
        // `reason: "auto-resolution"` (engine.rs). Dropping the field here left the app unable to tell
        // that from an empty answer somebody gave - an answer nobody gave, reading as one that was.
        let mut w = WireConv::new("s1");
        let out = w.feed_auto(&ev("userInput.resolved", json!({"requestId": "r1", "value": {"answers": {}}, "cancelled": false, "reason": "auto-resolution"})), false);
        let e = out.iter().find(|v| v["type"] == "userInput.resolved").expect("the resolution reaches the client");
        assert_eq!(e["payload"]["reason"], json!("auto-resolution"), "{out:?}");
        // A real answer carries no reason, and must not gain a null one: a field that is always present
        // and usually null is a field the app will read as "auto" when it is not.
        let mut w2 = WireConv::new("s1");
        let out2 = w2.feed_auto(&ev("userInput.resolved", json!({"requestId": "r2", "value": {"answers": {"q": "a"}}, "cancelled": false})), false);
        let e2 = out2.iter().find(|v| v["type"] == "userInput.resolved").expect("the resolution reaches the client");
        assert!(e2["payload"].get("reason").is_none(), "no reason means the person answered: {out2:?}");
    }

    #[test]
    fn a_retry_announcement_is_a_wire_event_of_its_own() {
        // Not a session.updated kind: the bridge matches the wire type by name, and a kind it does not
        // know is a retry the client never hears about.
        let mut w = WireConv::new("s1");
        let out = w.feed_auto(&ev("model.retry", json!({"turnId": "t1", "delayMs": 180000, "nextAttempt": 2, "reason": "rate limited", "maxAttempts": 11})), false);
        let e = out.iter().find(|v| v["type"] == "model.retry").expect("the retry is its own wire event");
        assert_eq!(e["payload"]["nextAttempt"], json!(2));
        assert_eq!(e["payload"]["maxAttempts"], json!(11));
    }

    #[test]
    fn a_compacting_session_reaches_the_client_as_an_update() {
        // The arm makes it routable, not visible: no client reads compact.* yet, and a reader is owed.
        let mut w = WireConv::new("s1");
        let out = w.feed_auto(&ev("compact.started", json!({"turnId": "t1"})), false);
        assert!(out.iter().any(|v| v["type"] == "session.updated" && v["payload"]["kind"] == "compact_started"), "{out:?}");
    }

    #[test]
    fn a_discarded_stream_reaches_the_client() {
        // Stream recovery drops a partial answer before re-issuing the step (engine.rs). The client has to
        // hear it: the row it is drawing is removed by the bridge, and without the route the partial would
        // stay on screen and the recovered answer would appear after it.
        let mut w = WireConv::new("s1");
        let out = w.feed_auto(&ev("message.discarded", json!({"messageId": "m1", "discardedChars": 11})), false);
        assert!(
            out.iter().any(|v| v["type"] == "session.updated"
                && v["payload"]["kind"] == "message_discarded"
                && v["payload"]["detail"]["messageId"] == "m1"),
            "{out:?}"
        );
    }

    #[test]
    fn a_running_childs_progress_reaches_the_client() {
        // The subagent strip's lastTool has no other live path: the engine emits this once per second
        // per running child (engine/subwatch.rs:148) and the bridge unfolds the folded kind back to
        // `subagent.progress`. Drop the arm and this panics as an unrouted kind.
        let mut w = WireConv::new("s1");
        let out = w.feed_auto(&ev("subagent.progress", json!({"childSessionId": "ses_c", "tool": "Bash"})), false);
        assert!(
            out.iter().any(|v| v["type"] == "session.updated"
                && v["payload"]["kind"] == "subagent_progress"
                && v["payload"]["detail"]["tool"] == "Bash"),
            "{out:?}"
        );
    }

    #[test]
    #[should_panic(expected = "has no route")]
    fn an_unrouted_kind_fails_a_test_instead_of_vanishing() {
        let mut w = WireConv::new("s1");
        w.feed_auto(&ev("not.a.real.kind", json!({})), false);
    }

    #[test]
    fn every_silent_kind_names_the_reason_it_is_silent() {
        for (kind, why) in SILENT_KINDS {
            assert!(!kind.is_empty());
            assert!(why.len() > 20, "{kind} must say why it is silent, not only that it is: {why:?}");
        }
    }
}
