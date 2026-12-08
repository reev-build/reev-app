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

    /// The engine's queue as the v4 command reports it: `{items, running, followupMode, autoDrain}`. A failure
    /// here is not a reason to withhold the history, so it yields None and the seed keeps its empty queue.
    fn queue(&self, sid: &str) -> Option<Value> {
        self.services.dispatch("host/zcode-session/queueList", json!({"sessionId": sid}))?.ok()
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
    // A turn whose saved messages leave work unsettled was cut off by a kill, not finished. Closing it as a
    // success would be a claim about the past the record does not support.
    let mut open_unsettled = false;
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
                    close_turn(&mut push, &mut out, turn, ts, open_unsettled);
                }
                turn += 1;
                open = true;
                open_unsettled = false;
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
                            if status != "completed" && status != "error" {
                                open_unsettled = true;
                            }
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
        close_turn(&mut push, &mut out, turn, last_ts, open_unsettled);
    }
    out
}

/// End the open turn the way its own record says it ended. Only a turn whose tool work all settled is a success;
/// anything left running was cut off.
fn close_turn(
    push: &mut impl FnMut(&mut Vec<Value>, &str, u64, u64, Value),
    out: &mut Vec<Value>,
    turn: u64,
    ts: u64,
    unsettled: bool,
) {
    if unsettled {
        push(out, "turn.interrupted", turn, ts, json!({"resultType": "interrupted"}));
    } else {
        push(out, "turn.completed", turn, ts, json!({"resultType": "success"}));
    }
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
    normalize_cut_off_turn(&mut seed);
    for r in seed.rows.iter_mut() {
        if r.rest.get("state").and_then(Value::as_str) == Some("streaming") {
            r.rest.insert("state".into(), json!("done"));
        }
    }
    seed
}

/// A seed whose state still says `running` describes a turn that was cut off: nothing runs after a relaunch, but
/// "idle" would say it never ran, which the record cannot support either. It ended interrupted, and nothing may be
/// stopped or shown as active work. `envelopes_from_messages` already closes every turn it builds, so this covers a
/// seed whose state came from anywhere else - a seed is a public shape, and the next source of one must not be able
/// to reintroduce "idle".
pub fn normalize_cut_off_turn(seed: &mut SessionSeed) {
    let running = seed.state.get("control").and_then(|c| c["phase"].as_str()) == Some("running");
    if running {
        if let Some(c) = seed.state.get_mut("control") {
            c["phase"] = json!("completedInterrupted");
            c["canStop"] = json!(false);
            c["activeWorks"] = json!([]);
        }
    }
}

impl SessionProvider for EngineSeedProvider {
    /// Unknown to the engine: an empty seed (a brand-new id the client is about to create), as before.
    fn load(&self, sid: &str) -> Option<SessionSeed> {
        let mut seed = match self.messages(sid) {
            Some(m) if !m.is_empty() => seed_from_messages(sid, &m),
            _ => SessionSeed::empty(sid),
        };
        // A pending steer has no row: it lives in the engine's queue until the turn consumes it, and the
        // `queue.updated` that carried it fired before a late subscriber was listening. The snapshot is the only
        // place that client can learn about it, so the queue rides the seed instead of waiting for the next
        // event - which is the drain, i.e. the moment the guide stops being pending.
        if let Some(q) = self.queue(sid) {
            let items = q.get("items").cloned().unwrap_or_else(|| json!([]));
            let length = items.as_array().map(|a| a.len()).unwrap_or(0);
            seed.state.insert(
                "queue".into(),
                json!({
                    "items": items,
                    "autoDrain": q.get("autoDrain").cloned().unwrap_or_else(|| json!(true)),
                    "length": length,
                }),
            );
        }
        Some(seed)
    }
}

