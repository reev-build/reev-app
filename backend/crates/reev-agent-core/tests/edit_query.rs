use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Fails any request whose selection provider is `bad`, answers otherwise; records selections.
struct Picky {
    bad: &'static str,
    kind: &'static str,
    seen: Mutex<Vec<Option<Value>>>,
}
impl ModelClient for Picky {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.seen.lock().unwrap().push(req.model_selection.clone());
        if req.model_selection.as_ref().map_or(false, |s| s["providerId"] == self.bad) {
            return Err(ModelError { kind: self.kind.into(), message: "boom".into(), retryable: false });
        }
        emit(ModelEvent::Text("ok".into()));
        Ok(StopReason::EndTurn)
    }
}

fn mk(m: Arc<dyn ModelClient>, store: Arc<dyn SessionStore>, rd: bool) -> Engine {
    let mut c = EngineConfig::new(store, m, Arc::new(FakeTools));
    if rd {
        c.artifact_reader = Some(Arc::new(|r: &str| if r == "artifact://a1" { Some("data:text/plain;base64,2YXYsdit2KjYpyBoZWxsbw==".to_string()) } else { None }));
    }
    Engine::new(c)
}
fn sess(e: &Engine) -> String {
    e.handle("session/create", json!({"cwd": "/w", "model": {"providerId": "orig", "modelId": "m0"}})).unwrap()["sessionId"].as_str().unwrap().to_string()
}
fn first_user(e: &Engine, id: &str) -> String {
    e.handle_wire("session/messages", json!({"sessionId": id})).unwrap()["messages"][0]["info"]["id"].as_str().unwrap().to_string()
}
fn edit(e: &Engine, id: &str, extra: Value) -> Result<Value, RpcError> {
    let t = first_user(e, id);
    let mut p = json!({"sessionId": id, "target": {"rowId": 1, "entityId": t}, "newText": "q"});
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    e.handle("session/editUserQuery", p)
}
fn user_text(e: &Engine, id: &str) -> String {
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    m.to_string()
}
fn att(r: &str, name: &str, mime: &str, bytes: u64) -> Value {
    json!({"ref": r, "fileName": name, "mime": mime, "bytes": bytes})
}
fn base() -> (Engine, String, Arc<Picky>) {
    let m = Arc::new(Picky { bad: "fast", kind: "provider_err", seen: Mutex::default() });
    let e = mk(m.clone(), Arc::new(MemStore::new()), true);
    let id = sess(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    (e, id, m)
}

#[test]
fn empty_input_is_rejected_before_any_rewind() {
    let (e, id, _) = base();
    let err = edit(&e, &id, json!({"newText": "  "})).unwrap_err();
    assert!(err.message.contains("input must not be empty"), "{}", err.message);
    assert!(user_text(&e, &id).contains("first"), "history untouched");
    // text empty but an attachment is enough
    let r = edit(&e, &id, json!({"newText": "", "attachments": [att("/w/a.png", "a.png", "image/png", 10)]})).unwrap();
    assert_eq!(r["disposition"], "rewind");
}

#[test]
fn attachments_map_keep_and_clear() {
    let (e, id, _) = base();
    let atts = json!([att("/w/notes.md", "notes.md", "text/markdown", 5), att("artifact://a1", "a.txt", "text/plain", 12), att("artifact://gone", "g.txt", "text/plain", 3), att("artifact://big", "b.txt", "text/plain", 70000)]);
    edit(&e, &id, json!({"newText": "see", "attachments": atts})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let t = user_text(&e, &id);
    assert!(t.contains("[Attachment (file): /w/notes.md]"), "{t}");
    assert!(t.contains("مرحبا hello"), "small URI file is read and decoded: {t}");
    assert!(!t.contains("artifact://gone") || t.contains("[Attachment (file): g.txt]"), "stale ref gives metadata only");
    // omitted attachments keep the target's refs
    edit(&e, &id, json!({"newText": "again"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(user_text(&e, &id).contains("/w/notes.md"));
    // [] clears
    edit(&e, &id, json!({"newText": "clean", "attachments": []})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(!user_text(&e, &id).contains("/w/notes.md"));
}

#[test]
fn invalid_payloads_are_rejected() {
    let (e, id, _) = base();
    let sel = json!({"providerId": "fast", "modelId": "f1"});
    assert!(edit(&e, &id, json!({"modelExecution": {"selectionScope": "execution"}})).is_err(), "execution needs selection");
    assert!(edit(&e, &id, json!({"modelSelection": sel, "modelExecution": {"selectionScope": "session"}})).is_err());
    assert!(edit(&e, &id, json!({"attachments": [{"ref": "x", "fileName": "x", "mime": "text/plain", "bytes": 1, "content": "inline"}]})).is_err());
    let quotes: Vec<Value> = (0..9).map(|_| json!({"text": "q"})).collect();
    assert!(edit(&e, &id, json!({"conversationQuotes": quotes})).is_err());
    assert!(edit(&e, &id, json!({"workspaceMode": "nope"})).is_err());
}

#[test]
fn plain_selection_overrides_the_session_model() {
    let (e, id, m) = base();
    edit(&e, &id, json!({"modelSelection": {"providerId": "other", "modelId": "m9"}})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(m.seen.lock().unwrap().last().unwrap().as_ref().unwrap()["modelId"], "m9");
}

#[test]
fn execution_selection_falls_back_to_the_original_model_and_keeps_credentials_out_of_the_session() {
    let (e, id, m) = base();
    let exec = json!({"selectionScope": "execution", "requestAuth": {"apiKey": "sk-secret"},
        "selectionFallback": {"providerId": "fast", "rules": [{"reason": "highspeed_request_failed"}]}});
    edit(&e, &id, json!({"modelSelection": {"providerId": "fast", "modelId": "f1"}, "modelExecution": exec})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let seen = m.seen.lock().unwrap().clone();
    let n = seen.len();
    assert_eq!(seen[n - 2].as_ref().unwrap()["providerId"], "fast");
    assert_eq!(seen[n - 2].as_ref().unwrap()["requestAuth"]["apiKey"], "sk-secret");
    assert_eq!(seen[n - 1].as_ref().unwrap()["providerId"], "orig", "retried on the session model");
    assert!(seen[n - 1].as_ref().unwrap().get("requestAuth").is_none());
    let evs = e.handle("session/events", json!({"sessionId": id})).unwrap().to_string();
    assert!(evs.contains("model.selection.fallback") && evs.contains("highspeed_request_failed"));
    assert!(!evs.contains("sk-secret"));
    let info = e.handle("session/list", json!({})).unwrap().to_string();
    assert!(!info.contains("sk-secret") && !info.contains("\"fast\""), "session config untouched: {info}");
}

#[test]
fn context_overflow_never_falls_back() {
    let m = Arc::new(Picky { bad: "fast", kind: "context_overflow", seen: Mutex::default() });
    let e = mk(m.clone(), Arc::new(MemStore::new()), false);
    let id = sess(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // Everything from here on belongs to the second turn, so the first one's model cannot hide a fallback.
    let before = m.seen.lock().unwrap().len();
    let exec = json!({"selectionScope": "execution", "selectionFallback": {"providerId": "fast", "rules": [{"reason": "highspeed_request_failed"}]}});
    edit(&e, &id, json!({"modelSelection": {"providerId": "fast", "modelId": "f1"}, "modelExecution": exec})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let evs = e.handle("session/events", json!({"sessionId": id})).unwrap().to_string();
    assert!(!evs.contains("model.selection.fallback"));
    // The property the name promises, asserted as a property: an overflow is not a fallback. The turn starts
    // on the provider the user selected, the retry after compaction asks that same provider again, and no
    // other provider is called at any point in the turn - so a future change that routes the retry to a
    // second provider fails here. A call count of exactly one could not say any of that; it only recorded
    // that there was no retry yet.
    let seen = m.seen.lock().unwrap().clone();
    let asked: Vec<String> = seen[before..]
        .iter()
        .filter_map(|s| s.as_ref())
        .map(|s| s["providerId"].as_str().unwrap_or("?").to_string())
        .collect();
    assert_eq!(asked.first().map(String::as_str), Some("fast"), "the turn starts on the selected provider: {asked:?}");
    assert!(asked.iter().all(|p| p == "fast"), "the retry stays on the same provider, never a fallback: {asked:?}");
    assert!(asked.len() >= 2, "the overflow is retried rather than ending the turn: {asked:?}");
}

#[test]
fn highspeed_without_a_valid_card_is_a_normal_send() {
    let (e, id, m) = base();
    let sel = json!({"providerId": "account:zai-highspeed-card", "modelId": "h1"});
    let exec = json!({"selectionScope": "execution"});
    let card = |task: &str, exp: u64| json!({"schemaVersion": 1, "cardId": "c", "taskId": task, "provider": "zai", "model": "h1", "issuedAt": 1, "expiresAt": exp});
    // expired card -> dropped: the session's resident model answers
    edit(&e, &id, json!({"modelSelection": sel, "modelExecution": exec, "highspeedMeta": card(&id, 5)})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(m.seen.lock().unwrap().last().unwrap().as_ref().unwrap()["providerId"], "orig");
    // wrong task id -> dropped too
    edit(&e, &id, json!({"modelSelection": sel, "modelExecution": exec, "highspeedMeta": card("other", u64::MAX / 4)})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(m.seen.lock().unwrap().last().unwrap().as_ref().unwrap()["providerId"], "orig");
    // valid card -> applied
    let far = 4_000_000_000_000u64;
    edit(&e, &id, json!({"modelSelection": sel, "modelExecution": exec, "highspeedMeta": card(&id, far)})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(m.seen.lock().unwrap().last().unwrap().as_ref().unwrap()["providerId"], "account:zai-highspeed-card");
}

#[test]
fn execution_flags_reach_the_turn_end_event_and_subagents_inherit_the_submitted_model() {
    let (e, id, m) = base();
    let exec = json!({"selectionScope": "execution", "memoryExtraction": "skip", "requestAuth": {"apiKey": "k1"},
        "offPeak": {"executionId": "e1", "ticketId": "t1", "providerErrorCode": "x"}, "subagents": {"foregroundModel": "submission", "background": "deny"}});
    edit(&e, &id, json!({"modelSelection": {"providerId": "ok", "modelId": "m2"}, "modelExecution": exec})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let evs = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let done = evs["events"].as_array().unwrap().iter().rev().find(|x| x["type"] == "turn.completed").unwrap().clone();
    assert_eq!(done["data"]["memoryExtraction"], "skip");
    assert_eq!(done["data"]["offPeak"]["ticketId"], "t1");
    assert!(!evs.to_string().contains("k1"), "credentials never reach events");
    // a plain turn afterwards carries no flags
    e.handle("session/send", json!({"sessionId": id, "text": "again"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let evs = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let last = evs["events"].as_array().unwrap().iter().rev().find(|x| x["type"] == "turn.completed").unwrap().clone();
    assert!(last["data"].get("memoryExtraction").is_none());
    let _ = m;
}

/// Parent asks for a subagent on the first step; every request's selection is recorded with its last user text.
struct Spawner {
    seen: Mutex<Vec<(String, Option<Value>)>>,
}
impl ModelClient for Spawner {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let last_user = req.messages.iter().rev().find(|m| m.role == Role::User).map(|m| m.text()).unwrap_or_default();
        self.seen.lock().unwrap().push((last_user.clone(), req.model_selection.clone()));
        let has_result = req.messages.iter().any(|m| m.role == Role::Tool);
        if last_user.contains("spawn") && !has_result {
            emit(ModelEvent::ToolCall(ToolCall { id: "a1".into(), name: "agent".into(), input: json!({"p": "child task"}) }));
        } else {
            emit(ModelEvent::Text("done".into()));
        }
        Ok(StopReason::EndTurn)
    }
}

fn spawn_with(subagents: Value) -> Vec<(String, Option<Value>)> {
    let m = Arc::new(Spawner { seen: Mutex::default() });
    let e = mk(m.clone(), Arc::new(MemStore::new()), false);
    let id = sess(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let mut exec = json!({"selectionScope": "execution", "requestAuth": {"apiKey": "k9"}});
    if !subagents.is_null() {
        exec["subagents"] = subagents;
    }
    edit(&e, &id, json!({"newText": "spawn it", "modelSelection": {"providerId": "sub", "modelId": "s1"}, "modelExecution": exec})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let v = m.seen.lock().unwrap().clone();
    v
}

#[test]
fn subagents_inherit_the_submitted_model_only_when_asked() {
    let inherit = spawn_with(json!({"foregroundModel": "submission", "background": "deny"}));
    let child = inherit.iter().find(|(t, _)| t == "child task").expect("child ran");
    assert_eq!(child.1.as_ref().unwrap()["providerId"], "sub", "child uses the execution selection");
    assert_eq!(child.1.as_ref().unwrap()["requestAuth"]["apiKey"], "k9", "and its per-request credentials");
    let plain = spawn_with(Value::Null);
    let child = plain.iter().find(|(t, _)| t == "child task").expect("child ran");
    assert_eq!(child.1.as_ref().unwrap()["providerId"], "orig", "no subagents block: the session model");
    assert!(child.1.as_ref().unwrap().get("requestAuth").is_none());
}

#[test]
fn the_memory_extractor_runs_per_completed_turn_and_skips_when_asked() {
    let m = Arc::new(Picky { bad: "none", kind: "x", seen: Mutex::default() });
    let calls: Arc<Mutex<Vec<(String, usize)>>> = Arc::default();
    let c2 = calls.clone();
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.memory_extractor = Some(Arc::new(move |_s, t, msgs| c2.lock().unwrap().push((t.to_string(), msgs.len()))));
    let e = Engine::new(cfg);
    let id = sess(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "one"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!(calls.lock().unwrap()[0].1, 2, "the turn's user + assistant messages");
    let exec = json!({"selectionScope": "execution", "memoryExtraction": "skip"});
    edit(&e, &id, json!({"modelSelection": {"providerId": "p", "modelId": "m"}, "modelExecution": exec})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(calls.lock().unwrap().len(), 1, "skipped turn is not extracted");
    e.handle("session/send", json!({"sessionId": id, "text": "two"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(calls.lock().unwrap().len(), 2, "the next plain turn is extracted again");
}
