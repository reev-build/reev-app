//! Rows 28 + 29, end to end: a card the highspeed service prepares reaches the turn that spends it.
//!
//! The two halves are tested apart elsewhere - reev-services proves `prepareTurn` builds the execution,
//! reev-agent-core proves a send carries a per-execution selection. Neither proves the join, and the join
//! is the thing the feature is for. So this test prepares a card through the real service (over its mock
//! transport), sends a turn carrying exactly what `buildHighspeedRuntimeOverride` splits out of it, and
//! then reads what the turn actually requested.

use reev_agent_core::testing::*;
use reev_agent_core::*;
use reev_services::highspeed as hs;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The turn's own record of what ran: every model request it made, in order.
struct Rec {
    seen: Mutex<Vec<Option<Value>>>,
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
        emit(ModelEvent::Text("ok".into()));
        Ok(StopReason::EndTurn)
    }
}

#[test]
fn a_prepared_card_reaches_the_turn_that_spends_it() {
    // 1. Prepare a card the way the composer does: the real service, its mock gateway.
    let svc = hs::HighspeedCardService::new(hs::HighspeedOptions {
        transport: Arc::new(hs::MockTransport::new("hit-fast")),
        ..Default::default()
    });
    let prep = svc
        .call(
            "prepareTurn",
            &[json!({
                "taskId": "t1",
                "providerId": "account:zai-individual-coding-plan",
                "model": "glm-x",
                "reasoningLevel": "high"
            })],
        )
        .unwrap();
    assert_eq!(prep["kind"], json!("accelerated"), "the fixture draws a card: {prep}");
    let ex = &prep["execution"];
    let card = &prep["card"];

    // 2. Send a turn carrying it, split exactly as the reference splits it
    //    (buildHighspeedRuntimeOverride: modelSelection + modelExecution{selectionScope, requestAuth, selectionFallback}).
    let m = Arc::new(Rec { seen: Mutex::default() });
    let c = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    let e = Engine::new(c);
    let id = e
        .handle(
            "session/create",
            json!({"cwd": "/w", "model": {"providerId": "account:zai-individual-coding-plan", "modelId": "glm-x"}}),
        )
        .unwrap()["sessionId"]
        .as_str()
        .unwrap()
        .to_string();

    e.handle(
        "session/send",
        json!({
            "sessionId": id,
            "text": "q",
            "modelSelection": ex["modelSelection"],
            "modelExecution": {
                "selectionScope": "execution",
                "requestAuth": ex["requestAuth"],
                "selectionFallback": ex["selectionFallback"]
            }
        }),
    )
    .unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    // 3. What the turn asked for: the card's provider, the card's model, the card's id.
    let seen = m.seen.lock().unwrap().clone();
    let sel = seen.last().cloned().flatten().expect("the turn made a request");
    assert_eq!(sel["providerId"], json!("account:zai-highspeed-card"), "{sel}");
    assert_eq!(sel["modelId"], card["model"], "the card's model, not the session's: {sel}");
    assert_eq!(sel["options"]["reasoningLevel"], json!("high"), "{sel}");
    assert_eq!(
        sel["requestAuth"]["headers"]["X-Highspeed-Card-ID"],
        card["cardId"],
        "the turn ran on the card the service drew: {sel}"
    );
    assert_eq!(
        sel["requestAuth"]["headers"]["Authorization"],
        json!("Bearer mock-zcode-jwt"),
        "the card's own credentials, not the session's: {sel}"
    );

    // And the card's credentials stayed with that turn: the session's stored selection never saw them.
    let stored = e.handle("session/read", json!({"sessionId": id})).unwrap().to_string();
    assert!(!stored.contains("mock-zcode-jwt"), "the card's key must not reach the session snapshot: {stored}");
    assert!(
        !stored.contains(card["cardId"].as_str().unwrap()),
        "the card id must not reach the session snapshot: {stored}"
    );
}