pub fn engine_seed_provider(services: ServiceRegistry) -> Arc<dyn SessionProvider> {
    Arc::new(EngineSeedProvider::new(services))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_protocol::services::{Service, ServiceRegistry, SvcResult};

    /// The two commands the seed provider asks the engine for. Everything else about a session is rebuilt from
    /// its messages, so the stub only has to answer those.
    struct Stub;
    impl Service for Stub {
        fn channel(&self) -> &'static str {
            "zcode-session"
        }
        fn commands(&self) -> &'static [&'static str] {
            &["queueList", "readSessionMessages"]
        }
        fn call(&self, command: &str, _p: Value) -> SvcResult {
            match command {
                "readSessionMessages" => Ok(json!([{
                    "info": {"role": "user", "time": {"created": 1}, "semantics": {"origin": "real_user"}},
                    "parts": [{"type": "text", "text": "hi"}]
                }])),
                // The item's `delivery` is an object on the wire - `{requested, admitted, fallbackReasonCode?}`
                // (packages/shared/src/zcode-protocol-v4/input-intent.ts:36-42), which is what a client
                // reads `delivery.admitted` out of. The bare string this stub used to carry was one
                // producer's current output, not the
                // contract: a fixture in that shape stays green through the producer change and certifies a
                // wire nothing sends.
                "queueList" => Ok(json!({
                    "items": [{"queueItemId": "q1", "text": "steer me",
                               "delivery": {"requested": "auto", "admitted": "guide"}}],
                    "running": true, "followupMode": "guide", "autoDrain": false
                })),
                _ => Ok(Value::Null),
            }
        }
    }

    /// A pending steer has no row, and the event that announced it fired before a late subscriber was listening,
    /// so the seed is the only place that client can learn it is waiting. Without this the pending-guide list is
    /// empty exactly when it matters: a client that attaches mid-turn.
    #[test]
    fn a_pending_guide_reaches_the_seed_because_it_has_no_row() {
        let mut reg = ServiceRegistry::new();
        reg.register(Arc::new(Stub));
        let provider = EngineSeedProvider::new(reg);
        let seed = SessionProvider::load(&provider, "s1").expect("a seed");
        assert_eq!(seed.state["queue"]["items"][0]["queueItemId"], json!("q1"));
        assert_eq!(seed.state["queue"]["items"][0]["text"], json!("steer me"));
        // the object rides through whole, so `admitted` is still readable at the client's key path
        assert_eq!(
            seed.state["queue"]["items"][0]["delivery"],
            json!({"requested": "auto", "admitted": "guide"})
        );
        assert_eq!(seed.state["queue"]["length"], json!(1));
        // the seed reports the engine's own value, so a held queue reads as held from the snapshot too
        assert_eq!(seed.state["queue"]["autoDrain"], json!(false));
        // the history still seeds from the messages, not from the queue
        let user_text = seed.rows.iter().find(|r| r.rest.get("text").is_some()).map(|r| r.rest["text"].clone());
        assert_eq!(user_text, Some(json!("hi")), "the history still seeds from the messages: {seed:?}");
    }

    fn msg(role: &str, parts: Value, ts: u64) -> Value {
        json!({"info": {"role": role, "time": {"created": ts}, "semantics": {"origin": "real_user"}}, "parts": parts})
    }

    fn tool(status: &str) -> Value {
        json!({"type": "tool", "callId": "call_1", "tool": "Bash",
               "state": {"status": status, "input": {"command": "ls"}, "output": "a\nb"}})
    }

    fn phase(seed: &SessionSeed) -> (String, bool) {
        let c = &seed.state["control"];
        (c["phase"].as_str().unwrap_or("<none>").to_string(), c["canStop"].as_bool().unwrap_or(true))
    }

    #[test]
    fn a_finished_turn_still_seeds_as_completed_success() {
        // The guard against over-correction: a turn whose work all settled must not be reported as interrupted.
        let seed = seed_from_messages(
            "s1",
            &[
                msg("user", json!([{"type": "text", "text": "list the files"}]), 1),
                msg("assistant", json!([{"type": "text", "text": "done"}, tool("completed")]), 2),
            ],
        );
        assert_eq!(phase(&seed), ("completedSuccess".into(), false));
    }

    #[test]
    fn a_turn_cut_off_mid_tool_seeds_as_completed_interrupted() {
        // A tool call with no settled result is what a kill leaves behind. The relaunch must not present that turn
        // as a success - the record says it was cut off.
        let seed = seed_from_messages(
            "s1",
            &[
                msg("user", json!([{"type": "text", "text": "run the build"}]), 1),
                msg("assistant", json!([tool("running")]), 2),
            ],
        );
        assert_eq!(phase(&seed), ("completedInterrupted".into(), false));
    }

    #[test]
    fn a_running_state_is_normalized_to_interrupted_not_idle() {
        let mut seed = SessionSeed::empty("s1");
        seed.state = serde_json::from_value(json!({"control": {"phase": "running", "canStop": true, "activeWorks": [{"kind": "primaryTurn"}]}})).unwrap();
        normalize_cut_off_turn(&mut seed);
        let c = &seed.state["control"];
        assert_eq!(c["phase"], json!("completedInterrupted"), "cut off, not never-ran");
        assert_eq!(c["canStop"], json!(false));
        assert_eq!(c["activeWorks"], json!([]));
    }
}
