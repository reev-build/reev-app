//! queue.updated carries autoDrain, and a toggle reports the queue as it stands without re-entering anything.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn queue_events(e: &Engine, id: &str) -> Vec<Value> {
    e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 100_000}))
        .unwrap()["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|ev| ev["type"] == "queue.updated")
        .map(|ev| ev["data"].clone())
        .collect()
}

#[test]
fn a_queued_item_is_reported_with_the_auto_drain_flag_and_a_toggle_leaves_it_alone() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())], vec![ModelEvent::Text("done".into())]]));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();

    // hold the queue first, so the follow-up typed during the turn stays an item instead of starting a turn
    e.handle("session/setAutoDrain", json!({"sessionId": id, "autoDrain": false})).unwrap();
    let held = queue_events(&e, &id);
    assert_eq!(held.last().unwrap()["autoDrain"], json!(false), "the toggle's own event carries the flag: {held:?}");
    assert_eq!(held.last().unwrap()["items"], json!([]), "nothing queued yet");

    e.handle("session/send", json!({"sessionId": id, "text": "one"})).unwrap();
    let q = e.handle("session/send", json!({"sessionId": id, "text": "two", "requestedDelivery": "queue"})).unwrap();
    assert_eq!(q["queued"], json!(true), "the second send is queued, not started: {q}");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    let before = queue_events(&e, &id);
    let last = before.last().unwrap();
    assert_eq!(last["items"][0]["text"], json!("two"), "the held item is in the event: {last}");
    assert_eq!(last["items"][0]["delivery"], json!({"requested": "queue", "admitted": "queue"}));
    assert_eq!(last["length"], json!(1));
    assert_eq!(last["autoDrain"], json!(false), "held, and the event says so: {last}");

    // the toggle: items and length are unchanged, only the flag moves
    let count = before.len();
    e.handle("session/setAutoDrain", json!({"sessionId": id, "autoDrain": true})).unwrap();
    let after = queue_events(&e, &id);
    let toggled = &after[count];
    assert_eq!(toggled["items"][0]["text"], json!("two"), "a toggle does not touch the item: {toggled}");
    assert_eq!(toggled["length"], json!(1), "nor the length: {toggled}");
    assert_eq!(toggled["autoDrain"], json!(true), "only the flag: {toggled}");
    // one event per toggle: persist-then-emit must not re-enter the path that emits again
    assert_eq!(after.len(), count + 1, "exactly one queue.updated from the toggle: {after:?}");

    // and the engine reports the same value on the read path
    let q = e.handle("session/queue", json!({"sessionId": id})).unwrap();
    assert_eq!(q["autoDrain"], json!(true), "queueList agrees with the event: {q}");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
}
