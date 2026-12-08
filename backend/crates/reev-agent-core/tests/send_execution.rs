use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Rows 28 + 29, the send port: an accelerated turn is a per-execution model selection on the send,
/// exactly as the reference expresses it (`modelSelection` + `modelExecution{selectionScope:"execution"}`,
/// zcode-protocol `zcodeSessionSendParamsSchema`). Credentials ride that one turn and never enter the
/// session's stored selection, which is why a second send goes back to the session model.
///
/// The turn's own record of what ran is the request the model client receives: provider, model and the
/// card header, per request. That is the assertion these tests make - not a UI state.
const CARD: &str = "account:zai-highspeed-card";

struct Rec {
    /// Fails a request whose selection names this provider, with `kind` as the provider error code.
    bad: Option<&'static str>,
    kind: &'static str,
    seen: Mutex<Vec<Option<Value>>>,
}

impl Rec {
    fn new() -> Arc<Rec> {
        Arc::new(Rec { bad: None, kind: "", seen: Mutex::default() })
    }
    fn failing(bad: &'static str, kind: &'static str) -> Arc<Rec> {
        Arc::new(Rec { bad: Some(bad), kind, seen: Mutex::default() })
    }
    fn selections(&self) -> Vec<Option<Value>> {
        self.seen.lock().unwrap().clone()
    }
    fn last(&self) -> Value {
        self.selections().last().cloned().flatten().expect("a request was made")
    }
}

impl ModelClient for Rec {
    fn stream_timeout_ms(&self) -> Option<u64> {
        None
    }
    fn stream(
        &self,
        req: &ModelRequest,
        _c: &Cancel,
        emit: &mut dyn FnMut(ModelEvent),
    ) -> Result<StopReason, ModelError> {
        self.seen.lock().unwrap().push(req.model_selection.clone());
        if let (Some(bad), Some(sel)) = (self.bad, req.model_selection.as_ref()) {
            if sel["providerId"] == bad {
                return Err(ModelError { kind: self.kind.into(), message: "boom".into(), retryable: false });
            }
        }
        emit(ModelEvent::Text("ok".into()));
        Ok(StopReason::EndTurn)
    }
}

fn engine(m: Arc<Rec>) -> Engine {
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    c.artifact_reader = Some(Arc::new(|r: &str| {
        if r == "artifact://a1" {
            Some("data:text/plain;base64,2YXYsdit2KjYpyBoZWxsbw==".to_string())
        } else {
            None
        }
    }));
    Engine::new(c)
}

fn session(e: &Engine) -> String {
    e.handle("session/create", json!({"cwd": "/w", "model": {"providerId": "orig", "modelId": "m0"}}))
        .unwrap()["sessionId"]
        .as_str()
        .unwrap()
        .to_string()
}

fn send(e: &Engine, id: &str, extra: Value) -> Result<Value, RpcError> {
    let mut p = json!({"sessionId": id, "text": "q"});
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    e.handle("session/send", p)
}

/// The bag `build_turn_execution` returns for an accelerated card (reev-services/src/highspeed.rs:143-154):
/// the card's provider and model, the per-request credentials with the card id header, and the fallback
/// rules that name the reasons the same turn may continue on the session's own model.
fn card_bag() -> Value {
    json!({
        "modelSelection": {"providerId": CARD, "modelId": "h1", "options": {"reasoningLevel": "high"}},
        "modelExecution": {
            "selectionScope": "execution",
            "requestAuth": {
                "apiKey": "sk-card",
                "headers": {"X-Highspeed-Card-ID": "card-1"}
            },
            "selectionFallback": {
                "providerId": CARD,
                "rules": [{"reason": "highspeed_card_expired", "providerErrorCode": "card_expired"},
                          {"reason": "highspeed_request_failed"}],
                "target": {"providerId": "orig", "modelId": "m0"}
            }
        }
    })
}

fn events(e: &Engine, id: &str) -> String {
    e.handle("session/events", json!({"sessionId": id})).unwrap().to_string()
}

