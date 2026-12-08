//! The goal row's state, end to end through the bridge: engine event -> wire -> snapshot.goal.
//!
//! The row reads snapshot.goal (app/lib/screens/state_session_controller.dart:1269, :1305-1319) for
//! status and iteration. The key is declared required-but-nullable, seeded null in publisher.rs, and
//! until this patch nothing ever wrote it, so the row had no status for any goal - active ones
//! included, not only the paused one that exposed it.
use reev_protocol::frame::Delta;
use reev_protocol::v4_bridge::V4Bridge;
use serde_json::{json, Value};

fn ev(kind: &str, detail: Value) -> Value {
    json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 5, "type": "session.updated",
        "payload": {"kind": kind, "detail": detail}}})
}
fn goal_patch(b: &V4Bridge, v: Value) -> Value {
    let deltas: Vec<Delta> = b.map(&v, 1, None).map(|x| x.1.into_iter().flatten().collect()).unwrap_or_default();
    deltas
        .iter()
        .find_map(|d| match d {
            Delta::StateUpdated { patch } if patch.get("goal").is_some() => Some(patch["goal"].clone()),
            _ => None,
        })
        .expect("a goal patch")
}

#[test]
fn a_paused_goal_reaches_the_row_with_its_status_and_objective() {
    let b = V4Bridge::new();
    let g = goal_patch(&b, ev("goal.updated", json!({"objective": "اعمل الـ README", "status": "paused", "iteration": 2, "reason": "noProgress"})));
    assert_eq!(g["status"], "paused", "the row words chat.row.goal.paused from this: {g}");
    assert_eq!(g["objective"], "اعمل الـ README", "{g}");
    assert_eq!(g["iteration"], 2, "{g}");
}

#[test]
fn an_active_goal_reaches_the_row_too() {
    // The case that has been broken the longest: an ordinary goal, running, drawing nothing.
    let b = V4Bridge::new();
    let g = goal_patch(&b, ev("goal.updated", json!({"objective": "Green the settings lane", "status": "active", "iteration": 0})));
    assert_eq!(g["status"], "active", "{g}");
    assert_eq!(g["objective"], "Green the settings lane", "{g}");
}

#[test]
fn a_cleared_goal_empties_the_row() {
    let b = V4Bridge::new();
    let g = goal_patch(&b, ev("goal.updated", json!({"status": "cleared"})));
    assert!(g.is_null(), "cleared is no goal, not a status word the row cannot word: {g}");
}
