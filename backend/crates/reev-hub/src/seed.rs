//! Cold-start conversation seed: rebuilds a session's v4 rows from the engine's persisted events, through the same
//! `V4Bridge` the live stream uses, so a relaunched app opens its saved sessions with their history instead of an
//! empty pane. Used as `HubConfig::provider`.
use reev_protocol::hub::SessionProvider;
use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
use reev_protocol::services::ServiceRegistry;
use reev_protocol::v4_bridge::V4Bridge;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

pub struct EngineSeedProvider {
    services: ServiceRegistry,
}

impl EngineSeedProvider {
    pub fn new(services: ServiceRegistry) -> Self {
        Self { services }
    }

    fn messages(&self, sid: &str) -> Option<Vec<Value>> {
        let r = self.services.dispatch("host/zcode-session/readSessionMessages", json!({"sessionId": sid}))?.ok()?;
        r.as_array().cloned().or_else(|| r.get("messages").and_then(Value::as_array).cloned())
    }
}

/// Streaming text is never persisted as events (only the final messages are), so history is rebuilt from the saved
/// messages: each real user message starts a turn, the assistant parts become the same envelopes the live stream
/// emits, and the whole list goes through `V4Bridge` like a live turn.
pub fn envelopes_from_messages(msgs: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    let mut seq = 0u64;
    let mut turn = 0u64;
    let mut open = false;
    let mut last_ts = 0u64;
    let mut push = |out: &mut Vec<Value>, ty: &str, turn: u64, ts: u64, payload: Value| {
        seq += 1;
        out.push(json!({"seq": seq, "timestamp": ts, "turnId": format!("turn_{turn}"), "type": ty, "payload": payload}));
    };
    for m in msgs {
        let info = &m["info"];
        let ts = info["time"]["created"].as_u64().unwrap_or(last_ts);
        last_ts = ts;
        let parts = m["parts"].as_array().cloned().unwrap_or_default();
        match info["role"].as_str() {
            Some("user") => {
                if info["semantics"]["origin"].as_str().is_some_and(|o| o != "real_user") {
                    continue;
                }
                let text: String = parts.iter().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("");
                if text.is_empty() {
                    continue;
                }
                if open {
                    push(&mut out, "turn.completed", turn, ts, json!({"resultType": "success"}));
                }
                turn += 1;
                open = true;
                push(&mut out, "turn.started", turn, ts, json!({"input": text}));
            }
            Some("assistant") if open => {
                for p in &parts {
                    match p["type"].as_str() {
                        Some(k @ ("text" | "reasoning")) => {
                            let t = p["text"].as_str().unwrap_or("");
                            if !t.is_empty() {
                                let kind = if k == "text" { "text_delta" } else { "reasoning_delta" };
                                push(&mut out, "model.streaming", turn, ts, json!({"kind": kind, "delta": t, "done": false}));
                            }
                        }
                        Some("tool") => {
                            let id = p["callId"].as_str().unwrap_or("");
                            let st = &p["state"];
                            push(&mut out, "model.streaming", turn, ts, json!({"kind": "tool_call", "toolCallId": id, "toolName": p["tool"], "input": st["input"]}));
                            let status = st["status"].as_str().unwrap_or("");
                            if status == "completed" || status == "error" {
                                let content = match &st["output"] {
                                    Value::String(s) => s.clone(),
                                    Value::Null => String::new(),
                                    o => o.to_string(),
                                };
                                push(&mut out, "tool.updated", turn, ts, json!({"kind": "result", "toolCallId": id, "result": {"success": status == "completed", "content": content}}));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if open {
        push(&mut out, "turn.completed", turn, last_ts, json!({"resultType": "success"}));
    }
    out
}

/// Pure: fold the saved messages of `sid` into a seed.
pub fn seed_from_messages(sid: &str, msgs: &[Value]) -> SessionSeed {
    let bridge = V4Bridge::new();
    let mut p = ConversationPublisher::new(SessionSeed::empty(sid), "seed".into(), PublisherOptions::default());
    let now = Instant::now();
    for ev in &envelopes_from_messages(msgs) {
        let params = json!({"sessionId": sid, "event": ev});
        let last = p.rows().iter().rev().find_map(|r| {
            (r.kind == reev_protocol::frame::RowKind::UserInput).then(|| r.rest.get("text").and_then(Value::as_str).map(str::to_string)).flatten()
        });
        if let Some((_, batches)) = bridge.map(&params, p.next_row_id(), last.as_deref()) {
            for b in batches {
                let _ = p.ingest(b, false, now);
            }
        }
    }
    let snap = p.snapshot();
    let mut seed = SessionSeed::empty(sid);
    seed.rows = snap.rows.window.clone();
    seed.state = snap.state.clone();
    seed.revision = snap.revision;
    // A turn cut off by a kill never wrote its end event: nothing is running after a relaunch.
    let running = seed.state.get("control").and_then(|c| c["phase"].as_str()) == Some("running");
    if running {
        if let Some(c) = seed.state.get_mut("control") {
            c["phase"] = json!("idle");
            c["canStop"] = json!(false);
            c["activeWorks"] = json!([]);
        }
    }
    for r in seed.rows.iter_mut() {
        if r.rest.get("state").and_then(Value::as_str) == Some("streaming") {
            r.rest.insert("state".into(), json!("done"));
        }
    }
    seed
}

impl SessionProvider for EngineSeedProvider {
    /// Unknown to the engine: an empty seed (a brand-new id the client is about to create), as before.
    fn load(&self, sid: &str) -> Option<SessionSeed> {
        match self.messages(sid) {
            Some(m) if !m.is_empty() => Some(seed_from_messages(sid, &m)),
            _ => Some(SessionSeed::empty(sid)),
        }
    }
}

pub fn engine_seed_provider(services: ServiceRegistry) -> Arc<dyn SessionProvider> {
    Arc::new(EngineSeedProvider::new(services))
}