#[test]
fn a_plain_send_carries_the_card_into_the_turn() {
    let m = Rec::new();
    let e = engine(m.clone());
    let id = session(&e);

    send(&e, &id, card_bag()).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    let sel = m.last();
    assert_eq!(sel["providerId"], CARD, "{sel}");
    assert_eq!(sel["modelId"], "h1", "{sel}");
    assert_eq!(sel["requestAuth"]["apiKey"], "sk-card", "{sel}");
    assert_eq!(sel["requestAuth"]["headers"]["X-Highspeed-Card-ID"], "card-1", "{sel}");
    assert_eq!(sel["options"]["reasoningLevel"], "high", "{sel}");

    // The credentials belonged to that one execution: the session's stored selection never saw them.
    let snap = e.handle("session/read", json!({"sessionId": id})).unwrap();
    let stored = snap.to_string();
    assert!(!stored.contains("sk-card"), "card credentials must not reach the session snapshot: {stored}");
    assert!(!stored.contains("card-1"), "the card id must not reach the session snapshot: {stored}");
}

#[test]
fn a_send_with_mentions_carries_the_card() {
    let m = Rec::new();
    let e = engine(m.clone());
    let id = session(&e);

    let mut bag = card_bag();
    bag["mentions"] = json!([{"type": "file", "path": "notes.md"}]);
    send(&e, &id, bag).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    let sel = m.last();
    assert_eq!(sel["providerId"], CARD, "the mentions branch must carry the card too: {sel}");
    assert_eq!(sel["requestAuth"]["headers"]["X-Highspeed-Card-ID"], "card-1", "{sel}");
}

#[test]
fn a_send_with_attachments_carries_the_card() {
    let m = Rec::new();
    let e = engine(m.clone());
    let id = session(&e);

    let mut bag = card_bag();
    bag["attachments"] = json!([{"ref": "artifact://a1", "fileName": "a.txt", "mime": "text/plain", "bytes": 12}]);
    send(&e, &id, bag).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    let sel = m.last();
    assert_eq!(sel["providerId"], CARD, "the attachments branch must carry the card too: {sel}");
    assert_eq!(sel["requestAuth"]["apiKey"], "sk-card", "{sel}");
}

#[test]
fn a_send_without_execution_is_unchanged() {
    let m = Rec::new();
    let e = engine(m.clone());
    let id = session(&e);

    send(&e, &id, json!({})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    let sel = m.last();
    assert_eq!(sel["providerId"], "orig", "{sel}");
    assert_eq!(sel["modelId"], "m0", "{sel}");
    assert!(sel.get("requestAuth").is_none(), "no credentials without an execution: {sel}");
}

#[test]
fn an_expired_card_falls_back_with_its_own_reason() {
    let m = Rec::failing(CARD, "card_expired");
    let e = engine(m.clone());
    let id = session(&e);

    send(&e, &id, card_bag()).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    let seen = m.selections();
    assert!(seen.len() >= 2, "the turn continues on the fallback target: {seen:?}");
    assert_eq!(seen[0].as_ref().unwrap()["providerId"], CARD);
    let second = seen.last().cloned().flatten().unwrap();
    assert_eq!(second["providerId"], "orig", "falls back to the declared target: {second}");
    assert!(second.get("requestAuth").is_none(), "the card's credentials do not follow the fallback: {second}");

    let evs = events(&e, &id);
    assert!(evs.contains("model.selection.fallback"), "{evs}");
    assert!(evs.contains("highspeed_card_expired"), "the reason is the card's, not a generic failure: {evs}");
}

#[test]
fn execution_without_selection_is_refused() {
    let m = Rec::new();
    let e = engine(m.clone());
    let id = session(&e);

    let mut bag = card_bag();
    bag.as_object_mut().unwrap().remove("modelSelection");
    let err = send(&e, &id, bag).unwrap_err();
    assert!(err.message.contains("modelExecution requires modelSelection"), "{}", err.message);
}

#[test]
fn a_bad_selection_scope_is_refused_on_the_send_path() {
    let m = Rec::new();
    let e = engine(m.clone());
    let id = session(&e);

    let mut bag = card_bag();
    bag["modelExecution"]["selectionScope"] = json!("session");
    let err = send(&e, &id, bag).unwrap_err();
    assert!(err.message.contains("selectionScope must be execution"), "{}", err.message);
}
